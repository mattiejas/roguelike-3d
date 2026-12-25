//! The player, their input, and the over-the-shoulder camera.

use bevy::{
    anti_alias::fxaa::Fxaa,
    core_pipeline::{
        prepass::{DepthPrepass, NormalPrepass},
        tonemapping::{DebandDither, Tonemapping},
    },
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

use crate::{
    GameState, Step,
    arena::Blocks,
    combat::{FireCooldown, Health},
    demo::is_demo,
    items::Inventory,
    toon::{ToonMaterial, toon},
};

pub const RADIUS: f32 = 0.45;
pub const HEIGHT: f32 = 1.8;
const SPEED: f32 = 8.5;
const JUMP_SPEED: f32 = 10.0;
const GRAVITY: f32 = 26.0;
const MOUSE_SENSITIVITY: f32 = 0.0025;

#[derive(Component)]
pub struct Player;

#[derive(Component, Default)]
pub struct Velocity(pub Vec3);

/// What the player wants to do this frame. The demo mode writes this instead of the keyboard.
#[derive(Resource, Default)]
pub struct Intent {
    /// x is right, y is forward, relative to the camera.
    pub movement: Vec2,
    pub jump: bool,
    pub fire: bool,
}

/// Where the camera looks, which is also where the player aims.
#[derive(Resource)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.15,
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
        Projection::from(PerspectiveProjection {
            fov: 60f32.to_radians(),
            ..default()
        }),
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

fn spawn_player(
    mut commands: Commands,
    mut look: ResMut<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToonMaterial>>,
) {
    *look = Look::default();
    let suit = materials.add(toon(Color::srgb(0.95, 0.45, 0.25)));
    let visor = materials.add(toon(Color::srgb(0.35, 0.85, 0.95)));
    let metal = materials.add(toon(Color::srgb(0.32, 0.32, 0.42)));

    commands.spawn((
        Player,
        DespawnOnExit(GameState::Dead),
        Velocity::default(),
        Health::full(100.0),
        FireCooldown::default(),
        Inventory::default(),
        Transform::from_xyz(0.0, 0.0, 9.0),
        Visibility::default(),
        children![
            (
                Mesh3d(meshes.add(Capsule3d::new(RADIUS, HEIGHT - RADIUS * 2.0))),
                MeshMaterial3d(suit),
                Transform::from_xyz(0.0, HEIGHT / 2.0, 0.0),
            ),
            (
                Mesh3d(meshes.add(Capsule3d::new(0.17, 0.3))),
                MeshMaterial3d(visor),
                Transform::from_xyz(0.0, 1.42, -0.34)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ),
            (
                Mesh3d(meshes.add(Cuboid::new(0.4, 0.65, 0.25))),
                MeshMaterial3d(metal.clone()),
                Transform::from_xyz(0.0, 1.0, 0.48),
            ),
            (
                Mesh3d(meshes.add(Cuboid::new(0.16, 0.2, 0.75))),
                MeshMaterial3d(metal),
                Transform::from_xyz(0.55, 1.0, -0.35),
            ),
        ],
    ));
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut cursor: Single<&mut CursorOptions>,
    mut look: ResMut<Look>,
    mut intent: ResMut<Intent>,
) {
    let was_captured = cursor.grab_mode == CursorGrabMode::Locked;
    if keys.just_pressed(KeyCode::Escape) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    } else if buttons.just_pressed(MouseButton::Left) && !was_captured {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }

    if was_captured {
        look.yaw -= mouse.delta.x * MOUSE_SENSITIVITY;
        look.pitch = (look.pitch - mouse.delta.y * MOUSE_SENSITIVITY).clamp(-1.3, 1.0);
    }

    let axis = |negative, positive| {
        keys.pressed(positive) as i8 as f32 - keys.pressed(negative) as i8 as f32
    };
    intent.movement = Vec2::new(
        axis(KeyCode::KeyA, KeyCode::KeyD),
        axis(KeyCode::KeyS, KeyCode::KeyW),
    );
    intent.jump = keys.pressed(KeyCode::Space);
    // The click that captures the mouse shouldn't also shoot.
    intent.fire = was_captured && buttons.pressed(MouseButton::Left);
}

fn move_player(
    time: Res<Time>,
    intent: Res<Intent>,
    look: Res<Look>,
    blocks: Res<Blocks>,
    player: Single<(&mut Transform, &mut Velocity), With<Player>>,
) {
    let (mut transform, mut velocity) = player.into_inner();
    let dt = time.delta_secs();
    let facing = Quat::from_rotation_y(look.yaw);

    let wish = facing * Vec3::new(intent.movement.x, 0.0, -intent.movement.y);
    let target = wish.clamp_length_max(1.0) * SPEED;
    let on_floor =
        transform.translation.y <= blocks.floor_below(transform.translation, RADIUS) + 0.01;

    // Snappy on the ground, a little floaty in the air.
    let response = if on_floor { 14.0 } else { 5.0 };
    let blend = 1.0 - (-response * dt).exp();
    velocity.0.x += (target.x - velocity.0.x) * blend;
    velocity.0.z += (target.z - velocity.0.z) * blend;
    velocity.0.y -= GRAVITY * dt;
    if on_floor && intent.jump {
        velocity.0.y = JUMP_SPEED;
    }

    let moved = transform.translation + velocity.0 * dt;
    let mut position = blocks.push_out(moved, RADIUS, HEIGHT);
    let floor = blocks.floor_below(position, RADIUS);
    if position.y <= floor && velocity.0.y <= 0.0 {
        position.y = floor;
        velocity.0.y = 0.0;
    }
    transform.translation = position;
    transform.rotation = facing;
}

pub fn follow_player(
    look: Res<Look>,
    blocks: Res<Blocks>,
    player: Single<&Transform, With<Player>>,
    mut camera: Single<&mut Transform, (With<Camera3d>, Without<Player>)>,
) {
    let rotation = look.rotation();
    let head = player.translation + Vec3::Y * 1.7;
    let offset = rotation * Vec3::new(0.9, 0.5, 5.5);
    let (direction, length) = (offset.normalize(), offset.length());
    // Pull in when a wall is in the way.
    let distance = (blocks.ray(head, direction, length + 0.3) - 0.3).max(0.6);
    camera.translation = head + direction * distance;
    camera.rotation = rotation;
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Intent>()
        .init_resource::<Look>()
        .add_systems(Startup, spawn_camera)
        .add_systems(OnEnter(GameState::Playing), spawn_player)
        .add_systems(
            Update,
            (
                read_input.in_set(Step::Input).run_if(not(is_demo)),
                move_player
                    .in_set(Step::Move)
                    .run_if(in_state(GameState::Playing)),
                follow_player.in_set(Step::Present),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_captures_the_mouse_before_it_shoots() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Intent>()
            .init_resource::<Look>()
            .insert_resource(AccumulatedMouseMotion {
                delta: Vec2::new(100.0, 0.0),
            })
            .add_systems(Update, read_input);
        let window = app.world_mut().spawn(CursorOptions::default()).id();
        let grab = |app: &App| app.world().get::<CursorOptions>(window).unwrap().grab_mode;
        let press = |app: &mut App, button| {
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(button);
        };

        app.update();
        assert_eq!(
            app.world().resource::<Look>().yaw,
            0.0,
            "mouse is still free"
        );

        press(&mut app, MouseButton::Left);
        app.update();
        assert_eq!(grab(&app), CursorGrabMode::Locked);
        assert!(!app.world().resource::<Intent>().fire);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.update();
        let intent = app.world().resource::<Intent>();
        assert!(intent.fire);
        assert_eq!(intent.movement, Vec2::Y);
        assert!(
            app.world().resource::<Look>().yaw < 0.0,
            "right turns right"
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(grab(&app), CursorGrabMode::None);
    }
}
