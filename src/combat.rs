//! Shooting, damage, and the on-hit and on-kill effects that items add.

use std::collections::VecDeque;

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    GameState, Step,
    enemy::{self, Enemy, Run},
    flow::part_of_run,
    ground::Ground,
    items::Inventory,
    player::{Intent, Look, Player},
    rng::Rng,
    toon::{ToonMaterial, glowing},
};

const SHOT_SPEED: f32 = 48.0;
const SHOT_DAMAGE: f32 = 12.0;
const SHOT_RADIUS: f32 = 0.16;
const SPARK_CHANCE: f32 = 0.25;
const SPARK_RANGE: f32 = 9.0;
const SPARK_DAMAGE: f32 = 0.6;
const PLAYER_REGEN: f32 = 1.5;
/// Brief safety after being hit, so a crowd can't kill you in one frame.
const PLAYER_SAFE_TIME: f32 = 0.25;

#[derive(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn full(max: f32) -> Self {
        Self { current: max, max }
    }
}

#[derive(Component, Default)]
pub struct FireCooldown(f32);

#[derive(Component)]
pub struct Shot {
    velocity: Vec3,
    life: f32,
}

/// Seconds left of the white flash shown when an enemy is hurt.
#[derive(Component)]
pub struct Flash(pub f32);

#[derive(Message)]
pub struct Hit {
    pub enemy: Entity,
    damage: f32,
    /// Only direct hits can set off sparks, so sparks can't loop forever.
    pub direct: bool,
}

#[derive(Message)]
pub struct PlayerHit(pub f32);

#[derive(Message)]
pub struct EnemyKilled {
    /// Where on the floor the enemy died.
    pub floor: Vec3,
}

#[derive(Component)]
pub struct Arc {
    from: Vec3,
    pub to: Vec3,
    life: f32,
    points: Vec<Vec3>,
}

#[derive(Component)]
pub struct Blast {
    radius: f32,
    age: f32,
}
const BLAST_TIME: f32 = 0.22;

#[derive(Resource)]
struct Effects {
    ball: Handle<Mesh>,
    shot: Handle<ToonMaterial>,
    blast: Handle<ToonMaterial>,
    flash: Handle<ToonMaterial>,
}

impl FromWorld for Effects {
    fn from_world(world: &mut World) -> Self {
        let ball = world
            .resource_mut::<Assets<Mesh>>()
            .add(Sphere::new(1.0).mesh().ico(12).unwrap());
        let mut materials = world.resource_mut::<Assets<ToonMaterial>>();
        Self {
            ball,
            shot: materials.add(glowing(Color::srgb(1.0, 0.85, 0.35), 0.8)),
            blast: materials.add(glowing(Color::srgb(1.0, 0.50, 0.30), 0.7)),
            flash: materials.add(glowing(Color::WHITE, 1.0)),
        }
    }
}

/// Distance along a ray to a sphere, if it hits.
fn ray_sphere(origin: Vec3, direction: Vec3, centre: Vec3, radius: f32) -> Option<f32> {
    let to_centre = centre - origin;
    let along = to_centre.dot(direction);
    let miss_squared = to_centre.length_squared() - along * along;
    let half_chord = (radius * radius - miss_squared).max(0.0).sqrt();
    let hit = miss_squared <= radius * radius && along + half_chord >= 0.0;
    hit.then_some((along - half_chord).max(0.0))
}

fn enemy_centre(transform: &Transform) -> Vec3 {
    transform.translation + Vec3::Y * enemy::RADIUS
}

fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    intent: Res<Intent>,
    look: Res<Look>,
    ground: Ground,
    effects: Res<Effects>,
    camera: Single<&Transform, With<Camera3d>>,
    player: Single<(&Transform, &Inventory, &mut FireCooldown), With<Player>>,
    enemies: Query<&Transform, With<Enemy>>,
) {
    let (player, inventory, mut cooldown) = player.into_inner();
    cooldown.0 = (cooldown.0 - time.delta_secs()).max(0.0);
    if !intent.fire || cooldown.0 > 0.0 {
        return;
    }
    cooldown.0 = 1.0 / inventory.shots_per_second();

    // Shots leave the gun but must land under the crosshair, so find what the camera sees.
    let forward = look.rotation() * Vec3::NEG_Z;
    let past_player = (player.translation - camera.translation)
        .dot(forward)
        .max(0.0);
    let start = camera.translation + forward * past_player;
    let distance = enemies
        .iter()
        .filter_map(|enemy| ray_sphere(start, forward, enemy_centre(enemy), enemy::RADIUS))
        .fold(ground.ray(start, forward, 120.0), f32::min);
    let target = start + forward * distance.max(1.5);

    let muzzle = player.transform_point(Vec3::new(0.55, 1.0, -0.8));
    commands.spawn((
        Shot {
            velocity: (target - muzzle).normalize_or(forward) * SHOT_SPEED,
            life: 2.0,
        },
        part_of_run(),
        NotShadowCaster,
        Mesh3d(effects.ball.clone()),
        MeshMaterial3d(effects.shot.clone()),
        Transform::from_translation(muzzle).with_scale(Vec3::splat(SHOT_RADIUS)),
    ));
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    ground: Ground,
    mut hits: MessageWriter<Hit>,
    mut shots: Query<(Entity, &mut Transform, &mut Shot)>,
    enemies: Query<(Entity, &Transform), (With<Enemy>, Without<Shot>)>,
) {
    let dt = time.delta_secs();
    for (entity, mut transform, mut shot) in &mut shots {
        // Test the whole path covered this frame, so fast shots can't skip past anything.
        let origin = transform.translation;
        let travel = shot.velocity.length() * dt;
        let direction = shot.velocity.normalize_or_zero();
        let wall = ground.ray(origin, direction, travel);
        let struck = enemies
            .iter()
            .filter_map(|(enemy, at)| {
                let reach = enemy::RADIUS + SHOT_RADIUS;
                ray_sphere(origin, direction, enemy_centre(at), reach).map(|t| (enemy, t))
            })
            .filter(|(_, distance)| *distance <= wall)
            .min_by(|a, b| a.1.total_cmp(&b.1));

        shot.life -= dt;
        if let Some((enemy, _)) = struck {
            hits.write(Hit {
                enemy,
                damage: SHOT_DAMAGE,
                direct: true,
            });
        }
        if struck.is_some() || wall < travel || shot.life <= 0.0 {
            commands.entity(entity).despawn();
        } else {
            transform.translation += direction * travel;
        }
    }
}

fn damage_enemies(
    mut commands: Commands,
    mut hits: MessageReader<Hit>,
    mut killed: MessageWriter<EnemyKilled>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    effects: Res<Effects>,
    ground: Ground,
    inventory: Single<&Inventory, With<Player>>,
    mut enemies: Query<(Entity, &Transform, &mut Health, &Enemy)>,
) {
    // Effects add more hits to the queue, so a whole chain reaction resolves in one frame.
    // It always ends: sparks don't spark, and each enemy can only die once.
    let mut queue: VecDeque<Hit> = hits.read().map(|hit| Hit { ..*hit }).collect();

    while let Some(hit) = queue.pop_front() {
        let Ok((_, transform, mut health, enemy)) = enemies.get_mut(hit.enemy) else {
            continue;
        };
        if health.current <= 0.0 {
            continue;
        }
        health.current -= hit.damage;
        let died = health.current <= 0.0;
        let floor = transform.translation;
        let centre = enemy_centre(transform);
        if !died {
            commands
                .entity(enemy.body)
                .insert((Flash(0.07), MeshMaterial3d(effects.flash.clone())));
        }

        let nearby = |range: f32| {
            let mut found: Vec<_> = enemies
                .iter()
                .filter(|(other, _, health, _)| *other != hit.enemy && health.current > 0.0)
                .map(|(other, at, ..)| (other, enemy_centre(at)))
                .filter(|(_, at)| at.distance(centre) <= range)
                .collect();
            found.sort_by(|a, b| a.1.distance(centre).total_cmp(&b.1.distance(centre)));
            found
        };

        let sparks = inventory.spark_targets();
        if hit.direct && sparks > 0 && rng.chance(SPARK_CHANCE) {
            for (other, at) in nearby(SPARK_RANGE).into_iter().take(sparks) {
                commands.spawn((
                    part_of_run(),
                    Arc {
                        from: centre,
                        to: at,
                        life: 0.14,
                        points: Vec::new(),
                    },
                ));
                queue.push_back(Hit {
                    enemy: other,
                    damage: hit.damage * SPARK_DAMAGE,
                    direct: false,
                });
            }
        }

        if died {
            if let Some(explosion) = inventory.explosion() {
                for (other, _) in nearby(explosion.radius) {
                    queue.push_back(Hit {
                        enemy: other,
                        damage: explosion.damage,
                        direct: false,
                    });
                }
                commands.spawn((
                    Blast {
                        radius: explosion.radius,
                        age: 0.0,
                    },
                    part_of_run(),
                    NotShadowCaster,
                    Mesh3d(effects.ball.clone()),
                    MeshMaterial3d(effects.blast.clone()),
                    Transform::from_translation(centre).with_scale(Vec3::splat(0.3)),
                ));
            }
            run.kills += 1;
            killed.write(EnemyKilled {
                floor: Vec3::new(floor.x, ground.floor_below(floor), floor.z),
            });
            commands.entity(hit.enemy).despawn();
        }
    }
}

fn damage_player(
    time: Res<Time>,
    mut hits: MessageReader<PlayerHit>,
    mut safe_for: Local<f32>,
    mut next: ResMut<NextState<GameState>>,
    player: Single<(&mut Health, &mut Transform), With<Player>>,
) {
    let (mut health, mut transform) = player.into_inner();
    *safe_for -= time.delta_secs();
    for hit in hits.read() {
        if *safe_for <= 0.0 {
            health.current -= hit.0;
            *safe_for = PLAYER_SAFE_TIME;
        }
    }
    if health.current <= 0.0 {
        health.current = 0.0;
        transform.rotate_local_z(1.45);
        transform.translation.y += crate::skate::RADIUS;
        next.set(GameState::Dead);
    } else {
        health.current = (health.current + PLAYER_REGEN * time.delta_secs()).min(health.max);
    }
}

fn show_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut gizmos: Gizmos,
    mut rng: ResMut<Rng>,
    mut arcs: Query<(Entity, &mut Arc)>,
    mut blasts: Query<(Entity, &mut Blast, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut arc) in &mut arcs {
        // Fresh jitter every frame makes it crackle, except while the time stands still.
        if dt > 0.0 || arc.points.is_empty() {
            arc.points = (0..=8)
                .map(|index| {
                    let along = index as f32 / 8.0;
                    let wobble = 0.45 * (along * std::f32::consts::PI).sin();
                    let mut jitter = || rng.range(-wobble, wobble);
                    arc.from.lerp(arc.to, along) + Vec3::new(jitter(), jitter(), jitter())
                })
                .collect();
        }
        gizmos.linestrip(arc.points.iter().copied(), Color::srgb(0.75, 0.93, 1.0));
        arc.life -= dt;
        if arc.life <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    for (entity, mut blast, mut transform) in &mut blasts {
        blast.age += dt;
        let progress = blast.age / BLAST_TIME;
        if progress >= 1.0 {
            commands.entity(entity).despawn();
        } else {
            // Burst out quickly, then snap shut.
            let size = (progress * std::f32::consts::PI).sin().sqrt();
            transform.scale = Vec3::splat((blast.radius * 0.6 * size).max(0.05));
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Effects>()
        .add_message::<Hit>()
        .add_message::<PlayerHit>()
        .add_message::<EnemyKilled>()
        .add_systems(Startup, |mut store: ResMut<GizmoConfigStore>| {
            store.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 5.0;
        })
        .add_systems(
            Update,
            (
                (fly, shoot).chain().in_set(Step::Attack),
                (damage_enemies, damage_player).in_set(Step::Damage),
                show_effects.in_set(Step::Present),
            ),
        );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{ground::testing, player::follow_player};

    /// Fire once at an enemy placed under the crosshair, and report whether it was hit.
    fn hits_what_the_crosshair_covers(look: Look, distance: f32) -> bool {
        let forward = look.rotation() * Vec3::NEG_Z;
        let facing = Quat::from_rotation_y(look.yaw);
        let mut app = testing::app(60.0, []);
        let world = app.world_mut();
        world.init_resource::<Messages<Hit>>();
        world.insert_resource(look);
        world.insert_resource(Intent {
            fire: true,
            ..default()
        });
        world.insert_resource(Effects {
            ball: default(),
            shot: default(),
            blast: default(),
            flash: default(),
        });
        world.spawn((
            Player,
            Inventory::default(),
            FireCooldown::default(),
            Transform::from_rotation(facing),
        ));
        let camera = world
            .spawn((Camera3d::default(), Transform::default()))
            .id();
        world.run_system_once(follow_player).unwrap();

        let eye = world.get::<Transform>(camera).unwrap().translation;
        let centre = eye + forward * (5.5 + distance);
        world.spawn((
            Enemy::dummy(),
            Transform::from_translation(centre - Vec3::Y * enemy::RADIUS),
        ));

        world.run_system_once(shoot).unwrap();
        for _ in 0..120 {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(16));
            world.run_system_once(fly).unwrap();
        }
        !world.resource::<Messages<Hit>>().is_empty()
    }

    #[test]
    fn shots_land_under_the_crosshair() {
        for distance in [2.0, 5.0, 12.0, 30.0] {
            for yaw in [0.0, 1.0, 2.5, -2.0] {
                for pitch in [-0.05, 0.1, 0.4] {
                    assert!(
                        hits_what_the_crosshair_covers(Look { yaw, pitch }, distance),
                        "missed at distance {distance}, yaw {yaw}, pitch {pitch}"
                    );
                }
            }
        }
    }

    #[test]
    fn rays_hit_spheres_ahead_but_not_behind() {
        let hit = ray_sphere(Vec3::ZERO, Vec3::X, Vec3::X * 5.0, 1.0);
        assert!((hit.unwrap() - 4.0).abs() < 1e-4);
        assert_eq!(ray_sphere(Vec3::ZERO, Vec3::X, Vec3::X * -5.0, 1.0), None);
        assert_eq!(
            ray_sphere(Vec3::ZERO, Vec3::X, Vec3::new(5.0, 2.0, 0.0), 1.0),
            None
        );
        assert_eq!(
            ray_sphere(Vec3::ZERO, Vec3::X, Vec3::X * 0.5, 1.0),
            Some(0.0)
        );
    }
}
