//! Enemies, and the first kind of them. Slimes hop towards the nearest player, wind up, and
//! lunge. Spawns and health ramp with time.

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

/// A Slime's size.
pub const RADIUS: f32 = 0.7;
const SPEED: f32 = 5.2;
const GRAVITY: f32 = 26.0;
const HOP_SPEED: f32 = 8.4;
const WIND_UP: f32 = 0.45;
/// How long a Slime needs after a strike before it does anything else.
const RECOVERY: f32 = 0.7;
const ATTACK_RANGE: f32 = 1.9;
const ATTACK_DAMAGE: f32 = 9.0;
const MAX_ALIVE: usize = 250;
/// Seconds of Run time before the first wave of a Stage.
const FIRST_WAVE: f32 = 3.0;

/// The kinds of enemy there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Slime,
    /// Stands in for the kinds to come.
    #[cfg(test)]
    Other,
}

/// How many of a kind there are among what a wave spawns, compared to the other kinds, after
/// this many seconds of a Run. Zero is none.
type Share = fn(seconds: f32) -> f32;

/// What waves are made of. A new kind also needs a line in [`spawn_waves`].
const WAVE: [(Kind, Share); 1] = [(Kind::Slime, |_| 1.0)];

/// Which kind to spawn next, for a random `roll` from 0 to 1.
fn pick(wave: &[(Kind, Share)], seconds: f32, roll: f32) -> Kind {
    let total: f32 = wave.iter().map(|(_, share)| share(seconds)).sum();
    let mut left = roll * total;
    for &(kind, share) in wave {
        left -= share(seconds);
        if left < 0.0 {
            return kind;
        }
    }
    // Only rounding gets here.
    Kind::Slime
}

/// The health of a Slime that appears after this many seconds of a Run. Other kinds can be a
/// number of times as tough.
pub fn slime_health(seconds: f32) -> f32 {
    24.0 * (1.0 + seconds / 60.0 * 0.6)
}

/// What every enemy has, whatever kind it is. What it does comes from a component of its
/// own kind next to this one, such as [`Slime`], which also keeps `target` and `winding_up`
/// up to date.
#[derive(Component)]
pub struct Enemy {
    pub kind: Kind,
    /// The child that flashes when it is hurt.
    pub body: Entity,
    /// Its size. Its middle is this high above its feet, and shots hit a ball this far around
    /// it.
    pub radius: f32,
    /// The player it is after.
    target: Option<Entity>,
    /// Seconds until it strikes, while it is winding up.
    winding_up: Option<f32>,
}

impl Enemy {
    /// One that isn't after anyone yet.
    pub fn new(kind: Kind, body: Entity, radius: f32) -> Self {
        Self {
            kind,
            body,
            radius,
            target: None,
            winding_up: None,
        }
    }

    /// Its middle, for one standing here.
    pub fn centre(&self, feet: &Transform) -> Vec3 {
        feet.translation + Vec3::Y * self.radius
    }

    /// Seconds until it strikes at this player, if it is winding up for them.
    pub fn strikes_in(&self, player: Entity) -> Option<f32> {
        self.winding_up.filter(|_| self.target == Some(player))
    }

    /// Whether it is about to strike, at anyone. Everyone near can hear that.
    pub fn is_winding_up(&self) -> bool {
        self.winding_up.is_some()
    }
}

#[cfg(test)]
impl Enemy {
    /// Something to shoot at in tests, the size of a Slime, with no body to draw. Add a
    /// [`Slime`] for it to act like one.
    pub fn dummy() -> Self {
        Self::new(Kind::Slime, Entity::PLACEHOLDER, RADIUS)
    }

    /// Something else to shoot at, of its own size.
    pub fn other(radius: f32) -> Self {
        Self::new(Kind::Other, Entity::PLACEHOLDER, radius)
    }

    /// The same, about to strike.
    pub fn winding_up(mut self, seconds: f32) -> Self {
        self.winding_up = Some(seconds);
        self
    }
}

/// The colour an enemy's body goes back to after the flash of being hurt. Whoever spawns
/// an enemy puts this on its body.
#[derive(Component)]
struct Skin(Handle<ToonMaterial>);

/// What only a Slime does: hopping, and swelling up before it strikes.
#[derive(Component, Default)]
pub struct Slime {
    hop_in: f32,
    /// Seconds until it is over its last strike.
    recovering: f32,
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
        match pick(&WAVE, run.seconds, rng.unit()) {
            Kind::Slime => {
                let health = slime_health(run.seconds);
                spawn(&mut commands, &looks, spot, health, &mut rng);
            }
            #[cfg(test)]
            Kind::Other => {}
        }
    }
}

/// Spawns a Slime.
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
            Skin(looks.skin.clone()),
            Transform::from_xyz(0.0, RADIUS, 0.0),
            children![eye(-0.24), eye(0.24)],
        ))
        .id();
    commands
        .spawn((
            Enemy::new(Kind::Slime, body, RADIUS),
            Slime {
                hop_in: rng.range(0.0, 0.5),
                recovering: 0.0,
            },
            part_of_run(),
            Velocity::default(),
            Health::full(health),
            Transform::from_translation(spot + Vec3::Y * 5.0),
            Visibility::default(),
        ))
        .add_child(body);
}

/// Checks every pair. That is fine for a few hundred enemies; use a grid beyond that.
fn spread_out(time: Res<Time>, mut enemies: Query<(&mut Transform, &Enemy)>) {
    let push = 1.0 - (-12.0 * time.delta_secs()).exp();
    let mut pairs = enemies.iter_combinations_mut();
    while let Some([(mut a, one), (mut b, other)]) = pairs.fetch_next() {
        let offset = one.centre(&a) - other.centre(&b);
        let distance = offset.length();
        let overlap = one.radius + other.radius - distance;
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
    mut slimes: Query<(&mut Transform, &mut Velocity, &mut Enemy, &mut Slime)>,
) {
    let dt = time.delta_secs();
    let shape = Collider::sphere(RADIUS);
    for (mut transform, mut velocity, mut enemy, mut slime) in &mut slimes {
        let here = transform.translation;
        // Once it winds up it sticks to its target, who may have been warned about it.
        let committed = match enemy.winding_up {
            Some(_) => enemy.target.and_then(|target| players.get(target).ok()),
            None => None,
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

        match enemy.winding_up {
            Some(left) if left > dt => enemy.winding_up = Some(left - dt),
            Some(_) => {
                // Stepping away during the wind-up avoids the hit.
                if let Some(player) = in_range {
                    hits.write(PlayerHit {
                        player,
                        damage: ATTACK_DAMAGE,
                    });
                }
                enemy.winding_up = None;
                slime.recovering = RECOVERY;
            }
            None if slime.recovering > 0.0 => slime.recovering -= dt,
            None if in_range.is_some() && on_floor => enemy.winding_up = Some(WIND_UP),
            None => {}
        }
        let ready = enemy.winding_up.is_none() && slime.recovering <= 0.0;

        if on_floor {
            velocity.0 = Vec3::ZERO;
            slime.hop_in -= dt;
            if slime.hop_in <= 0.0 && ready {
                velocity.0 = direction * SPEED * 1.25 + Vec3::Y * HOP_SPEED * rng.range(0.7, 1.0);
                slime.hop_in = rng.range(0.08, 0.3);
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
    slimes: Query<(&Enemy, &Velocity), With<Slime>>,
    mut bodies: Query<&mut Transform, Without<Enemy>>,
    time: Res<Time>,
) {
    let blend = 1.0 - (-18.0 * time.delta_secs()).exp();
    for (enemy, velocity) in &slimes {
        let Ok(mut body) = bodies.get_mut(enemy.body) else {
            continue;
        };
        let target = match enemy.winding_up {
            Some(left) => Vec3::splat(1.0 + 0.4 * (1.0 - left / WIND_UP)),
            None if velocity.0.y.abs() > 1.0 => Vec3::new(0.88, 1.18, 0.88),
            None => Vec3::new(1.15, 0.78, 1.15),
        };
        body.scale = body.scale.lerp(target, blend);
        body.translation.y = RADIUS * body.scale.y;
    }
}

fn flash(
    mut commands: Commands,
    time: Res<Time>,
    mut flashing: Query<(Entity, &mut Flash, &mut MeshMaterial3d<ToonMaterial>, &Skin)>,
) {
    for (entity, mut flash, mut material, skin) in &mut flashing {
        flash.0 -= time.delta_secs();
        if flash.0 <= 0.0 {
            material.0 = skin.0.clone();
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
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{
        ground::testing,
        teleporter::{Charge, Teleporter},
    };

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

    #[test]
    fn a_wave_is_shared_out_by_the_run_time() {
        // Something else joins after a minute, and then makes up a quarter.
        let late = |seconds: f32| if seconds < 60.0 { 0.0 } else { 1.0 };
        let wave: [(Kind, Share); 2] = [(Kind::Other, late), (Kind::Slime, |_| 3.0)];
        let others = |seconds: f32| {
            let rolls = (0..100).map(|roll| roll as f32 / 100.0);
            rolls
                .filter(|&roll| pick(&wave, seconds, roll) == Kind::Other)
                .count()
        };
        assert_eq!(others(0.0), 0);
        assert_eq!(others(59.0), 0);
        assert_eq!(others(60.0), 25);
    }

    #[test]
    fn waves_are_all_slimes_for_now() {
        for seconds in [0.0, 60.0, 2400.0] {
            for roll in [0.0, 0.5, 0.999] {
                assert_eq!(pick(&WAVE, seconds, roll), Kind::Slime);
            }
        }
    }

    #[test]
    fn slimes_get_tougher_during_a_run() {
        assert_eq!(slime_health(0.0), 24.0);
        assert!((slime_health(60.0) - 38.4).abs() < 0.001);
        assert!((slime_health(600.0) - 168.0).abs() < 0.001);
    }

    #[test]
    fn enemies_make_room_by_their_own_size() {
        // Each with its size, and how high its feet are.
        let apart_after_a_second = |[left, right]: [(f32, f32); 2]| {
            let mut app = testing::app(60.0, []);
            app.add_systems(Update, spread_out);
            let [left, right] = [(-1.0, left), (1.0, right)].map(|(x, (radius, feet))| {
                let place = Transform::from_xyz(x, feet, 0.0);
                app.world_mut().spawn((Enemy::other(radius), place)).id()
            });
            (0..60).for_each(|_| app.update());
            let x = |enemy| app.world().get::<Transform>(enemy).unwrap().translation.x;
            x(right) - x(left)
        };
        let slimes = apart_after_a_second([(RADIUS, 0.0); 2]);
        assert_eq!(slimes, 2.0, "room enough for Slimes");
        let larger = apart_after_a_second([(1.5, 0.0); 2]);
        assert!(larger > 2.9, "but not for anything larger");
        // Their middles are level, though their feet are not.
        let unequal = apart_after_a_second([(2.0, 0.0), (0.5, 1.5)]);
        assert!((unequal - 2.5).abs() < 0.01, "{unequal}");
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
        let slime = (Enemy::dummy(), Slime::default(), Velocity::default());
        let slime = world.spawn((slime, Transform::default())).id();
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
    fn only_slimes_hop_swell_and_strike() {
        // The same enemy next to a player, as a Slime and as something else.
        let after_four_seconds = |is_slime: bool| {
            let (mut app, enemy, _) = slime_among([Vec3::X * 1.5]);
            app.add_systems(Update, animate);
            let world = app.world_mut();
            let body = world.spawn(Transform::default()).id();
            world.get_mut::<Enemy>(enemy).unwrap().body = body;
            if !is_slime {
                world.entity_mut(enemy).remove::<Slime>();
            }
            let struck = !play(&mut app, 4.0).is_empty();
            let world = app.world();
            let moved = world.get::<Transform>(enemy).unwrap().translation != Vec3::ZERO;
            let squashed = world.get::<Transform>(body).unwrap().scale != Vec3::ONE;
            (struck, moved, squashed)
        };
        assert_eq!(after_four_seconds(true), (true, true, true));
        assert_eq!(after_four_seconds(false), (false, false, false));
    }

    #[test]
    fn after_a_flash_a_body_gets_its_own_colour_back() {
        let mut app = testing::app(60.0, []);
        app.init_asset::<ToonMaterial>()
            .init_resource::<EnemyLooks>()
            .insert_resource(Rng::new(1))
            .add_systems(Update, flash);
        let world = app.world_mut();
        let mut materials = world.resource_mut::<Assets<ToonMaterial>>();
        let [white, red] = [Color::WHITE, HOT].map(|colour| materials.add(toon(colour)));

        // A Slime as the game makes it, and something else that is large and red.
        let spawn_slime = |mut commands: Commands, looks: Res<EnemyLooks>, mut rng: ResMut<Rng>| {
            spawn(&mut commands, &looks, Vec3::ZERO, 10.0, &mut rng);
            looks.skin.clone()
        };
        let purple = world.run_system_once(spawn_slime).unwrap();
        let slime = world.query::<&Enemy>().single(world).unwrap().body;
        let other = world.spawn((MeshMaterial3d(red.clone()), Skin(red.clone())));
        let other = other.id();
        world.spawn(Enemy::new(Kind::Other, other, 2.0));
        assert!(purple != red && purple != white);

        let colour = |app: &App, body: Entity| {
            let material = app.world().get::<MeshMaterial3d<ToonMaterial>>(body);
            material.unwrap().0.clone()
        };
        for body in [slime, other] {
            let hurt = (Flash(0.07), MeshMaterial3d(white.clone()));
            app.world_mut().entity_mut(body).insert(hurt);
        }
        app.update();
        assert_eq!(
            [colour(&app, slime), colour(&app, other)],
            [white.clone(), white]
        );
        (0..6).for_each(|_| app.update());
        assert_eq!([colour(&app, slime), colour(&app, other)], [purple, red]);
        assert!(app.world().get::<Flash>(other).is_none());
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

    /// Everything enemies do in the game, with Slimes on, from the start of a Run.
    fn whole_run() -> App {
        let mut app = testing::app(60.0, []);
        bevy::state::app::StatesPlugin.build(&mut app);
        app.insert_state(GameState::Playing)
            .init_asset::<ToonMaterial>()
            .init_resource::<Options>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Rng::new(1))
            .add_message::<PlayerHit>();
        plugin(&mut app);
        app.world_mut().resource_mut::<Waves>().0 = true;
        app.update();
        app
    }

    #[test]
    fn the_run_clock_advances_once_per_frame() {
        let mut app = whole_run();
        let before = app.world().resource::<Run>().seconds;
        (0..120).for_each(|_| app.update());
        let passed = app.world().resource::<Run>().seconds - before;
        assert!((passed - 2.0).abs() < 0.01, "{passed}");
    }

    #[test]
    fn no_waves_come_once_the_teleporter_is_charged() {
        for charged in [false, true] {
            let mut app = whole_run();
            let world = app.world_mut();
            world.spawn(Player);
            if charged {
                world.spawn(Teleporter {
                    charge: Charge::Full,
                    ..default()
                });
            }
            (0..300).for_each(|_| app.update());
            let world = app.world_mut();
            assert!(world.resource::<Run>().seconds > FIRST_WAVE);
            let enemies = world.query::<&Enemy>().iter(world).len();
            assert_eq!(enemies == 0, charged, "{enemies} enemies");
        }
    }
}
