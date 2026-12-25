//! How the Skater moves. Speed is something you build up and look after: turning keeps most of
//! it, slopes add and remove it, and stopping takes a while. Holding jump next to a wall rides
//! it without falling, and letting go leaps off with extra speed.

use avian3d::prelude::Collider;
use bevy::prelude::*;

use crate::ground::{Ground, Touch};

pub const RADIUS: f32 = 0.45;
pub const HEIGHT: f32 = 1.8;

const GRAVITY: f32 = 24.0;
/// The speed you reach just by skating on the flat. Slopes and walls can take you beyond it.
pub const CRUISE: f32 = 12.0;
const TOP_SPEED: f32 = 30.0;
const PUSH: f32 = 14.0;
const BRAKE: f32 = 14.0;
/// Slowing down when not pushing at all.
const COAST: f32 = 2.5;
/// How quickly speed above cruising fades.
const FADE: f32 = 0.2;
/// Radians per second at cruising speed. You turn wider the faster you go.
const TURN: f32 = 4.2;
/// The share of your speed lost per radian turned.
const TURN_COST: f32 = 0.05;
const AIR_PUSH: f32 = 13.0;

const JUMP: f32 = 10.0;
/// A jump pressed just before landing, or just after leaving an edge, still counts.
const FORGIVENESS: f32 = 0.12;

/// Surfaces at least this level count as floor. Low, so quarter-pipes work.
const FLOOR_LEVEL: f32 = 0.2;
/// Moving away from the floor faster than this means taking off.
const TAKE_OFF: f32 = 2.0;
const SNAP: f32 = 0.25;

const WALL_REACH: f32 = 0.6;
const WALL_SPEED: f32 = 15.0;
const WALL_PUSH: f32 = 9.0;
/// You have to keep moving to stay on a wall.
const WALL_SLOWEST: f32 = 4.0;
const LEAP_OUT: f32 = 7.0;
const LEAP_UP: f32 = 9.0;
const LEAP_BOOST: f32 = 2.5;
/// How long before the wall you just left can be ridden again.
const WALL_REST: f32 = 0.35;

/// Moving in small fixed steps makes it feel the same at any frame rate.
const STEP: f32 = 1.0 / 120.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Surface {
    #[default]
    Air,
    /// Holds the direction pointing away from the surface, as does `Wall`.
    Floor(Vec3),
    Wall(Vec3),
}

#[derive(Component, Default)]
pub struct Skating {
    pub surface: Surface,
    /// How many times so far, for whoever wants to notice.
    pub jumps: u32,
    pub leaps: u32,
    jump_held: bool,
    /// Seconds left in which an early jump still counts.
    jump_early: f32,
    /// Seconds left in which a late jump still counts.
    jump_late: f32,
    /// Seconds left in which letting go still leaps, after riding off the end of `last_wall`.
    leap_late: f32,
    wall_rest: f32,
    last_wall: Vec3,
}

#[derive(Clone, Copy)]
pub struct Controls {
    /// Where to go, level with the ground and at most 1 long.
    pub wish: Vec3,
    pub jump: bool,
}

fn flat(vector: Vec3) -> Vec3 {
    vector.with_y(0.0)
}

/// The part of `vector` that runs along a surface.
fn along(vector: Vec3, normal: Vec3) -> Vec3 {
    vector - normal * vector.dot(normal)
}

pub fn shape() -> Collider {
    Collider::capsule(RADIUS, HEIGHT - RADIUS * 2.0)
}

/// Skating on a surface: turn towards `wish` while keeping speed, and push up to cruising.
fn roll(velocity: Vec3, wish: Vec3, seconds: f32) -> Vec3 {
    let speed = velocity.length();
    if wish.length() < 0.1 {
        return velocity.normalize_or_zero() * (speed - COAST * seconds).max(0.0);
    }
    if speed < 0.5 {
        return velocity + wish * PUSH * seconds;
    }
    let (heading, goal) = (velocity / speed, wish.normalize());
    if heading.dot(goal) < -0.5 {
        return heading * (speed - BRAKE * seconds).max(0.0);
    }
    let angle = heading.angle_between(goal);
    // Easy to turn when slow, and always wider beyond cruising speed.
    let rate = TURN * (CRUISE / speed).clamp(0.5, 2.5);
    let turned = angle.min(rate * seconds);
    let heading = if angle > 1e-3 {
        heading.slerp(goal, turned / angle).normalize()
    } else {
        goal
    };
    let mut speed = speed * (1.0 - TURN_COST * turned);
    if speed < CRUISE {
        speed = (speed + PUSH * wish.length() * seconds).min(CRUISE);
    } else {
        speed -= (speed - CRUISE) * FADE * seconds;
    }
    heading * speed
}

/// Steering in the air can't add speed beyond cruising.
fn steer_in_air(velocity: Vec3, wish: Vec3, seconds: f32) -> Vec3 {
    let limit = flat(velocity).length().max(CRUISE);
    let steered = (flat(velocity) + wish * AIR_PUSH * seconds).clamp_length_max(limit);
    steered.with_y(velocity.y - GRAVITY * seconds)
}

impl Skating {
    pub fn advance(
        &mut self,
        ground: &Ground,
        shape: &Collider,
        feet: &mut Vec3,
        velocity: &mut Vec3,
        controls: Controls,
        seconds: f32,
    ) {
        let steps = (seconds / STEP).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.step(ground, shape, feet, velocity, controls, seconds / steps);
        }
    }

    fn step(
        &mut self,
        ground: &Ground,
        shape: &Collider,
        feet: &mut Vec3,
        velocity: &mut Vec3,
        controls: Controls,
        seconds: f32,
    ) {
        for timer in [
            &mut self.jump_early,
            &mut self.jump_late,
            &mut self.leap_late,
            &mut self.wall_rest,
        ] {
            *timer = (*timer - seconds).max(0.0);
        }
        if controls.jump && !self.jump_held {
            self.jump_early = FORGIVENESS;
        }
        let let_go = self.jump_held && !controls.jump;
        self.jump_held = controls.jump;

        let mut centre = *feet + Vec3::Y * HEIGHT / 2.0;
        self.leave_wall(velocity, let_go);

        let was_on_floor = matches!(self.surface, Surface::Floor(_));
        if let Some(floor) = find_floor(ground, shape, centre, *velocity, was_on_floor) {
            centre.y -= (floor.distance - 0.01).max(0.0);
            self.on_floor(floor.normal, was_on_floor, velocity, controls, seconds);
        } else if let Some(wall) = self.find_wall(ground, shape, centre, *velocity, controls) {
            centre -= wall.normal * (wall.distance - 0.01).max(0.0);
            self.on_wall(wall.normal, velocity, controls, seconds);
        } else {
            if let Surface::Wall(_) = self.surface {
                self.leap_late = FORGIVENESS;
            }
            self.surface = Surface::Air;
            *velocity = steer_in_air(*velocity, controls.wish, seconds);
        }
        // Off the ground, but recently enough on it.
        if self.jump_early > 0.0 && self.jump_late > 0.0 {
            self.jump(velocity, Vec3::Y);
        }

        *velocity = velocity.clamp_length_max(TOP_SPEED);
        let (moved, left) = ground.slide(shape, centre, *velocity, seconds);
        *feet = moved - Vec3::Y * HEIGHT / 2.0;
        *velocity = left;
    }

    fn jump(&mut self, velocity: &mut Vec3, normal: Vec3) {
        velocity.y = velocity.y.max(0.0);
        *velocity += (normal + Vec3::Y).normalize() * JUMP;
        self.surface = Surface::Air;
        self.jumps += 1;
        self.jump_early = 0.0;
        self.jump_late = 0.0;
    }

    fn on_floor(
        &mut self,
        normal: Vec3,
        was_on_floor: bool,
        velocity: &mut Vec3,
        controls: Controls,
        seconds: f32,
    ) {
        let speed = velocity.length();
        let mut rolling = along(*velocity, normal);
        // Rolling from flat into a ramp bends your speed upwards instead of losing some.
        if was_on_floor && velocity.dot(normal) > -0.6 * speed {
            rolling = rolling.normalize_or_zero() * speed;
        }
        let wish = along(controls.wish, normal).normalize_or_zero() * controls.wish.length();
        *velocity = roll(rolling, wish, seconds);

        let resting = wish == Vec3::ZERO && velocity.length() < 0.5 && normal.y > 0.95;
        if resting {
            *velocity = Vec3::ZERO;
        } else {
            *velocity += along(Vec3::NEG_Y * GRAVITY, normal) * seconds;
        }

        self.surface = Surface::Floor(normal);
        self.jump_late = FORGIVENESS;
        self.last_wall = Vec3::ZERO;
        if self.jump_early > 0.0 {
            self.jump(velocity, normal);
        }
    }

    fn find_wall(
        &self,
        ground: &Ground,
        shape: &Collider,
        centre: Vec3,
        velocity: Vec3,
        controls: Controls,
    ) -> Option<Touch> {
        let moving = flat(velocity);
        if !controls.jump || moving.length() < WALL_SLOWEST {
            return None;
        }
        let side = moving.normalize().cross(Vec3::Y);
        let mut directions = vec![side, -side, moving, controls.wish];
        if let Surface::Wall(normal) = self.surface {
            directions.insert(0, -normal);
        }
        directions
            .into_iter()
            .filter_map(|direction| ground.touch(shape, centre, direction, WALL_REACH))
            .filter(|wall| wall.normal.y.abs() < FLOOR_LEVEL)
            // Heading straight into a wall is a crash, not a ride.
            .filter(|wall| along(moving, wall.normal).length() > 0.35 * moving.length())
            .filter(|wall| self.wall_rest == 0.0 || wall.normal.dot(self.last_wall) < 0.7)
            .min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    fn on_wall(&mut self, normal: Vec3, velocity: &mut Vec3, controls: Controls, seconds: f32) {
        let normal = flat(normal).normalize();
        let heading = along(flat(*velocity), normal).normalize();
        let mut speed = flat(*velocity).length();
        if controls.wish.dot(heading) < -0.5 {
            speed -= BRAKE * seconds;
        } else if speed < WALL_SPEED {
            speed = (speed + WALL_PUSH * seconds).min(WALL_SPEED);
        }
        // Rising carries you up a little, and falling stops almost at once.
        let settle = if velocity.y > 0.0 { 3.5 } else { 12.0 };
        let vertical = velocity.y * (-settle * seconds).exp();

        *velocity = heading * speed + Vec3::Y * vertical;
        self.surface = Surface::Wall(normal);
        self.last_wall = normal;
        self.jump_early = 0.0;
        self.jump_late = 0.0;
    }

    fn leave_wall(&mut self, velocity: &mut Vec3, let_go: bool) {
        let riding = matches!(self.surface, Surface::Wall(_));
        if !let_go || !(riding || self.leap_late > 0.0) {
            return;
        }
        let ahead = flat(*velocity).normalize_or_zero() * LEAP_BOOST;
        *velocity += ahead + self.last_wall * LEAP_OUT;
        velocity.y = velocity.y.max(0.0) + LEAP_UP;
        self.surface = Surface::Air;
        self.leaps += 1;
        self.wall_rest = WALL_REST;
        self.leap_late = 0.0;
    }
}

fn find_floor(
    ground: &Ground,
    shape: &Collider,
    centre: Vec3,
    velocity: Vec3,
    was_on_floor: bool,
) -> Option<Touch> {
    let reach = if was_on_floor { SNAP } else { 0.04 };
    ground
        .touch(shape, centre, Vec3::NEG_Y, reach)
        .filter(|floor| floor.normal.y > FLOOR_LEVEL)
        .filter(|floor| velocity.dot(floor.normal) < TAKE_OFF)
}
