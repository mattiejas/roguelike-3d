//! The players, the input of the one on this computer, and the over-the-shoulder camera.

use avian3d::prelude::Collider;
use bevy::{
    anti_alias::fxaa::Fxaa,
    core_pipeline::{
        prepass::{DepthPrepass, NormalPrepass},
        tonemapping::{DebandDither, Tonemapping},
    },
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
};

use crate::{
    GameState, Step,
    combat::{Downed, FireCooldown, Health, KillCount, SafeTime},
    demo::{Options, is_scripted},
    flow::{HeldFromMenu, Screen, part_of_run},
    ground::Ground,
    items::Inventory,
    playground::START,
    settings::{Setting, Settings},
    skate::{Controls, Skating, Surface, shape},
    skater::{self, Part},
    toon::{ToonMaterial, toon},
};

const MOUSE_SENSITIVITY: f32 = 0.0025;
/// How much the view widens with speed, in degrees.
const SPEED_VIEW: f32 = 18.0;

/// How far apart players start.
const ELBOW_ROOM: f32 = 2.0;
/// From the feet up to where the camera turns around.
const HEAD: Vec3 = Vec3::new(0.0, 1.7, 0.0);

/// Everyone in the Run, with all that is their own.
#[derive(Component, Default)]
#[require(
    Look,
    Intent,
    Velocity,
    Skating,
    Health = Health::full(100.0),
    SafeTime,
    FireCooldown,
    KillCount,
    Inventory,
    Transform,
    Visibility
)]
pub struct Player;

/// The one player controlled on this computer, who the camera and HUD follow.
#[derive(Component)]
#[require(Player)]
pub struct LocalPlayer;

/// The visible parts of a player.
#[derive(Component)]
struct Figure {
    /// Leans without affecting aim or collision.
    body: Entity,
    /// Point where the player is going, while the rest faces where they aim.
    legs: Entity,
}

#[derive(Component, Default)]
pub struct Velocity(pub Vec3);

/// What a player wants to do this frame. The demo mode writes this instead of the keyboard.
#[derive(Component, Default)]
pub struct Intent {
    /// x is right, y is forward, relative to the camera.
    pub movement: Vec2,
    pub jump: bool,
    pub fire: bool,
    /// Use what is near, such as the Teleporter. Only true in the frame of the press.
    pub interact: bool,
}

/// Where a player looks, which is also where they aim.
#[derive(Component)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
    /// Where they look from: their camera. Only their own computer knows where walls and
    /// speed have moved it, and shots have to land under the crosshair they see.
    pub eye: Vec3,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.15,
            eye: START + HEAD,
        }
    }
}

impl Look {
    pub fn rotation(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Projection::from(PerspectiveProjection::default()),
        // Keep the flat colours exactly as authored.
        Tonemapping::None,
        DebandDither::Disabled,
        // The toon shader draws outlines from these. FXAA smooths the ink, which MSAA can't.
        DepthPrepass,
        NormalPrepass,
        Msaa::Off,
        Fxaa::default(),
        Transform::default(),
    ));
}

fn spawn_players(
    mut commands: Commands,
    options: Res<Options>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToonMaterial>>,
) {
    let mut dress = |parts: Vec<Part>| {
        let paint = |part: Part| {
            let material = MeshMaterial3d(materials.add(toon(part.color)));
            (Mesh3d(meshes.add(part.mesh)), material, part.transform)
        };
        parts.into_iter().map(paint).collect()
    };
    let (upper, lower): (Vec<_>, Vec<_>) = (dress(skater::body()), dress(skater::legs()));

    for index in 0..=options.idle {
        let mut group = |parts: &[(Mesh3d, MeshMaterial3d<ToonMaterial>, Transform)]| {
            let mut group = commands.spawn((Transform::default(), Visibility::default()));
            group.with_children(|group| {
                for part in parts {
                    group.spawn(part.clone());
                }
            });
            group.id()
        };
        let (body, legs) = (group(&upper), group(&lower));
        commands.entity(body).add_child(legs);
        let mut player = commands.spawn((
            Player,
            Figure { body, legs },
            part_of_run(),
            Transform::from_translation(start(index)),
        ));
        player.add_child(body);
        if index == 0 {
            player.insert(LocalPlayer);
        }
    }
}

/// Where each player starts, next to each other.
pub fn start(index: usize) -> Vec3 {
    START + Vec3::X * ELBOW_ROOM * index as f32
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    settings: Res<Settings>,
    held: Res<HeldFromMenu>,
    player: Single<(&mut Look, &mut Intent), With<LocalPlayer>>,
) {
    let (mut look, mut intent) = player.into_inner();
    let mut turn = mouse.delta * MOUSE_SENSITIVITY * settings.get(Setting::MouseSensitivity);
    if settings.is_on(Setting::InvertLook) {
        turn.y = -turn.y;
    }
    look.yaw -= turn.x;
    look.pitch = (look.pitch - turn.y).clamp(-1.3, 1.0);

    let axis = |negative, positive| {
        keys.pressed(positive) as i8 as f32 - keys.pressed(negative) as i8 as f32
    };
    intent.movement = Vec2::new(
        axis(KeyCode::KeyA, KeyCode::KeyD),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    );
    intent.jump = keys.pressed(KeyCode::Space) && !held.jump;
    intent.fire = buttons.pressed(MouseButton::Left) && !held.fire;
    intent.interact = keys.just_pressed(KeyCode::KeyE);
}

/// A player's collision shape, built once.
struct Shape(Collider);

impl Default for Shape {
    fn default() -> Self {
        Self(shape())
    }
}

fn move_players(
    time: Res<Time>,
    ground: Ground,
    shape: Local<Shape>,
    mut players: Query<
        (
            &mut Transform,
            &mut Velocity,
            &mut Skating,
            &Look,
            &Intent,
            Has<Downed>,
        ),
        With<Player>,
    >,
) {
    for (mut transform, mut velocity, mut skating, look, intent, downed) in &mut players {
        let facing = Quat::from_rotation_y(look.yaw);
        let wish = facing * Vec3::new(intent.movement.x, 0.0, -intent.movement.y);
        let mut controls = Controls {
            wish: wish.clamp_length_max(1.0),
            jump: intent.jump,
        };
        let mut feet = transform.translation;
        if downed {
            // Lying there, they still fall and slide, but without a say in it.
            controls = Controls {
                wish: Vec3::ZERO,
                jump: false,
            };
            feet -= Downed::LIFT;
        } else {
            transform.rotation = facing;
        }
        skating.advance(
            &ground,
            &shape.0,
            &mut feet,
            &mut velocity.0,
            controls,
            time.delta_secs(),
        );
        if feet.y < -15.0 {
            feet = START;
            velocity.0 = Vec3::ZERO;
        }
        transform.translation = match downed {
            true => feet + Downed::LIFT,
            false => feet,
        };
    }
}

/// Lean with slopes and away from walls, and point the legs where they're going.
fn pose(
    time: Res<Time>,
    players: Query<(&Transform, &Velocity, &Skating, &Figure), Without<Downed>>,
    mut parts: Query<&mut Transform, Without<Figure>>,
) {
    let blend = 1.0 - (-12.0 * time.delta_secs()).exp();
    for (player, velocity, skating, figure) in &players {
        let up = match skating.surface {
            Surface::Air => Vec3::Y,
            Surface::Floor(normal) => normal + velocity.0.with_y(0.0) * 0.012,
            Surface::Wall(normal) => Vec3::Y + normal * 0.6,
        };
        let to_local = player.rotation.inverse();
        let lean = Quat::from_rotation_arc(Vec3::Y, (to_local * up).normalize());
        if let Ok(mut body) = parts.get_mut(figure.body) {
            body.rotation = body.rotation.slerp(lean, blend);
        }

        let heading = to_local * velocity.0;
        if heading.xz().length() > 1.0
            && let Ok(mut legs) = parts.get_mut(figure.legs)
        {
            let turn = Quat::from_rotation_y((-heading.x).atan2(-heading.z));
            legs.rotation = legs.rotation.slerp(turn, blend);
        }
    }
}

/// How far the camera has moved towards where it wants to be.
#[derive(Resource)]
pub struct Rig {
    /// Which shoulder to look over: 1 is right, -1 is left.
    shoulder: f32,
    /// How fast it looks like you're going, from 0 to 1.
    rush: f32,
    tilt: f32,
}

impl Default for Rig {
    fn default() -> Self {
        Self {
            shoulder: 1.0,
            rush: 0.0,
            tilt: 0.0,
        }
    }
}

/// Swap shoulders to stay out of walls, and widen and tilt the view with speed.
fn steady_camera(
    time: Res<Time>,
    settings: Res<Settings>,
    mut rig: ResMut<Rig>,
    player: Single<(&Look, &Velocity, &Skating), With<LocalPlayer>>,
    mut projection: Single<&mut Projection, With<Camera3d>>,
) {
    let (look, velocity, skating) = *player;
    let right = look.rotation() * Vec3::X;
    // Above zero when riding a wall on the left, below zero when it's on the right.
    let wall = match skating.surface {
        Surface::Wall(normal) => normal.dot(right),
        _ => 0.0,
    };
    let ease = |rate: f32| 1.0 - (-rate * time.delta_secs()).exp();
    let shoulder = match wall {
        side if side > 0.3 => 1.0,
        side if side < -0.3 => -1.0,
        _ => rig.shoulder.signum(),
    };
    rig.shoulder += (shoulder - rig.shoulder) * ease(6.0);
    rig.tilt += (-wall * 0.12 - rig.tilt) * ease(7.0);
    let rush = ((velocity.0.length() - 9.0) / 14.0).clamp(0.0, 1.0);
    rig.rush += (rush - rig.rush) * ease(4.0);

    if let Projection::Perspective(view) = &mut **projection {
        let degrees = settings.get(Setting::FieldOfView) + SPEED_VIEW * rig.rush;
        view.fov = degrees.to_radians();
    }
}

pub fn follow_player(
    rig: Option<Res<Rig>>,
    ground: Ground,
    player: Single<(&Transform, &mut Look), With<LocalPlayer>>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<LocalPlayer>)>,
) {
    let (player, mut look) = player.into_inner();
    let (shoulder, tilt) = rig.map_or((1.0, 0.0), |rig| (rig.shoulder, rig.tilt));
    let rotation = look.rotation();
    let head = player.translation + HEAD;
    let offset = rotation * Vec3::new(0.9 * shoulder, 0.5, 5.5);
    let (direction, length) = (offset.normalize(), offset.length());
    // Pull in when a wall is in the way.
    let distance = (ground.ray(head, direction, length + 0.3) - 0.3).max(0.6);
    camera.translation = head + direction * distance;
    camera.rotation = rotation * Quat::from_rotation_z(tilt);
    look.eye = camera.translation;
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Rig>()
        .add_systems(Startup, spawn_camera)
        .add_systems(OnEnter(GameState::Playing), spawn_players)
        .add_systems(
            Update,
            (
                read_input
                    .in_set(Step::Input)
                    .run_if(in_state(Screen::Playing).and_then(not(is_scripted))),
                move_players.in_set(Step::Move),
                (
                    pose.run_if(in_state(GameState::Playing)),
                    steady_camera,
                    follow_player,
                )
                    .chain()
                    .in_set(Step::Present),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    use avian3d::prelude::Collider;

    use crate::{ground::testing, playground, skate::CRUISE};

    /// A player in a world made of `colliders`, driven by writing to `Intent`.
    struct Ride {
        app: App,
        player: Entity,
        fps: f32,
    }

    impl Ride {
        fn start(
            fps: f32,
            colliders: Vec<(Collider, Transform)>,
            position: Vec3,
            velocity: Vec3,
        ) -> Self {
            let mut app = testing::app(fps, colliders);
            app.add_systems(Update, move_players);
            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::from_translation(position),
                    Velocity(velocity),
                ))
                .id();
            Self { app, player, fps }
        }

        fn playground(position: Vec3, velocity: Vec3) -> Self {
            Self::start(60.0, playground::colliders(), position, velocity)
        }

        /// Hold these controls for a while. Forward is -z and right is +x.
        fn hold(&mut self, movement: Vec2, jump: bool, seconds: f32) {
            *self.app.world_mut().get_mut(self.player).unwrap() = Intent {
                movement,
                jump,
                ..default()
            };
            for _ in 0..(seconds * self.fps).round() as usize {
                self.app.update();
            }
        }

        fn position(&self) -> Vec3 {
            let world = self.app.world();
            world.get::<Transform>(self.player).unwrap().translation
        }

        fn velocity(&self) -> Vec3 {
            self.app.world().get::<Velocity>(self.player).unwrap().0
        }

        fn surface(&self) -> Surface {
            let world = self.app.world();
            world.get::<Skating>(self.player).unwrap().surface
        }
    }

    fn open_floor() -> Vec<(Collider, Transform)> {
        vec![(
            Collider::cuboid(400.0, 2.0, 400.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
        )]
    }

    /// The open floor plus a long wall whose face is at x = 5.
    fn long_wall() -> Vec<(Collider, Transform)> {
        let mut world = open_floor();
        world.push((
            Collider::cuboid(1.0, 40.0, 400.0),
            Transform::from_xyz(5.5, 20.0, 0.0),
        ));
        world
    }

    #[test]
    fn pushing_builds_speed_and_stopping_takes_a_while() {
        let mut ride = Ride::start(60.0, open_floor(), Vec3::Y * 0.1, Vec3::ZERO);
        ride.hold(Vec2::Y, false, 0.3);
        let early = ride.velocity().length();
        ride.hold(Vec2::Y, false, 2.0);
        let cruising = ride.velocity().length();
        assert!(early > 2.0 && early < 0.6 * CRUISE, "early: {early}");
        assert!((cruising - CRUISE).abs() < 0.5, "cruising: {cruising}");

        ride.hold(Vec2::ZERO, false, 1.0);
        assert!(ride.velocity().length() > 0.7 * CRUISE, "still coasting");
        ride.hold(Vec2::ZERO, false, 6.0);
        assert_eq!(ride.velocity(), Vec3::ZERO, "comes to rest");
    }

    #[test]
    fn turning_carries_speed() {
        let mut ride = Ride::start(60.0, open_floor(), Vec3::Y * 0.02, Vec3::NEG_Z * 18.0);
        ride.hold(Vec2::X, false, 1.2);
        let velocity = ride.velocity();
        assert!(velocity.x > 0.95 * velocity.length(), "turned: {velocity}");
        assert!(velocity.length() > 14.0, "kept its speed: {velocity}");
    }

    #[test]
    fn holding_jump_rides_a_wall_without_falling() {
        let start = Vec3::new(4.0, 3.0, 0.0);
        let mut ride = Ride::start(60.0, long_wall(), start, Vec3::new(3.0, 0.0, -12.0));
        ride.hold(Vec2::Y, true, 1.0);
        assert!(matches!(ride.surface(), Surface::Wall(_)));
        let height = ride.position().y;
        ride.hold(Vec2::Y, true, 4.0);
        assert!((ride.position().y - height).abs() < 0.2, "kept its height");
        assert!(ride.velocity().length() > CRUISE, "gained speed");

        let before = ride.velocity().length();
        ride.hold(Vec2::Y, false, 0.1);
        let after = ride.velocity();
        assert!(after.x < -3.0 && after.y > 3.0, "leapt away: {after}");
        assert!(after.length() > before + 1.0, "leapt faster: {after}");
    }

    #[test]
    fn not_holding_jump_falls_past_a_wall() {
        let start = Vec3::new(4.0, 6.0, 0.0);
        let mut ride = Ride::start(60.0, long_wall(), start, Vec3::new(3.0, 0.0, -12.0));
        ride.hold(Vec2::Y, false, 1.5);
        assert!(ride.position().y < 0.1);
    }

    #[test]
    fn a_wall_drops_you_when_you_stop_moving() {
        let start = Vec3::new(4.4, 6.0, 0.0);
        let mut ride = Ride::start(60.0, long_wall(), start, Vec3::NEG_Z * 10.0);
        // Long enough to brake and fall, and maybe to catch the wall again going backwards.
        ride.hold(Vec2::NEG_Y, true, 1.6);
        assert!(ride.position().y < 3.0, "{}", ride.position());
    }

    #[test]
    fn jumping_beside_a_wall_starts_a_ride() {
        let start = Vec3::new(4.4, 0.02, 0.0);
        let mut ride = Ride::start(60.0, long_wall(), start, Vec3::NEG_Z * 12.0);
        ride.hold(Vec2::Y, false, 0.1);
        ride.hold(Vec2::Y, true, 1.5);
        assert!(matches!(ride.surface(), Surface::Wall(_)));
        assert!(ride.position().y > 1.5, "{}", ride.position());
    }

    #[test]
    fn a_ride_follows_the_bend_all_the_way_round() {
        let start = Vec3::new(14.3, 2.0, -26.0);
        let mut ride = Ride::playground(start, Vec3::new(0.0, 4.0, -14.0));
        while ride.position().x > -12.0 && matches!(ride.surface(), Surface::Wall(_) | Surface::Air)
        {
            ride.hold(Vec2::ZERO, true, 0.1);
        }
        let end = ride.position();
        assert!(end.x < -12.0 && end.y > 1.5, "ended at {end}");
    }

    #[test]
    fn the_kicker_and_a_jump_clear_the_gap() {
        let mut ride = Ride::playground(Vec3::new(0.0, 0.05, 30.0), Vec3::NEG_Z * 12.0);
        while ride.position().z > 9.8 {
            ride.hold(Vec2::Y, false, 1.0 / 60.0);
        }
        assert!(ride.position().y > 2.0, "went up: {}", ride.position());
        ride.hold(Vec2::Y, true, 0.1);
        ride.hold(Vec2::Y, false, 1.1);
        let landed = ride.position();
        assert!((landed.y - 2.4).abs() < 0.1, "on the platform: {landed}");
    }

    #[test]
    fn quarter_pipes_send_you_up_and_back() {
        let mut ride = Ride::playground(Vec3::new(30.0, 0.05, 0.0), Vec3::X * 16.0);
        let (mut highest, mut fastest_back) = (0.0f32, 0.0f32);
        for _ in 0..240 {
            ride.hold(Vec2::ZERO, false, 1.0 / 60.0);
            highest = highest.max(ride.position().y);
            fastest_back = fastest_back.max(-ride.velocity().x);
        }
        assert!(highest > 3.0, "climbed to {highest}");
        assert!(fastest_back > 8.0, "came back at {fastest_back}");
    }

    #[test]
    fn it_feels_the_same_at_any_frame_rate() {
        let finish = |fps: f32| {
            let start = Vec3::new(4.0, 0.02, 0.0);
            let mut ride = Ride::start(fps, long_wall(), start, Vec3::ZERO);
            ride.hold(Vec2::Y, false, 1.0);
            ride.hold(Vec2::new(0.5, 1.0), true, 1.0);
            ride.hold(Vec2::Y, false, 0.5);
            ride.position()
        };
        let (slow, fast) = (finish(30.0), finish(240.0));
        assert!(slow.distance(fast) < 1.0, "30 fps: {slow}, 240 fps: {fast}");
    }

    /// Skate around at random and make sure nothing lets you out of the world.
    fn wander(seed: u64) {
        let mut rng = crate::rng::Rng::new(seed);
        let mut ride = Ride::playground(playground::START, Vec3::ZERO);
        for _ in 0..240 {
            let movement = Vec2::new(rng.range(-1.0, 1.0), rng.range(-0.4, 1.0));
            let mut look = ride.app.world_mut().get_mut::<Look>(ride.player).unwrap();
            look.yaw += rng.range(-1.2, 1.2);
            ride.hold(movement.normalize_or_zero(), rng.chance(0.6), 0.25);
            let at = ride.position();
            let limit = playground::HALF_SIZE + 0.1;
            assert!(at.is_finite() && ride.velocity().is_finite());
            assert!(at.y > -0.1, "seed {seed} fell through at {at}");
            assert!(
                at.y > 9.0 || (at.x.abs() < limit && at.z.abs() < limit),
                "seed {seed} went through a wall at {at}"
            );
        }
    }

    #[test]
    fn nothing_lets_you_through() {
        std::thread::scope(|scope| {
            for seed in 1..=8 {
                scope.spawn(move || wander(seed * 7919));
            }
        });
    }

    #[test]
    fn the_mouse_turns_as_fast_and_in_the_direction_you_set() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Settings>()
            .init_resource::<HeldFromMenu>()
            .insert_resource(AccumulatedMouseMotion {
                delta: Vec2::new(100.0, 40.0),
            })
            .add_systems(Update, read_input);
        let player = app.world_mut().spawn(LocalPlayer).id();
        let mut turn = |settings: Settings| {
            app.insert_resource(settings);
            app.world_mut().entity_mut(player).insert(Look {
                yaw: 0.0,
                pitch: 0.0,
                ..default()
            });
            app.update();
            let look = app.world().get::<Look>(player).unwrap();
            Vec2::new(look.yaw, look.pitch)
        };

        let normal = turn(Settings::default());
        assert!(normal.x < 0.0, "right turns right");
        assert!(normal.y < 0.0, "down looks down");

        let mut settings = Settings::default();
        settings.set(Setting::MouseSensitivity, 2.0);
        settings.set(Setting::InvertLook, 1.0);
        let changed = turn(settings);
        assert!((changed - normal * Vec2::new(2.0, -2.0)).length() < 1e-5);
    }

    #[test]
    fn a_press_meant_for_a_menu_neither_jumps_nor_shoots() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .add_systems(Update, read_input);
        let player = app.world_mut().spawn(LocalPlayer).id();
        let world = app.world_mut();
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::Space);
        let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
        buttons.press(MouseButton::Left);
        for held in [true, false] {
            app.insert_resource(HeldFromMenu {
                jump: held,
                fire: held,
            });
            app.update();
            let intent = app.world().get::<Intent>(player).unwrap();
            assert_eq!((intent.jump, intent.fire), (!held, !held));
        }
    }

    #[test]
    fn the_key_to_use_things_counts_once_per_press() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .init_resource::<HeldFromMenu>()
            .add_systems(Update, read_input);
        let player = app.world_mut().spawn(LocalPlayer).id();
        let mut interacts = |change: fn(&mut ButtonInput<KeyCode>)| {
            change(&mut app.world_mut().resource_mut());
            app.update();
            app.world().get::<Intent>(player).unwrap().interact
        };
        assert!(!interacts(|_| {}));
        assert!(interacts(|keys| keys.press(KeyCode::KeyE)));
        assert!(!interacts(|keys| keys.clear()), "still held");
    }

    #[test]
    fn everyone_skates_their_own_way() {
        let mut ride = Ride::start(60.0, open_floor(), Vec3::Y * 0.02, Vec3::ZERO);
        let place = Transform::from_xyz(3.0, 0.02, 0.0);
        let world = ride.app.world_mut();
        let turned = Look {
            yaw: std::f32::consts::FRAC_PI_2,
            ..default()
        };
        let other = world.spawn((Player, place, turned)).id();
        ride.hold(Vec2::Y, false, 1.0);
        let at = |ride: &Ride| {
            ride.app
                .world()
                .get::<Transform>(other)
                .unwrap()
                .translation
        };
        assert!(ride.position().z < -3.0);
        assert!((at(&ride) - place.translation).length() < 0.1, "idle");

        let world = ride.app.world_mut();
        world.get_mut::<Intent>(other).unwrap().movement = Vec2::Y;
        ride.hold(Vec2::ZERO, false, 1.0);
        let moved = at(&ride) - place.translation;
        assert!(moved.x < -3.0 && moved.z.abs() < 0.1, "their way: {moved}");
    }

    #[test]
    fn a_downed_player_falls_and_lies_still() {
        let mut ride = Ride::start(60.0, open_floor(), Vec3::Y * 4.0, Vec3::ZERO);
        ride.app.world_mut().entity_mut(ride.player).insert(Downed);
        ride.hold(Vec2::Y, true, 2.0);
        assert!(ride.position().distance(Downed::LIFT) < 0.05);
    }

    #[test]
    fn an_option_adds_idle_players_next_to_you() {
        let players = |args: &[&str]| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Mesh>()
                .init_asset::<ToonMaterial>()
                .insert_resource(Options::from_args(args.iter().map(|arg| arg.to_string())))
                .add_systems(Startup, spawn_players);
            app.update();
            let world = app.world_mut();
            let mut players =
                world.query_filtered::<(&Transform, Has<LocalPlayer>), With<Player>>();
            let mut players: Vec<_> = players
                .iter(world)
                .map(|(place, local)| (place.translation, local))
                .collect();
            players.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
            players
        };
        assert_eq!(players(&[]), [(START, true)]);
        let beside = START + Vec3::X * ELBOW_ROOM;
        assert_eq!(players(&["--idle", "1"]), [(START, true), (beside, false)]);
    }

    #[test]
    fn the_camera_and_keys_belong_to_the_player_on_this_computer() {
        let mut app = testing::app(60.0, []);
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyW);
        app.insert_resource(keys)
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Settings>()
            .init_resource::<HeldFromMenu>()
            .insert_resource(AccumulatedMouseMotion {
                delta: Vec2::new(100.0, 0.0),
            })
            .add_systems(Update, (read_input, follow_player).chain());
        let world = app.world_mut();
        let other = world.spawn((Player, Transform::from_xyz(-50.0, 0.0, 0.0)));
        let other = other.id();
        let you = world.spawn((LocalPlayer, Transform::from_xyz(50.0, 0.0, 0.0)));
        let you = you.id();
        let camera = (Camera3d::default(), Transform::default());
        let camera = world.spawn(camera).id();
        app.update();

        let world = app.world();
        let eye = world.get::<Transform>(camera).unwrap().translation;
        assert!(eye.distance(Vec3::X * 50.0) < 7.0, "camera at {eye}");
        let of = |player| {
            let look = world.get::<Look>(player).unwrap();
            let intent = world.get::<Intent>(player).unwrap();
            (look.yaw != 0.0, look.eye == eye, intent.movement)
        };
        assert_eq!(of(you), (true, true, Vec2::Y));
        assert_eq!(of(other), (false, false, Vec2::ZERO));
    }
}
