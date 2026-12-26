//! Who gets into the Host's Run, and which Skater is whose.
//!
//! A computer that connects says its version and the password. The Host answers with a seat
//! or with why not. Everyone let in gets a Skater, which the Host tells all the others about.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    BUILD, Ended, Ending, MAX_PLAYERS, SteeredElsewhere, link::Silence, smoothing::Smoothing,
};
use crate::{
    flow::{Flow, Go, part_of_run},
    player::{self, LocalPlayer, Player, Velocity},
    skate::Skating,
};

/// How long the Host waits for a new connection to ask. The first frames of a game can take
/// long, and a friend who is shown out meanwhile can't tell why.
const TIME_TO_ASK: f32 = 15.0;
/// How long the Host keeps a connection that it refused, to hear why.
const TIME_TO_HEAR: f32 = 3.0;
/// The longest name, in letters.
const NAME_LENGTH: usize = 16;

/// What a computer shows the Host to get in, and what a Host asks of the others.
#[derive(Resource, Clone, Debug)]
pub struct Pass {
    pub version: String,
    pub password: String,
    /// What the others may call the player on this computer. Empty for whatever the Host makes
    /// of it.
    pub name: String,
}

/// The first thing a joiner says. Another version of the game has to be able to read it to be
/// told so, which is why it is the first thing registered and must never change.
#[derive(Event, Serialize, Deserialize, Clone, Debug)]
struct Join {
    version: String,
    /// Differs between any two builds from different source, see [`BUILD`], even if the version
    /// was left as it was.
    protocol: ProtocolHash,
    password: String,
    name: String,
}

/// What the Host says back. The same goes for this as for [`Join`].
#[derive(Event, Serialize, Deserialize, Clone, Debug, PartialEq)]
enum Answer {
    Welcome {
        seat: u8,
        /// Where to start. From there on, the joiner's own computer says where they are.
        start: Vec3,
    },
    Refused(Refusal),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
enum Refusal {
    OtherVersion { host: String },
    WrongPassword,
    Full,
}

/// Which of the places in a shared Run a player has. The Host has the first.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Player)]
pub struct Seat(pub u8);

/// What to call a player. Nothing shows it yet.
#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PlayerName(pub String);

/// On the Host: a connection that was let in, and the seat it got.
#[derive(Component, Clone, Debug)]
pub struct Joiner {
    pub seat: u8,
    name: String,
}

/// On the Host: seconds left for a connection that isn't a player.
#[derive(Component)]
struct AtTheDoor(f32);

/// On the Host: a connection that heard why not. It gets no second guess, only the time to hear.
#[derive(Component)]
struct ShownOut;

/// On the Host: the connection that steers this Skater.
#[derive(Component)]
pub struct SteeredBy(pub Entity);

/// On a joiner: the seat the Host gave this computer, and where its Skater starts.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Welcomed {
    pub seat: u8,
    start: Vec3,
}

/// Whether a password gets someone in.
///
/// It is compared as it was typed and sent as it is, so that a wrong one can be answered with
/// "wrong password". Someone listening in on the network could read it. Encrypting with a key
/// made from the password would stop that, but then a wrong password looks like no answer.
fn password_opens(asked: &str, given: &str) -> bool {
    asked == given
}

fn name_for(seat: u8, wanted: &str) -> String {
    let name: String = wanted.trim().chars().take(NAME_LENGTH).collect();
    match name.is_empty() {
        true => format!("Player {}", seat + 1),
        false => name,
    }
}

/// The Host decides who gets in.
fn answer(
    join: On<FromClient<Join>>,
    mut commands: Commands,
    pass: Res<Pass>,
    protocol: Res<ProtocolHash>,
    joiners: Query<&Joiner>,
    refused: Query<(), With<ShownOut>>,
) {
    let Some(client) = join.client_id.entity() else {
        return;
    };
    if joiners.contains(client) || refused.contains(client) {
        return;
    }
    let taken = |seat: &u8| joiners.iter().any(|joiner| joiner.seat == *seat);
    let free = (1..MAX_PLAYERS as u8).find(|seat| !taken(seat));
    let answer = if join.version != pass.version || join.protocol != *protocol {
        Answer::Refused(Refusal::OtherVersion {
            host: pass.version.clone(),
        })
    } else if !password_opens(&pass.password, &join.password) {
        Answer::Refused(Refusal::WrongPassword)
    } else if let Some(seat) = free {
        let name = name_for(seat, &join.name);
        info!("{name} joins the Run");
        commands
            .entity(client)
            .insert((AuthorizedClient, Joiner { seat, name }))
            .remove::<AtTheDoor>();
        Answer::Welcome {
            seat,
            start: player::start(seat as usize),
        }
    } else {
        Answer::Refused(Refusal::Full)
    };
    if let Answer::Refused(why) = &answer {
        info!("Someone was not let into the Run: {why:?}");
        commands
            .entity(client)
            .insert((ShownOut, AtTheDoor(TIME_TO_HEAR)));
    }
    commands.server_trigger(ToClients {
        targets: SendTargets::Single(join.client_id),
        message: answer,
    });
}

/// Whoever isn't a player after a while is shown out. Until then they can still hear why.
fn clear_the_door(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut waiting: Query<(Entity, Option<&mut AtTheDoor>), (With<ConnectedClient>, Without<Joiner>)>,
    mut disconnects: MessageWriter<DisconnectRequest>,
) {
    for (client, door) in &mut waiting {
        match door {
            None => {
                commands.entity(client).insert(AtTheDoor(TIME_TO_ASK));
            }
            Some(mut left) => {
                left.0 -= time.delta_secs();
                if left.0 <= 0.0 {
                    disconnects.write(DisconnectRequest { client });
                }
            }
        }
    }
}

/// The Host gives its own player the first seat, and every joiner a Skater. Players are made
/// anew whenever a Run starts, so this looks at who has none.
fn seat_players(
    mut commands: Commands,
    pass: Res<Pass>,
    host: Query<Entity, (With<LocalPlayer>, Without<Seat>)>,
    joiners: Query<(Entity, &Joiner)>,
    skaters: Query<(Entity, &SteeredBy)>,
) {
    for host in &host {
        let name = PlayerName(name_for(0, &pass.name));
        commands.entity(host).insert((Seat(0), name, Replicated));
    }
    for (client, joiner) in &joiners {
        if skaters.iter().all(|(_, by)| by.0 != client) {
            commands.spawn((
                Seat(joiner.seat),
                PlayerName(joiner.name.clone()),
                SteeredBy(client),
                SteeredElsewhere,
                Smoothing::default(),
                Replicated,
                part_of_run(),
                Transform::from_translation(player::start(joiner.seat as usize)),
            ));
        }
    }
    // Someone who left takes their Skater along, and the others carry on.
    for (skater, by) in &skaters {
        if !joiners.contains(by.0) {
            commands.entity(skater).despawn();
        }
    }
}

/// When a joiner asks.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Asking;

/// A joiner asks to be let in as soon as there is a connection.
pub(super) fn ask(mut commands: Commands, pass: Res<Pass>, protocol: Res<ProtocolHash>) {
    commands.client_trigger(Join {
        version: pass.version.clone(),
        protocol: *protocol,
        password: pass.password.clone(),
        name: pass.name.clone(),
    });
}

/// A joiner hears whether they got in.
fn hear_answer(
    answer: On<Answer>,
    mut commands: Commands,
    pass: Res<Pass>,
    mut silence: ResMut<Silence>,
    mut ended: ResMut<Ended>,
    mut flow: Flow,
) {
    silence.0 = 0.0;
    match answer.event().clone() {
        Answer::Welcome { seat, start } => {
            info!("Joined the Run as player {}", seat + 1);
            commands.insert_resource(Welcomed { seat, start });
        }
        Answer::Refused(why) => {
            ended.0 = Some(match why {
                Refusal::OtherVersion { host } => Ending::OtherVersion {
                    host,
                    yours: pass.version.clone(),
                },
                Refusal::WrongPassword => Ending::WrongPassword,
                Refusal::Full => Ending::Full,
            });
            flow.go(Go::Title);
        }
    }
}

/// On a joiner, players come from the Host. One of them is this computer's own, to steer here.
/// The others are steered elsewhere.
fn claim(
    mut commands: Commands,
    welcomed: Option<Res<Welcomed>>,
    mut players: Query<
        (
            Entity,
            &Seat,
            &mut Transform,
            &mut Velocity,
            &mut Skating,
            Has<LocalPlayer>,
            Has<SteeredElsewhere>,
        ),
        With<Remote>,
    >,
) {
    for (player, seat, mut place, mut velocity, mut skating, mine, elsewhere) in &mut players {
        let own = welcomed.as_ref().filter(|welcomed| welcomed.seat == seat.0);
        match own {
            Some(welcomed) if !mine => {
                *place = Transform::from_translation(welcomed.start);
                velocity.0 = Vec3::ZERO;
                *skating = Skating::default();
                commands
                    .entity(player)
                    .remove::<(SteeredElsewhere, Smoothing)>()
                    .insert((LocalPlayer, Visibility::Inherited));
            }
            None if !elsewhere => {
                commands
                    .entity(player)
                    .insert((SteeredElsewhere, Smoothing::default()));
            }
            _ => {}
        }
    }
}

/// When this computer is no longer in a shared Run, what the Host sent goes.
pub fn forget(world: &mut World) {
    world.remove_resource::<Welcomed>();
    let mut sent = world.query_filtered::<Entity, With<Remote>>();
    for entity in sent.iter(world).collect::<Vec<_>>() {
        world.despawn(entity);
    }
}

pub fn plugin(app: &mut App) {
    app.world_mut()
        .resource_mut::<ProtocolHasher>()
        .add_custom(BUILD);
    // These two first, see `Join`.
    app.add_client_event::<Join>(Channel::Ordered)
        .add_server_event::<Answer>(Channel::Ordered)
        .make_event_independent::<Answer>()
        .replicate::<Seat>()
        .replicate::<PlayerName>()
        .add_observer(answer)
        .add_observer(hear_answer)
        .add_systems(
            OnEnter(ClientState::Connected),
            ask.in_set(Asking).run_if(super::has_joined),
        )
        .add_systems(
            PreUpdate,
            claim
                .after(ClientSystems::Receive)
                .run_if(super::has_joined),
        )
        .add_systems(
            Update,
            (clear_the_door, seat_players)
                .before(crate::Step::Input)
                .run_if(super::is_host),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_cut_short_or_made_up() {
        assert_eq!(name_for(2, "  Robin "), "Robin");
        assert_eq!(name_for(2, ""), "Player 3");
        assert_eq!(name_for(0, "   "), "Player 1");
        assert_eq!(name_for(1, "A very long name indeed"), "A very long name");
    }

    #[test]
    fn only_the_same_password_opens() {
        assert!(password_opens("", ""));
        assert!(password_opens("skate", "skate"));
        assert!(!password_opens("skate", "Skate"));
        assert!(!password_opens("skate", ""));
    }
}
