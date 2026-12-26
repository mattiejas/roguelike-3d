//! Where a Skater is and what they are doing, as told to the other computers.
//!
//! Each computer decides this for its own Skater and tells the Host many times a second. The
//! Host passes it on to everyone else, and tells them about its own.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    Role, SteeredElsewhere,
    joining::{Joiner, Seat, SteeredBy, Welcomed},
    link::Silence,
    smoothing::Smoothing,
};
use crate::{
    player::{Intent, LocalPlayer, Look, Player, Velocity},
    skate::{Skating, Surface},
};

/// The most poses a computer sends about its Skater each second.
const POSES_PER_SECOND: f32 = 60.0;

/// The limits of a pose that is believed: metres or radians, metres per second, and seconds.
const FURTHEST: f32 = 10_000.0;
const FASTEST: f32 = 1_000.0;
const FURTHEST_TIME: f64 = 1e12;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// When, in seconds on the clock of the computer that steers this Skater.
    pub at: f64,
    /// Of their feet.
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Where they look from, see [`Look`].
    pub eye: Vec3,
    pub on: On,
    pub jumps: u32,
    pub leaps: u32,
    pub fire: bool,
}

/// What a Skater is on: [`Surface`], in a form that can be sent.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub enum On {
    #[default]
    Air,
    Floor(Vec3),
    Wall(Vec3),
}

impl From<Surface> for On {
    fn from(surface: Surface) -> Self {
        match surface {
            Surface::Air => Self::Air,
            Surface::Floor(normal) => Self::Floor(normal),
            Surface::Wall(normal) => Self::Wall(normal),
        }
    }
}

impl From<On> for Surface {
    fn from(on: On) -> Self {
        match on {
            On::Air => Self::Air,
            On::Floor(normal) => Self::Floor(normal),
            On::Wall(normal) => Self::Wall(normal),
        }
    }
}

impl Pose {
    /// Where they are on the way to `next`, from 0 to 1.
    pub fn towards(&self, next: &Pose, along: f32) -> Pose {
        let turn = (next.yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        let nearest = if along < 0.5 { self } else { next };
        Pose {
            at: self.at + (next.at - self.at) * along as f64,
            position: self.position.lerp(next.position, along),
            velocity: self.velocity.lerp(next.velocity, along),
            yaw: self.yaw + turn * along,
            pitch: self.pitch + (next.pitch - self.pitch) * along,
            eye: self.eye.lerp(next.eye, along),
            ..*nearest
        }
    }

    /// Where they would be if they went straight on for a while.
    pub fn carried_on(&self, seconds: f32) -> Pose {
        Pose {
            position: self.position + self.velocity * seconds,
            eye: self.eye + self.velocity * seconds,
            ..*self
        }
    }

    /// Whether it can be shown. A broken pose from one computer shouldn't break the others, and
    /// numbers that are merely huge break the sums made with them.
    fn makes_sense(&self) -> bool {
        // Not a number is not within anything either.
        let within = |vector: Vec3, most: f32| vector.to_array().iter().all(|it| it.abs() <= most);
        let normal = match self.on {
            On::Air => Vec3::Y,
            On::Floor(normal) | On::Wall(normal) => normal,
        };
        self.at.abs() <= FURTHEST_TIME
            && within(self.position, FURTHEST)
            && within(self.eye, FURTHEST)
            && within(self.velocity, FASTEST)
            && within(normal, 2.0)
            && (normal.length() - 1.0).abs() < 0.1
            && self.yaw.abs() <= FURTHEST
            && self.pitch.abs() <= FURTHEST
    }
}

/// A computer telling the Host about its own Skater.
#[derive(Message, Serialize, Deserialize, Clone, Copy)]
pub struct MyPose(pub Pose);

/// The Host telling a computer about someone else's Skater.
#[derive(Message, Serialize, Deserialize, Clone, Copy)]
pub struct TheirPose {
    pub seat: u8,
    pub pose: Pose,
}

fn pose_of(
    at: f64,
    (place, velocity, skating, look, intent): (&Transform, &Velocity, &Skating, &Look, &Intent),
) -> Pose {
    Pose {
        at,
        position: place.translation,
        velocity: velocity.0,
        yaw: look.yaw,
        pitch: look.pitch,
        eye: look.eye,
        on: skating.surface.into(),
        jumps: skating.jumps,
        leaps: skating.leaps,
        fire: intent.fire,
    }
}

type Told = (
    &'static Transform,
    &'static Velocity,
    &'static Skating,
    &'static Look,
    &'static Intent,
);

/// Tell the others where the Skaters steered on this computer are.
fn tell(
    time: Res<Time<Real>>,
    role: Res<Role>,
    welcomed: Option<Res<Welcomed>>,
    mut since: Local<f32>,
    mine: Query<Told, With<LocalPlayer>>,
    here: Query<(&Seat, Told), Without<SteeredElsewhere>>,
    joiners: Query<Entity, With<Joiner>>,
    mut to_host: MessageWriter<MyPose>,
    mut to_joiners: MessageWriter<ToClients<TheirPose>>,
) {
    let wait = 1.0 / POSES_PER_SECOND;
    *since += time.delta_secs();
    if *since < wait {
        return;
    }
    // Keep to the pace on average, without saving up for a burst.
    *since = (*since - wait).min(wait);

    let at = time.elapsed_secs_f64();
    match *role {
        Role::Solo => {}
        Role::Joined => {
            if let (Some(_), Ok(mine)) = (welcomed, mine.single()) {
                to_host.write(MyPose(pose_of(at, mine)));
            }
        }
        Role::Host => {
            for (seat, told) in &here {
                let message = TheirPose {
                    seat: seat.0,
                    pose: pose_of(at, told),
                };
                // Only to those who were let in: someone at the door may not know these.
                to_joiners.write_batch(joiners.iter().map(|joiner| ToClients {
                    targets: SendTargets::Single(joiner.into()),
                    message,
                }));
            }
        }
    }
}

/// The Host hears where a joiner's Skater is, and tells the other joiners.
fn pass_on(
    time: Res<Time<Real>>,
    mut poses: MessageReader<FromClient<MyPose>>,
    joiners: Query<(Entity, &Joiner)>,
    mut skaters: Query<(&SteeredBy, &mut Smoothing)>,
    mut to_joiners: MessageWriter<ToClients<TheirPose>>,
) {
    let now = time.elapsed_secs_f64();
    for &FromClient { client_id, message } in poses.read() {
        let MyPose(pose) = message;
        let from = client_id.entity().and_then(|from| joiners.get(from).ok());
        let Some((from, joiner)) = from.filter(|_| pose.makes_sense()) else {
            continue;
        };
        if let Some((_, mut smoothing)) = skaters.iter_mut().find(|(by, _)| by.0 == from) {
            smoothing.hear(pose, now);
        }
        let others = joiners.iter().filter(|(other, _)| *other != from);
        to_joiners.write_batch(others.map(|(other, _)| ToClients {
            targets: SendTargets::Single(other.into()),
            message: TheirPose {
                seat: joiner.seat,
                pose,
            },
        }));
    }
}

/// A joiner hears from the Host where everyone else is.
fn hear(
    time: Res<Time<Real>>,
    mut poses: MessageReader<TheirPose>,
    mut silence: ResMut<Silence>,
    mut skaters: Query<(&Seat, &mut Smoothing)>,
) {
    let now = time.elapsed_secs_f64();
    for TheirPose { seat, pose } in poses.read() {
        silence.0 = 0.0;
        let skater = skaters.iter_mut().find(|(theirs, _)| theirs.0 == *seat);
        if let Some((_, mut smoothing)) = skater.filter(|_| pose.makes_sense()) {
            smoothing.hear(*pose, now);
        }
    }
}

/// Put the Skaters steered elsewhere where they were last heard to be, smoothly. With that,
/// leaning, shooting and sound treat them like any other player.
fn follow(
    time: Res<Time<Real>>,
    mut skaters: Query<
        (
            &mut Smoothing,
            &mut Transform,
            &mut Velocity,
            &mut Skating,
            &mut Look,
            &mut Intent,
            &mut Visibility,
        ),
        (With<Player>, With<SteeredElsewhere>),
    >,
) {
    let now = time.elapsed_secs_f64();
    for (mut smoothing, mut place, mut velocity, mut skating, mut look, mut intent, mut seen) in
        &mut skaters
    {
        // Nobody knows where they are until they say so.
        let Some(pose) = smoothing.show(now, time.delta_secs()) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        place.translation = pose.position;
        place.rotation = Quat::from_rotation_y(pose.yaw);
        velocity.0 = pose.velocity;
        skating.surface = pose.on.into();
        let (jumps, leaps) = smoothing.rise(now);
        skating.jumps = skating.jumps.saturating_add(jumps);
        skating.leaps = skating.leaps.saturating_add(leaps);
        (look.yaw, look.pitch, look.eye) = (pose.yaw, pose.pitch, pose.eye);
        intent.fire = pose.fire;
    }
}

pub fn plugin(app: &mut App) {
    app.add_client_message::<MyPose>(Channel::Unreliable)
        .add_server_message::<TheirPose>(Channel::Unreliable)
        // A pose says which Skater by their seat, so it needs nothing to have arrived first.
        .make_message_independent::<TheirPose>()
        .add_systems(
            PreUpdate,
            (
                pass_on.after(ServerSystems::Receive).run_if(super::is_host),
                hear.after(ClientSystems::Receive).run_if(super::has_joined),
            ),
        )
        .add_systems(Update, follow.in_set(crate::Step::Move))
        .add_systems(
            PostUpdate,
            tell.before(ClientSystems::Send).before(ServerSystems::Send),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_between_poses_takes_the_short_way_round() {
        let pose = |yaw| Pose { yaw, ..default() };
        let halfway = pose(3.0).towards(&pose(-3.0), 0.5).yaw;
        assert!((halfway.abs() - PI).abs() < 1e-5, "{halfway}");
        assert_eq!(pose(0.2).towards(&pose(0.4), 0.25).yaw, 0.25);
    }

    #[test]
    fn a_pose_that_makes_no_sense_is_noticed() {
        assert!(Pose::default().makes_sense());
        let broken = Pose {
            velocity: Vec3::new(0.0, f32::NAN, 0.0),
            ..default()
        };
        assert!(!broken.makes_sense());
        let endless = Pose {
            on: On::Wall(Vec3::INFINITY),
            ..default()
        };
        assert!(!endless.makes_sense());
        let huge = Vec3::X * 3e38;
        for broken in [
            Pose {
                position: huge,
                velocity: huge,
                ..default()
            },
            Pose {
                eye: huge,
                ..default()
            },
            Pose {
                yaw: 3e38,
                ..default()
            },
            Pose {
                at: 1e300,
                ..default()
            },
            Pose {
                on: On::Floor(Vec3::ZERO),
                ..default()
            },
        ] {
            assert!(!broken.makes_sense(), "{broken:?}");
        }
        let fast_and_far = Pose {
            position: Vec3::splat(-900.0),
            velocity: Vec3::splat(60.0),
            on: On::Wall(Vec3::NEG_X),
            ..default()
        };
        assert!(fast_and_far.makes_sense());
    }
}
