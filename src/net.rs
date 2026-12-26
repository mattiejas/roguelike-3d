//! Playing a Run together. The Host's computer runs the Run and up to three others join it
//! over the network. Everyone's own computer decides where their Skater is, and the Host
//! passes that on to the rest (docs/adr/0001).
//!
//! `cargo run -- --host` shares a Run, `cargo run -- --join <address>` joins one. Both take
//! `--password`, `--name` and `--port`. `--lag 150` makes a computer hear and be heard that
//! many milliseconds late.
//!
//! The Host is never also a joiner of its own Run: its Skater is an ordinary local player.
//! Playing solo, none of this runs.

mod joining;
mod lag;
mod link;
mod pose;
mod smoothing;
#[cfg(test)]
mod strangers;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use bevy_replicon::prelude::*;
use bevy_replicon_renet::RepliconRenetPlugins;

use crate::{
    Step,
    demo::Options,
    enemy::Waves,
    flow::{GameState, Screen},
    items::Pickup,
    player::{Intent, LocalPlayer},
};

pub use joining::Pass;
#[cfg(test)]
pub use joining::{PlayerName, Seat};

/// Computers with different versions can't share a Run.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Which source this was built from. Players need the same, not only the same version.
const BUILD: &str = env!("SOURCE_FINGERPRINT");
/// The UDP port a Host listens on unless told otherwise, and so the one to forward.
pub const DEFAULT_PORT: u16 = 26464;
/// How many players fit in a Run, the Host included.
pub const MAX_PLAYERS: usize = 4;

/// What this computer is to the Run it is in.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The only one in it.
    #[default]
    Solo,
    /// Runs it for the others too.
    Host,
    /// In a Run that the Host's computer runs.
    Joined,
}

/// On a Skater whose own computer is another one. That computer says where they are, and
/// nothing here moves them.
#[derive(Component)]
pub struct SteeredElsewhere;

/// Why this computer is not, or no longer, in a shared Run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    WrongPassword,
    OtherVersion {
        host: String,
        yours: String,
    },
    Full,
    /// The Host let nobody know why.
    TurnedAway,
    NobodyThere,
    HostLeft,
    Lost,
    CouldNotHost {
        port: u16,
    },
}

impl Ending {
    /// What to tell the player.
    pub fn sentence(&self) -> String {
        match self {
            Self::WrongPassword => "Wrong password.".into(),
            Self::OtherVersion { host, yours } if host == yours => {
                format!("The Host has another build of {host}.")
            }
            Self::OtherVersion { host, yours } => {
                format!("The Host has version {host}, not {yours}.")
            }
            Self::Full => "The Run is full.".into(),
            Self::TurnedAway => "The Host did not let you in.".into(),
            Self::NobodyThere => "Nobody is hosting a Run there.".into(),
            Self::HostLeft => "The Host left, so the Run ended.".into(),
            Self::Lost => "Lost the connection to the Host.".into(),
            Self::CouldNotHost { port } => format!("Could not host: UDP port {port} is taken."),
        }
    }
}

/// Why the last shared Run ended for this computer, until the next Run starts.
#[derive(Resource, Default)]
pub struct Ended(pub Option<Ending>);

/// The words of a menu that say why.
#[derive(Component)]
pub struct EndedLine;

fn role(role: Option<Res<Role>>) -> Role {
    role.map_or(Role::Solo, |role| *role)
}

/// Whether other computers are in this Run.
pub fn is_shared(now: Option<Res<Role>>) -> bool {
    role(now) != Role::Solo
}

/// Whether this computer runs the Run: the Host's does, and so does anyone's playing solo.
pub fn runs_the_run(now: Option<Res<Role>>) -> bool {
    role(now) != Role::Joined
}

pub fn is_host(now: Option<Res<Role>>) -> bool {
    role(now) == Role::Host
}

pub fn has_joined(now: Option<Res<Role>>) -> bool {
    role(now) == Role::Joined
}

/// A shared Run can't wait for one player's menu, so it goes on behind it.
pub fn goes_on_behind_menus(now: Option<Res<Role>>, game: Res<State<GameState>>) -> bool {
    role(now) != Role::Solo && **game == GameState::Playing
}

/// With a menu up, nobody is at the controls and the Skater rolls on by itself.
fn coast(screen: Res<State<Screen>>, mut intent: Single<&mut Intent, With<LocalPlayer>>) {
    if **screen != Screen::Playing {
        **intent = Intent::default();
    }
}

/// Slimes and Items are not shared yet, so a shared Run has neither.
fn hold_off(
    mut commands: Commands,
    waves: Option<ResMut<Waves>>,
    pickups: Query<Entity, With<Pickup>>,
) {
    if let Some(mut waves) = waves.filter(|waves| waves.0) {
        waves.0 = false;
    }
    for pickup in &pickups {
        commands.entity(pickup).despawn();
    }
}

/// Break a sentence into lines that fit next to the title's picture.
fn in_lines(sentence: &str) -> String {
    const LONGEST: usize = 28;
    let mut lines = String::new();
    let mut length = 0;
    for word in sentence.split(' ') {
        let letters = word.chars().count();
        if length > 0 {
            let fits = length + 1 + letters <= LONGEST;
            lines.push(if fits { ' ' } else { '\n' });
            length = if fits { length + 1 } else { 0 };
        }
        lines.push_str(word);
        length += letters;
    }
    lines
}

fn show_ending(ended: Res<Ended>, mut lines: Query<&mut Text, With<EndedLine>>) {
    let sentence = ended.0.as_ref().map(Ending::sentence).unwrap_or_default();
    let sentence = in_lines(&sentence);
    for mut line in &mut lines {
        if line.0 != sentence {
            line.0.clone_from(&sentence);
        }
    }
}

fn forget_ending(mut ended: ResMut<Ended>) {
    ended.0 = None;
}

/// A scripted mode has nothing left to do once its shared Run is over, so it shows why and
/// exits rather than wait on the title for a person.
fn wrap_up(
    mut commands: Commands,
    time: Res<Time<Real>>,
    options: Res<Options>,
    ended: Res<Ended>,
    mut since: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    let (Some(folder), Some(ending)) = (options.folder(), &ended.0) else {
        return;
    };
    let before = *since;
    *since += time.delta_secs();
    if before == 0.0 {
        info!("The shared Run is over: {}", ending.sentence());
    }
    if before < 1.0 && *since >= 1.0 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(folder.join("ended.png")));
    }
    if *since > 2.0 {
        exit.write(AppExit::Success);
    }
}

/// Goes after the flow plugin, which starts on the title.
pub fn plugin(app: &mut App) {
    let options = app.world().resource::<Options>().clone();
    let role = match (&options.join, options.host) {
        // That mode goes through the menus by itself, and a shared Run has no menu yet.
        _ if options.ui.is_some() => Role::Solo,
        (Some(_), _) => Role::Joined,
        (None, true) => Role::Host,
        (None, false) => Role::Solo,
    };
    if role != Role::Solo {
        // Until a menu can start a shared Run, the command line does, and goes straight in.
        app.insert_state(GameState::Playing);
    }
    app.add_plugins((
        RepliconPlugins.set(RepliconSharedPlugin {
            // Who gets in is decided in `joining`.
            auth_method: AuthMethod::Custom,
        }),
        RepliconRenetPlugins,
    ))
    .insert_resource(role)
    .insert_resource(Pass {
        version: VERSION.into(),
        password: options.password.clone(),
        name: options.name.clone(),
    })
    .insert_resource(lag::Lag::of(options.lag))
    .init_resource::<Ended>()
    .add_plugins((joining::plugin, pose::plugin, link::plugin, lag::plugin))
    .add_systems(OnEnter(GameState::Playing), forget_ending)
    .add_systems(
        Update,
        (
            (coast, hold_off).in_set(Step::Input).run_if(is_shared),
            show_ending,
            wrap_up,
        ),
    );
}
