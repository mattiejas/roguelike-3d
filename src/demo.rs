//! A self-playing mode for checking changes without a person at the keyboard:
//!
//! `cargo run -- --demo shots` plays for a while, saves screenshots into `shots`, then dies
//! on purpose, restarts and exits. Add `--swarm 250` to start with that many enemies.
//! `--idle 1` adds that many Skaters who do nothing, here and in a normal Run.
//! `--host` and `--join <address>` share the Run with other computers, see `net.rs`.
//!
//! `cargo run -- --tour shots` skates a few set lines instead, with a screenshot of each.
//!
//! `cargo run -- --ui shots` goes through the screens, see `ui_tour.rs`.

use std::{
    f32::consts::{PI, TAU},
    iter::Peekable,
    path::PathBuf,
};

use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::PresentMode,
};

use crate::{
    GameState, Step,
    combat::{Blast, Health, KillCount},
    enemy::{self, Enemy, Waves},
    flow::{Flow, Go},
    items::{Inventory, Item, Pickup},
    player::{Intent, LocalPlayer, Look, Player, Velocity},
    skate::Skating,
};

#[derive(Resource, Default, Clone)]
pub struct Options {
    demo: Option<PathBuf>,
    tour: Option<PathBuf>,
    pub ui: Option<PathBuf>,
    pub swarm: usize,
    /// How many players to add who do nothing, to try a Run with company.
    pub idle: usize,
    /// Run the Run for others to join.
    pub host: bool,
    /// Join the Run of the Host at this address.
    pub join: Option<String>,
    /// What the Host asks of those who join, and what they answer.
    pub password: String,
    /// What the others may call this player.
    pub name: String,
    /// The UDP port the Host listens on, when it isn't the usual one.
    pub port: Option<u16>,
    /// Milliseconds to hold back all that is sent and received, to try a slow connection.
    pub lag: u32,
}

/// What follows an option, unless that is the next option already.
fn value(args: &mut Peekable<impl Iterator<Item = String>>) -> Option<String> {
    args.next_if(|next| !next.starts_with("--"))
}

impl Options {
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut args = args.peekable();
        while let Some(arg) = args.next() {
            let mut number = || args.next().and_then(|n| n.parse().ok()).unwrap_or(0);
            match arg.as_str() {
                "--demo" => options.demo = args.next().map(PathBuf::from),
                "--tour" => options.tour = args.next().map(PathBuf::from),
                "--ui" => options.ui = args.next().map(PathBuf::from),
                "--swarm" => options.swarm = number(),
                "--idle" => options.idle = number(),
                "--host" => options.host = true,
                "--join" => {
                    options.join = value(&mut args);
                    if options.join.is_none() {
                        eprintln!("Ignoring --join, which needs the address of the Host");
                    }
                }
                "--password" => options.password = value(&mut args).unwrap_or_default(),
                "--name" => options.name = value(&mut args).unwrap_or_default(),
                "--port" => {
                    options.port = value(&mut args).and_then(|port| port.parse().ok());
                    if options.port.is_none() {
                        eprintln!("--port needs a number up to 65535. Using the usual port");
                    }
                }
                "--lag" => options.lag = number() as u32,
                other => eprintln!("Ignoring unknown option {other}"),
            }
        }
        options
    }

    /// Where a scripted mode saves its screenshots.
    pub fn folder(&self) -> Option<&PathBuf> {
        self.demo
            .as_ref()
            .or(self.tour.as_ref())
            .or(self.ui.as_ref())
    }

    pub fn scripted(&self) -> bool {
        self.folder().is_some()
    }
}

fn is_demo(options: Res<Options>) -> bool {
    options.demo.is_some()
}

fn is_tour(options: Res<Options>) -> bool {
    options.tour.is_some()
}

/// Whether something other than the keyboard and mouse is in control.
pub fn is_scripted(options: Res<Options>) -> bool {
    options.scripted()
}

/// One line through the playground: where it starts, what is held, and when to look.
struct Line {
    name: &'static str,
    position: Vec3,
    velocity: Vec3,
    /// Yaw and pitch.
    look: Vec2,
    movement: Vec2,
    /// Jump is held between these times.
    jump: (f32, f32),
    screenshot: f32,
}

const LINE_TIME: f32 = 2.6;
const TOUR: [Line; 6] = [
    Line {
        name: "1-overview",
        position: Vec3::new(0.0, 0.1, 40.0),
        velocity: Vec3::ZERO,
        look: Vec2::new(0.0, -0.1),
        movement: Vec2::ZERO,
        jump: (0.0, 0.0),
        screenshot: 2.0,
    },
    Line {
        name: "2-kicker",
        position: Vec3::new(0.0, 0.1, 24.0),
        velocity: Vec3::new(0.0, 0.0, -12.0),
        look: Vec2::new(0.0, -0.15),
        movement: Vec2::Y,
        jump: (1.2, 1.4),
        screenshot: 1.5,
    },
    Line {
        name: "3-wall-on-the-right",
        position: Vec3::new(15.7, 1.0, 22.0),
        velocity: Vec3::new(0.0, 5.0, -14.0),
        look: Vec2::new(0.0, -0.1),
        movement: Vec2::Y,
        jump: (0.1, 1.15),
        screenshot: 0.9,
    },
    Line {
        name: "4-wall-on-the-left",
        position: Vec3::new(18.3, 1.0, 22.0),
        velocity: Vec3::new(0.0, 5.0, -14.0),
        look: Vec2::new(-0.3, -0.1),
        movement: Vec2::Y,
        jump: (0.1, 1.15),
        screenshot: 0.9,
    },
    Line {
        name: "5-halfpipe",
        position: Vec3::new(-26.0, 0.1, 20.0),
        velocity: Vec3::new(14.0, 0.0, -4.0),
        look: Vec2::new(0.2, -0.1),
        movement: Vec2::ZERO,
        jump: (0.0, 0.0),
        screenshot: 0.75,
    },
    Line {
        name: "6-bend",
        position: Vec3::new(14.4, 1.0, -26.0),
        velocity: Vec3::new(0.0, 6.0, -13.0),
        look: Vec2::new(0.3, -0.05),
        movement: Vec2::Y,
        jump: (0.0, 2.6),
        screenshot: 1.1,
    },
];

fn tour(
    mut commands: Commands,
    time: Res<Time>,
    options: Res<Options>,
    player: Single<
        (
            &mut Transform,
            &mut Velocity,
            &mut Skating,
            &mut Look,
            &mut Intent,
        ),
        With<LocalPlayer>,
    >,
    mut exit: MessageWriter<AppExit>,
    mut previous: Local<f32>,
) {
    // Give the shaders a moment to load first.
    let now = time.elapsed_secs() - 2.0;
    let reached = |at: f32| *previous < at && now >= at;
    let index = (now / LINE_TIME).max(0.0) as usize;
    let Some(line) = TOUR.get(index) else {
        exit.write(AppExit::Success);
        return;
    };
    let start = index as f32 * LINE_TIME;
    let (mut transform, mut velocity, mut skating, mut look, mut intent) = player.into_inner();
    if reached(start) {
        transform.translation = line.position;
        velocity.0 = line.velocity;
        *skating = Skating::default();
        look.yaw = line.look.x;
        look.pitch = line.look.y;
    }
    let passed = now - start;
    intent.movement = line.movement;
    intent.jump = passed > line.jump.0 && passed < line.jump.1;
    if reached(start + line.screenshot) {
        info!(
            "{}: {:?} at {:.1}, {:.1} m/s",
            line.name,
            skating.surface,
            transform.translation,
            velocity.0.length()
        );
        let folder = options.tour.clone().unwrap_or_default();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(folder.join(format!("{}.png", line.name))));
    }
    *previous = now;
}

/// Collect nearby items, otherwise circle and shoot the nearest enemy.
fn play(
    time: Res<Time>,
    player: Single<(&Transform, &mut Look, &mut Intent), With<LocalPlayer>>,
    camera: Single<&Transform, With<Camera3d>>,
    enemies: Query<&Transform, With<Enemy>>,
    pickups: Query<&Transform, With<Pickup>>,
) {
    let (player, mut look, mut intent) = player.into_inner();
    let here = player.translation;
    let nearest = |things: &mut dyn Iterator<Item = Vec3>| {
        things.min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
    };
    let enemy = nearest(&mut enemies.iter().map(|enemy| enemy.translation));
    let pickup = nearest(&mut pickups.iter().map(|pickup| pickup.translation));

    if let Some(enemy) = enemy {
        // Aim from the camera, as a person would, so this also tests the crosshair.
        let to = enemy + Vec3::Y * enemy::RADIUS - camera.translation;
        let yaw = (-to.x).atan2(-to.z);
        let turn = (yaw - look.yaw + PI).rem_euclid(TAU) - PI;
        let blend = 1.0 - (-40.0 * time.delta_secs()).exp();
        look.yaw += turn * blend;
        let pitch = to.y.atan2(to.xz().length()).clamp(-1.3, 1.0);
        look.pitch += (pitch - look.pitch) * blend;
    }
    let goal = match (pickup, enemy) {
        (Some(pickup), _) => pickup - here,
        (None, Some(enemy)) => {
            let to = enemy - here;
            to.cross(Vec3::Y).normalize_or_zero() - to.normalize_or_zero() * 0.6 - here * 0.05
        }
        (None, None) => -here,
    };
    let local = Quat::from_rotation_y(-look.yaw) * goal;
    intent.movement = Vec2::new(local.x, -local.z).normalize_or_zero();
    intent.fire = enemy.is_some();
    intent.jump = time.elapsed_secs() % 3.0 < 0.1;
}

/// What the demo does, and when, in seconds.
const SCREENSHOTS: [(f32, &str); 4] = [
    (1.0, "1-start"),
    (8.0, "2-fight"),
    (14.0, "4-stacked"),
    (16.0, "5-dead"),
];
const GRANT_ITEMS_AT: f32 = 10.0;
const DIE_AT: f32 = 15.0;
const RESTART_AT: f32 = 17.0;
const EXIT_AT: f32 = 20.0;

fn direct(
    mut commands: Commands,
    time: Res<Time<Real>>,
    options: Res<Options>,
    enemies: Query<(), With<Enemy>>,
    blasts: Query<(), With<Blast>>,
    mut players: Query<(&mut Health, &mut Inventory, &KillCount), With<Player>>,
    mut flow: Flow,
    mut previous: Local<f32>,
    mut frames: Local<(u32, f32)>,
    mut lowest_health: Local<Option<f32>>,
    mut saw_blast: Local<bool>,
) {
    let now = time.elapsed_secs();
    let reached = |at: f32| *previous < at && now >= at;

    frames.0 += 1;
    frames.1 = frames.1.max(time.delta_secs());
    if now as u32 / 4 != *previous as u32 / 4 {
        info!(
            "demo {now:.0}s: {:.0} fps, slowest frame {:.1} ms, {} enemies, {} kills, {} players, lowest health {:?}",
            frames.0 as f32 / 4.0,
            frames.1 * 1000.0,
            enemies.iter().len(),
            players.iter().map(|(.., kills)| kills.0).sum::<u32>(),
            players.iter().len(),
            *lowest_health,
        );
        *frames = (0, 0.0);
        *lowest_health = None;
    }

    let folder = options.demo.clone().unwrap_or_default();
    let mut capture = |name: &str| {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(folder.join(format!("{name}.png"))));
    };
    for (at, name) in SCREENSHOTS {
        if reached(at) {
            capture(name);
        }
    }
    // The first explosion after stacking items, whenever that happens to be.
    if now > GRANT_ITEMS_AT && !*saw_blast && !blasts.is_empty() {
        *saw_blast = true;
        capture("3-effects");
    }
    for (mut health, mut inventory, _) in &mut players {
        *lowest_health = Some(lowest_health.unwrap_or(health.current).min(health.current));
        if now < DIE_AT {
            health.current = health.current.max(30.0);
        } else if reached(DIE_AT) {
            health.current = 0.0;
        }
        if reached(GRANT_ITEMS_AT) {
            for item in Item::ALL {
                (0..4).for_each(|_| inventory.add(item));
            }
        }
    }
    if reached(RESTART_AT) {
        flow.go(Go::Play);
    }
    if reached(EXIT_AT) {
        flow.go(Go::Quit);
    }
    *previous = now;
}

fn prepare(options: Res<Options>, mut waves: ResMut<Waves>, mut window: Single<&mut Window>) {
    waves.0 = options.demo.is_some();
    if let Some(folder) = options.folder() {
        if let Err(error) = std::fs::create_dir_all(folder) {
            warn!("Could not create {}: {error}", folder.display());
        }
        // Uncapped, so that the logged frame rate means something.
        window.present_mode = PresentMode::AutoNoVsync;
    }
}

/// Goes after the flow plugin, which starts on the title.
pub fn plugin(app: &mut App) {
    let options = app.world().resource::<Options>();
    if options.demo.is_some() || options.tour.is_some() {
        // These modes are about playing, so the title never even opens.
        app.insert_state(GameState::Playing);
    }
    app.add_systems(Startup, prepare.run_if(is_scripted))
        .add_systems(
            Update,
            (play.run_if(in_state(GameState::Playing)), direct)
                .in_set(Step::Input)
                .run_if(is_demo),
        )
        .add_systems(
            Update,
            tour.in_set(Step::Input)
                .run_if(is_tour)
                .run_if(in_state(GameState::Playing)),
        );
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::flow;

    #[test]
    fn an_option_without_its_value_leaves_the_next_one_alone() {
        let read = |args: &str| Options::from_args(args.split(' ').map(String::from));
        let options = read("--host --password --name Ada");
        assert!(options.host && options.password.is_empty());
        assert_eq!(options.name, "Ada");
        let options = read("--port --host --name --password skates");
        assert!(options.host && options.name.is_empty());
        assert_eq!((options.port, options.password.as_str()), (None, "skates"));
        let options = read("--join --password skates");
        assert_eq!((options.join, options.password.as_str()), (None, "skates"));
        let options = read("--join 127.0.0.1 --port 4000");
        assert_eq!(options.join.as_deref(), Some("127.0.0.1"));
        assert_eq!(options.port, Some(4000));
    }

    #[test]
    fn only_the_scripted_modes_about_playing_skip_the_title() {
        let starts = |args: &[&str]| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .insert_resource(Options::from_args(args.iter().map(|arg| arg.to_string())))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<ButtonInput<MouseButton>>()
                .init_resource::<Waves>()
                .add_message::<bevy::window::WindowFocused>()
                .add_plugins((flow::plugin, plugin));
            app.world_mut().run_schedule(StateTransition);
            let changes = app
                .world()
                .resource::<Messages<StateTransitionEvent<GameState>>>();
            let mut cursor = changes.get_cursor();
            cursor
                .read(changes)
                .map(|change| change.entered)
                .collect::<Vec<_>>()
        };
        assert_eq!(starts(&[]), [Some(GameState::Title)]);
        assert_eq!(starts(&["--ui", "x"]), [Some(GameState::Title)]);
        assert_eq!(starts(&["--tour", "x"]), [Some(GameState::Playing)]);
        assert_eq!(starts(&["--demo", "x"]), [Some(GameState::Playing)]);
    }
}
