//! Slimes: they hop towards the nearest player, wind up, and lunge. Spawns and health ramp with
//! time.

use avian3d::prelude::Collider;
use bevy::prelude::*;

use crate::{
    GameState, Step,
    combat::{Downed, Flash, Health, PlayerHit},
    demo::Options,
    flow::part_of_run,
    ground::Ground,
    player::{Player, Velocity},
    playground::HALF_SIZE,
    rng::Rng,
    teleporter::may_enemies_appear,
    theme::{GREEN, HOT, ORANGE, YELLOW},
    toon::{ToonMaterial, toon},
};

pub const RADIUS: f32 = 0.7;
const SPEED: f32 = 5.2;
const GRAVITY: f32 = 26.0;
const HOP_SPEED: f32 = 8.4;
const WIND_UP: f32 = 0.45;
const ATTACK_RANGE: f32 = 1.9;
const ATTACK_DAMAGE: f32 = 9.0;
const MAX_ALIVE: usize = 250;
/// Seconds of Run time before the first wave of a Stage.
const FIRST_WAVE: f32 = 3.0;

#[derive(Component)]
pub struct Enemy {
    /// The child that squashes, stretches and flashes.
    pub body: Entity,
    hop_in: f32,
    state: Attack,
    /// The player it is after.
    target: Option<Entity>,
}

impl Enemy {
    /// Seconds until it strikes at this player, if it is winding up for them.
    pub fn strikes_in(&self, player: Entity) -> Option<f32> {
        match self.state {
            Attack::WindingUp(left) if self.target == Some(player) => Some(left),
            _ => None,
        }
    }

    /// Whether it is about to strike, at anyone. Everyone near can hear that.
    pub fn is_winding_up(&self) -> bool {
        matches!(self.state, Attack::WindingUp(_))
    }
}

#[cfg(test)]
impl Enemy {
    /// Something to shoot at in tests, with no body to draw.
    pub fn dummy() -> Self {
        Self {
            body: Entity::PLACEHOLDER,
            hop_in: 0.0,
            state: Attack::Ready,
            target: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Attack {
    Ready,
    WindingUp(f32),
    Recovering(f32),
}

#[derive(Resource)]
pub struct EnemyLooks {
    body: Handle<Mesh>,
    eye: Handle<Mesh>,
    pub skin: Handle<ToonMaterial>,
    ink: Handle<ToonMaterial>,
}

impl FromWorld for EnemyLooks {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let body = meshes.add(Sphere::new(RADIUS).mesh().ico(10).unwrap());
        let eye = meshes.add(Sphere::new(0.11).mesh().ico(2).unwrap());
        let mut materials = world.resource_mut::<Assets<ToonMaterial>>();
        Self {
            body,
            eye,
            skin: materials.add(toon(Color::srgb(0.62, 0.42, 0.88))),
            ink: materials.add(toon(Color::srgb(0.08, 0.05, 0.14))),
        }
    }
}

/// How far into the run we are, which decides how hard it is.
#[derive(Resource, Default)]
pub struct Run {
    pub seconds: f32,
    /// The number of the current Stage, from 1. Only `stage.rs` moves it on.
    pub stage: u32,
    next_wave: f32,
}

impl Run {
    /// On to the next Stage, with a moment before the first wave there.
    pub fn next_stage(&mut self) {
        self.stage += 1;
        self.next_wave = self.seconds + FIRST_WAVE;
    }

    pub fn difficulty(&self) -> Difficulty {
        let reached = |difficulty: &Difficulty| self.seconds >= 60.0 * difficulty.starts_at();
        let hardest = Difficulty::ALL.into_iter().rfind(reached);
        hardest.unwrap_or(Difficulty::EasySkate)
    }
}

/// What to call a stretch of a Run. Slimes get tougher and more numerous all the time, see
/// [`spawn_waves`]. These only put a name to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Difficulty {
    EasySkate,
    RoughSkate,
    DerbyRules,
    Wipeout,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::EasySkate,
        Difficulty::RoughSkate,
        Difficulty::DerbyRules,
        Difficulty::Wipeout,
    ];

    /// In minutes.
    fn starts_at(self) -> f32 {
        match self {
            Difficulty::EasySkate => 0.0,
            Difficulty::RoughSkate => 3.0,
            Difficulty::DerbyRules => 8.0,
            Difficulty::Wipeout => 15.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::EasySkate => "Easy Skate",
            Difficulty::RoughSkate => "Rough Skate",
            Difficulty::DerbyRules => "Derby Rules",
            Difficulty::Wipeout => "Wipeout",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Difficulty::EasySkate => GREEN,
            Difficulty::RoughSkate => YELLOW,
            Difficulty::DerbyRules => ORANGE,
            Difficulty::Wipeout => HOT,
        }
    }
}

fn start_run(mut run: ResMut<Run>) {
    *run = Run {
        stage: 1,
        next_wave: FIRST_WAVE,
        ..default()
    };
}

/// Whether slimes keep coming. Off at first, so there's room to practise skating.
#[derive(Resource, Default)]
pub struct Waves(pub bool);

fn toggle_waves(keys: Res<ButtonInput<KeyCode>>, mut waves: ResMut<Waves>) {
    if keys.just_pressed(KeyCode::KeyT) {
        waves.0 = !waves.0;
    }
}

fn slimes_are_on(waves: Res<Waves>) -> bool {
    waves.0
}

/// The clock behind the difficulty. It runs on across Stages, also once enemies stop appearing.
pub fn keep_time(time: Res<Time>, mut run: ResMut<Run>) {
    run.seconds += time.delta_secs();
}

fn spawn_waves(
    options: Res<Options>,
    looks: Res<EnemyLooks>,
    ground: Ground,
    alive: Query<(), With<Enemy>>,
    players: Query<&Transform, With<Player>>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut commands: Commands,
) {
    if run.seconds < run.next_wave {
        return;
    }
    let minutes = run.seconds / 60.0;
    run.next_wave = run.seconds + (4.0 - minutes * 0.5).max(1.5);

    let room = MAX_ALIVE
        .max(options.swarm)
        .saturating_sub(alive.iter().len());
    let wave = (3.0 + minutes * 3.0) as usize;
    for _ in 0..wave.max(options.swarm).min(room) {
        let limit = HALF_SIZE - 2.0;
        // Try a few spots, and take the first that isn't on top of a player.
        let spot = (0..8)
            .map(|_| Vec3::new(rng.range(-limit, limit), 0.0, rng.range(-limit, limit)))
            .find(|spot| {
                let clear = |player: &Transform| spot.distance(player.translation) > 12.0;
                players.iter().all(clear)
            });
        let Some(spot) = spot else { continue };
        // Land on top of whatever is there.
        let spot = spot.with_y(ground.floor_below(spot.with_y(30.0)));
        spawn(
            &mut commands,
            &looks,
            spot,
            24.0 * (1.0 + minutes * 0.6),
            &mut rng,
        );
    }
}

pub fn spawn(commands: &mut Commands, looks: &EnemyLooks, spot: Vec3, health: f32, rng: &mut Rng) {
    let eye = |x: f32| {
        (
            Mesh3d(looks.eye.clone()),
            MeshMaterial3d(looks.ink.clone()),
            Transform::from_xyz(x, 0.2, -0.62).with_scale(Vec3::new(1.0, 1.6, 0.6)),
        )
    };
    let body = commands
        .spawn((
            Mesh3d(looks.body.clone()),
            MeshMaterial3d(looks.skin.clone()),
            Transform::from_xyz(0.0, RADIUS, 0.0),
            children![eye(-0.24), eye(0.24)],
        ))
        .id();
    commands
        .spawn((
            Enemy {
                body,
                hop_in: rng.range(0.0, 0.5),
                state: Attack::Ready,
                target: None,
            },
            part_of_run(),
            Velocity::default(),
            Health::full(health),
            Transform::from_translation(spot + Vec3::Y * 5.0),
            Visibility::default(),
        ))
        .add_child(body);
}

/// Checks every pair. That is fine for a few hundred slimes; use a grid beyond that.
fn spread_out(time: Res<Time>, mut enemies: Query<&mut Transform, With<Enemy>>) {
    let push = 1.0 - (-12.0 * time.delta_secs()).exp();
    let mut pairs = enemies.iter_combinations_mut();
    while let Some([mut a, mut b]) = pairs.fetch_next() {
        let offset = a.translation - b.translation;
        let distance = offset.length();
        let overlap = RADIUS * 2.0 - distance;
        if overlap > 0.0 {
            let flat = Vec3::new(offset.x, 0.0, offset.z);
            let nudge = flat.try_normalize().unwrap_or(Vec3::X) * overlap * 0.5 * push;
            a.translation += nudge;
            b.translation -= nudge;
        }
    }
}

fn hop_and_attack(
    time: Res<Time>,
    ground: Ground,
    mut rng: ResMut<Rng>,
    mut hits: MessageWriter<PlayerHit>,
    players: Query<(Entity, &Transform), (With<Player>, Without<Downed>, Without<Enemy>)>,
    mut enemies: Query<(&mut Transform, &mut Velocity, &mut Enemy)>,
) {
    let dt = time.delta_secs();
    let shape = Collider::sphere(RADIUS);
    for (mut transform, mut velocity, mut enemy) in &mut enemies {
        let here = transform.translation;
        // Once it winds up it sticks to its target, who may have been warned about it.
        let committed = match enemy.state {
            Attack::WindingUp(_) => enemy.target.and_then(|target| players.get(target).ok()),
            _ => None,
        };
        let target = committed.or_else(|| {
            players.iter().min_by(|(_, a), (_, b)| {
                let distance = |player: &Transform| player.translation.distance(here);
                distance(a).total_cmp(&distance(b))
            })
        });
        enemy.target = target.map(|(player, _)| player);
        let to_player = target.map_or(Vec3::ZERO, |(_, player)| player.translation - here);
        let flat = Vec3::new(to_player.x, 0.0, to_player.z);
        let direction = flat.normalize_or_zero();
        // Nobody to hit counts as out of range.
        let in_range = target
            .filter(|_| flat.length() < ATTACK_RANGE && to_player.y.abs() < 1.5)
            .map(|(player, _)| player);
        let centre = transform.translation + Vec3::Y * RADIUS;
        let on_floor = velocity.0.y <= 0.0
            && ground
                .touch(&shape, centre, Vec3::NEG_Y, 0.06)
                .is_some_and(|floor| floor.normal.y > 0.4);

        enemy.state = match enemy.state {
            Attack::Ready if in_range.is_some() && on_floor => Attack::WindingUp(WIND_UP),
            Attack::Ready => Attack::Ready,
            Attack::WindingUp(left) if left > dt => Attack::WindingUp(left - dt),
            Attack::WindingUp(_) => {
                // Stepping away during the wind-up avoids the hit.
                if let Some(player) = in_range {
                    hits.write(PlayerHit {
                        player,
                        damage: ATTACK_DAMAGE,
                    });
                }
                Attack::Recovering(0.7)
            }
            Attack::Recovering(left) if left > dt => Attack::Recovering(left - dt),
            Attack::Recovering(_) => Attack::Ready,
        };

        if on_floor {
            velocity.0 = Vec3::ZERO;
            enemy.hop_in -= dt;
            if enemy.hop_in <= 0.0 && matches!(enemy.state, Attack::Ready) {
                velocity.0 = direction * SPEED * 1.25 + Vec3::Y * HOP_SPEED * rng.range(0.7, 1.0);
                enemy.hop_in = rng.range(0.08, 0.3);
            }
        }
        velocity.0.y -= GRAVITY * dt;

        let (centre, left) = ground.slide(&shape, centre, velocity.0, dt);
        transform.translation = centre - Vec3::Y * RADIUS;
        velocity.0 = left;
        if direction != Vec3::ZERO {
            transform.look_to(direction, Vec3::Y);
        }
    }
}

/// Squash and stretch, plus a swell that warns of an attack.
fn animate(
    enemies: Query<(&Enemy, &Velocity)>,
    mut bodies: Query<&mut Transform, Without<Enemy>>,
    time: Res<Time>,
) {
    let blend = 1.0 - (-18.0 * time.delta_secs()).exp();
    for (enemy, velocity) in &enemies {
        let Ok(mut body) = bodies.get_mut(enemy.body) else {
            continue;
        };
        let target = match enemy.state {
            Attack::WindingUp(left) => Vec3::splat(1.0 + 0.4 * (1.0 - left / WIND_UP)),
            _ if velocity.0.y.abs() > 1.0 => Vec3::new(0.88, 1.18, 0.88),
            _ => Vec3::new(1.15, 0.78, 1.15),
        };
        body.scale = body.scale.lerp(target, blend);
        body.translation.y = RADIUS * body.scale.y;
    }
}

fn flash(
    mut commands: Commands,
    time: Res<Time>,
    looks: Res<EnemyLooks>,
    mut flashing: Query<(Entity, &mut Flash, &mut MeshMaterial3d<ToonMaterial>)>,
) {
    for (entity, mut flash, mut material) in &mut flashing {
        flash.0 -= time.delta_secs();
        if flash.0 <= 0.0 {
            material.0 = looks.skin.clone();
            commands.entity(entity).remove::<Flash>();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<EnemyLooks>()
        .init_resource::<Run>()
        .init_resource::<Waves>()
        .add_systems(OnEnter(GameState::Playing), start_run)
        .add_systems(
            Update,
            (
                (
                    toggle_waves,
                    keep_time.run_if(slimes_are_on),
                    spawn_waves.run_if(slimes_are_on).run_if(may_enemies_appear),
                    spread_out,
                    hop_and_attack,
                )
                    .chain()
                    .in_set(Step::Move),
                (animate, flash)
                    .in_set(Step::Present)
                    .run_if(in_state(GameState::Playing)),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::testing;

    #[test]
    fn the_difficulty_gets_its_name_from_the_run_time() {
        let at = |seconds: f32| {
            let run = Run {
                seconds,
                ..default()
            };
            run.difficulty().name()
        };
        assert_eq!(at(0.0), "Easy Skate");
        assert_eq!(at(179.9), "Easy Skate");
        assert_eq!(at(180.0), "Rough Skate");
        assert_eq!(at(480.0), "Derby Rules");
        assert_eq!(at(900.0), "Wipeout");
        assert_eq!(at(9000.0), "Wipeout");
    }

    #[test]
    fn a_new_run_starts_at_the_first_stage() {
        let mut app = App::new();
        app.insert_resource(Run {
            seconds: 500.0,
            stage: 4,
            ..default()
        })
        .add_systems(Update, start_run);
        app.update();
        let run = app.world().resource::<Run>();
        assert_eq!((run.seconds, run.stage), (0.0, 1));
    }

    #[test]
    fn a_stage_starts_with_a_moment_before_the_first_wave() {
        // They waited long at the charged Teleporter, so a wave is overdue.
        let mut run = Run {
            seconds: 500.0,
            stage: 2,
            next_wave: 410.0,
        };
        run.next_stage();
        assert_eq!((run.seconds, run.stage), (500.0, 3));
        assert_eq!(run.next_wave, 500.0 + FIRST_WAVE);
    }

    /// A Slime at the origin on a floor, with a player at each of these places.
    fn slime_among<const N: usize>(places: [Vec3; N]) -> (App, Entity, [Entity; N]) {
        let floor = (
            Collider::cuboid(100.0, 2.0, 100.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
        );
        let mut app = testing::app(60.0, [floor]);
        app.add_message::<PlayerHit>()
            .insert_resource(Rng::new(1))
            .init_resource::<Struck>()
            .add_systems(
                Update,
                (
                    hop_and_attack,
                    |mut hits: MessageReader<PlayerHit>, mut struck: ResMut<Struck>| {
                        struck.0.extend(hits.read().map(|hit| hit.player));
                    },
                )
                    .chain(),
            );
        let world = app.world_mut();
        let slime = (Enemy::dummy(), Velocity::default(), Transform::default());
        let slime = world.spawn(slime).id();
        let players = places.map(|at| {
            let place = Transform::from_translation(at);
            world.spawn((Player, place)).id()
        });
        (app, slime, players)
    }

    /// Everyone who was hit, in order.
    #[derive(Resource, Default)]
    struct Struck(Vec<Entity>);

    fn play(app: &mut App, seconds: f32) -> Vec<Entity> {
        (0..(seconds * 60.0) as usize).for_each(|_| app.update());
        std::mem::take(&mut app.world_mut().resource_mut::<Struck>().0)
    }

    #[test]
    fn slimes_go_for_the_nearest_living_player() {
        let (mut app, slime, [far, near]) = slime_among([Vec3::X * -9.0, Vec3::X * 6.0]);
        let struck = play(&mut app, 4.0);
        assert!(!struck.is_empty() && struck.iter().all(|&player| player == near));

        app.world_mut().entity_mut(near).insert(Downed);
        play(&mut app, 0.5);
        let struck = play(&mut app, 6.0);
        assert!(!struck.is_empty() && struck.iter().all(|&player| player == far));

        // With nobody left, it stays where it is.
        app.world_mut().entity_mut(far).insert(Downed);
        play(&mut app, 1.0);
        let at = |app: &App| app.world().get::<Transform>(slime).unwrap().translation;
        let before = at(&app).with_y(0.0);
        assert_eq!(play(&mut app, 2.0), []);
        assert!(at(&app).with_y(0.0).distance(before) < 0.1);
    }

    #[test]
    fn a_slime_strikes_only_the_player_it_wound_up_for() {
        let (mut app, slime, [first, other]) = slime_among([Vec3::X * 1.5, Vec3::X * -1.8]);
        play(&mut app, 0.2);
        let strikes_in = |app: &App, player| {
            let slime = app.world().get::<Enemy>(slime).unwrap();
            slime.strikes_in(player)
        };
        assert!(strikes_in(&app, first).is_some());
        assert!(strikes_in(&app, other).is_none(), "no warning for them");

        // Stepping away works, even with someone else closer by.
        let mut place = app.world_mut().get_mut::<Transform>(first).unwrap();
        place.translation = Vec3::X * 5.0;
        assert_eq!(play(&mut app, 0.6), []);
    }
}
