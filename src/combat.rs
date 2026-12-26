//! Shooting, damage, and the on-hit and on-kill effects that items add.

use std::collections::{HashSet, VecDeque};

use bevy::{
    ecs::{
        lifecycle::HookContext, schedule::ScheduleConfigs, system::ScheduleSystem,
        world::DeferredWorld,
    },
    light::NotShadowCaster,
    prelude::*,
};

use crate::{
    GameState, Step,
    enemy::{Enemy, Kind},
    flow::part_of_run,
    ground::Ground,
    items::{Explosion, Inventory, Item},
    player::{Intent, Look, Player},
    rng::Rng,
    toon::{ToonMaterial, glowing, toon},
};

const SHOT_SPEED: f32 = 48.0;
const SHOT_DAMAGE: f32 = 12.0;
const SHOT_RADIUS: f32 = 0.16;
const SPARK_RANGE: f32 = 9.0;
const SPARK_DAMAGE: f32 = 0.6;
/// Lightning is only a picture of a spark. In a large crowd some sparks hit without one.
const MOST_ARCS_PER_FRAME: usize = 60;
/// Seconds between a bomb sticking to an enemy and going off.
const BOMB_FUSE: f32 = 1.2;
/// It hurts the enemy it sticks to, and every other enemy within this distance.
const BOMB_RADIUS: f32 = 2.5;
const BOMB_SIZE: f32 = 0.32;
const PLAYER_REGEN: f32 = 1.5;
/// Brief safety after being hit, so a crowd can't kill you in one frame.
const PLAYER_SAFE_TIME: f32 = 0.25;
/// How close a friend has to stay to revive someone.
const REVIVE_RANGE: f32 = 4.0;
/// For how many seconds. More friends don't make it faster.
const REVIVE_TIME: f32 = 3.0;
/// How fast that time runs back while nobody is close, compared to how fast it fills.
const REVIVE_DRAIN: f32 = 1.0;
/// The share of their health a revived player gets up with.
const REVIVE_HEALTH: f32 = 0.4;
/// Safety after getting up, to skate away from whatever got you Downed.
const GET_UP_SAFE_TIME: f32 = 1.5;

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

/// Seconds left of the safety after being hit.
#[derive(Component, Default)]
pub struct SafeTime(f32);

/// The enemies this player killed during the Run, with whatever means.
#[derive(Component, Default)]
pub struct KillCount(pub u32);

/// Out of health: lying down, unable to act, and of no more interest to enemies.
#[derive(Component)]
#[require(Revival)]
#[component(on_remove = Downed::forget_revival)]
pub struct Downed;

impl Downed {
    /// How far they tip over, in radians.
    const TILT: f32 = 1.45;
    /// Lying on their side, players are held up by their width.
    pub const LIFT: Vec3 = Vec3::new(0.0, crate::skate::RADIUS, 0.0);

    /// Nobody can be on the way to getting up without being Downed, however that ended.
    fn forget_revival(mut world: DeferredWorld, context: HookContext) {
        if let Ok(mut player) = world.commands().get_entity(context.entity) {
            player.try_remove::<Revival>();
        }
    }
}

/// How far a Downed player is on the way to getting up again. Comes and goes with [`Downed`].
#[derive(Component, Default)]
pub struct Revival {
    seconds: f32,
    /// Whether a friend is close right now.
    pub helped: bool,
}

impl Revival {
    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.seconds / REVIVE_TIME
    }
}

/// Whether a friend at one place can revive a player at the other.
pub fn in_revive_range(friend: Vec3, downed: Vec3) -> bool {
    friend.distance(downed) <= REVIVE_RANGE
}

#[derive(Component)]
pub struct Shot {
    by: Entity,
    velocity: Vec3,
    life: f32,
}

/// Seconds left of the white flash shown when an enemy is hurt.
#[derive(Component)]
pub struct Flash(pub f32);

/// Everything that follows from one shot, and which Items acted on the way to a hit.
///
/// An Item can set off others, but never itself again. A bomb takes this along until it goes
/// off, so the rule also holds for what happens then.
#[derive(Clone, Copy)]
struct Chain {
    /// The shot that started it. It is gone by now, but no other will ever be equal to it.
    shot: Entity,
    /// One bit for each Item.
    acted: u32,
}

impl Chain {
    fn started_by(shot: Entity) -> Self {
        Self { shot, acted: 0 }
    }

    fn with(self, item: Item) -> Self {
        Self {
            acted: self.acted | 1 << item as u32,
            ..self
        }
    }

    fn has(self, item: Item) -> bool {
        self.with(item).acted == self.acted
    }
}

#[derive(Message, Clone, Copy)]
pub struct Hit {
    /// The player who caused it, whose Items decide what else happens.
    pub by: Entity,
    pub enemy: Entity,
    damage: f32,
    chain: Chain,
    /// Whether this is a bomb going off, which hurts everyone near this enemy as well.
    is_bomb: bool,
}

impl Hit {
    /// Whether this is a shot landing, rather than something an Item did.
    pub fn is_shot(&self) -> bool {
        self.chain.acted == 0
    }
}

/// Sticks to its parent, an enemy, and is gone when that enemy is. There is never more than
/// one on an enemy.
#[derive(Component)]
pub struct Bomb {
    by: Entity,
    damage: f32,
    fuse: f32,
    chain: Chain,
}

#[derive(Message)]
pub struct PlayerHit {
    pub player: Entity,
    pub damage: f32,
}

#[derive(Message)]
pub struct EnemyKilled {
    pub kind: Kind,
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
    bomb: Handle<ToonMaterial>,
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
            bomb: materials.add(toon(Color::srgb(0.20, 0.17, 0.32))),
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

fn shoot(
    mut commands: Commands,
    time: Res<Time>,
    ground: Ground,
    effects: Res<Effects>,
    mut players: Query<
        (
            Entity,
            &Transform,
            &Look,
            &Intent,
            &Inventory,
            &mut FireCooldown,
        ),
        (With<Player>, Without<Downed>),
    >,
    enemies: Query<(&Transform, &Enemy)>,
) {
    for (by, player, look, intent, inventory, mut cooldown) in &mut players {
        cooldown.0 = (cooldown.0 - time.delta_secs()).max(0.0);
        if !intent.fire || cooldown.0 > 0.0 {
            continue;
        }
        cooldown.0 = 1.0 / inventory.shots_per_second();

        // Shots leave the gun but must land under the crosshair, so find what the camera sees.
        let forward = look.rotation() * Vec3::NEG_Z;
        let past_player = (player.translation - look.eye).dot(forward).max(0.0);
        let start = look.eye + forward * past_player;
        let distance = enemies
            .iter()
            .filter_map(|(at, enemy)| ray_sphere(start, forward, enemy.centre(at), enemy.radius))
            .fold(ground.ray(start, forward, 120.0), f32::min);
        let target = start + forward * distance.max(1.5);

        let muzzle = player.transform_point(Vec3::new(0.55, 1.0, -0.8));
        commands.spawn((
            Shot {
                by,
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
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    ground: Ground,
    mut hits: MessageWriter<Hit>,
    mut shots: Query<(Entity, &mut Transform, &mut Shot)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Shot>>,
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
            .filter_map(|(target, at, enemy)| {
                let reach = enemy.radius + SHOT_RADIUS;
                ray_sphere(origin, direction, enemy.centre(at), reach).map(|t| (target, t))
            })
            .filter(|(_, distance)| *distance <= wall)
            .min_by(|a, b| a.1.total_cmp(&b.1));

        shot.life -= dt;
        if let Some((enemy, _)) = struck {
            hits.write(Hit {
                by: shot.by,
                enemy,
                damage: SHOT_DAMAGE,
                chain: Chain::started_by(entity),
                is_bomb: false,
            });
        }
        if struck.is_some() || wall < travel || shot.life <= 0.0 {
            commands.entity(entity).despawn();
        } else {
            transform.translation += direction * travel;
        }
    }
}

/// Count down, and keep each bomb on top of its enemy's body while that squashes and swells.
fn burn_fuses(
    time: Res<Time>,
    mut bombs: Query<(&mut Bomb, &ChildOf, &mut Transform)>,
    enemies: Query<&Enemy>,
    bodies: Query<&Transform, Without<Bomb>>,
) {
    for (mut bomb, stuck_to, mut transform) in &mut bombs {
        bomb.fuse -= time.delta_secs();
        // Throbs faster and faster.
        let burnt = 1.0 - bomb.fuse / BOMB_FUSE;
        let throb = (burnt * burnt * 5.0 * std::f32::consts::PI).sin().abs();
        transform.scale = Vec3::splat(BOMB_SIZE * (1.0 + 0.3 * throb));
        let Ok(enemy) = enemies.get(stuck_to.parent()) else {
            continue;
        };
        if let Ok(body) = bodies.get(enemy.body) {
            transform.translation = body.transform_point(Vec3::Y * enemy.radius);
        }
    }
}

fn damage_enemies(
    mut commands: Commands,
    mut hits: MessageReader<Hit>,
    mut killed: MessageWriter<EnemyKilled>,
    mut rng: ResMut<Rng>,
    effects: Res<Effects>,
    ground: Ground,
    mut players: Query<(&Inventory, &mut KillCount), With<Player>>,
    mut enemies: Query<(Entity, &Transform, &mut Health, &Enemy)>,
    bombs: Query<(Entity, &Bomb, &ChildOf)>,
    // Which enemies each Item already hurt, for each chain that isn't over.
    mut hurt: Local<HashSet<(Entity, Item, Entity)>>,
    #[cfg(test)] mut handled: Option<ResMut<tests::HitsHandled>>,
) {
    // Effects add more hits to the queue, so apart from bombs a whole chain reaction resolves in
    // one frame. It always ends, and stays small in a crowd: an Item doesn't set off itself, and
    // hurts each enemy at most once in a chain.
    let mut queue: VecDeque<Hit> = hits.read().copied().collect();
    let mut arcs = 0;

    let unfinished: HashSet<_> = bombs.iter().map(|(_, bomb, _)| bomb.chain.shot).collect();
    hurt.retain(|(shot, ..)| unfinished.contains(shot));
    let mut has_bomb = HashSet::new();
    for (entity, bomb, stuck_to) in &bombs {
        let enemy = stuck_to.parent();
        if bomb.fuse > 0.0 {
            has_bomb.insert(enemy);
            continue;
        }
        commands.entity(entity).despawn();
        hurt.insert((bomb.chain.shot, Item::StickyBomb, enemy));
        queue.push_back(Hit {
            by: bomb.by,
            enemy,
            damage: bomb.damage,
            chain: bomb.chain,
            is_bomb: true,
        });
    }

    while let Some(hit) = queue.pop_front() {
        #[cfg(test)]
        if let Some(handled) = &mut handled {
            handled.0 += 1;
        }
        let Ok((_, transform, mut health, enemy)) = enemies.get_mut(hit.enemy) else {
            continue;
        };
        if health.current <= 0.0 {
            continue;
        }
        health.current -= hit.damage;
        // Someone who left the Run can still have a shot in the air.
        let mut by = players.get_mut(hit.by).ok();
        let inventory = by.as_ref().map(|(inventory, _)| *inventory);
        let died = health.current <= 0.0;
        let floor = transform.translation;
        let centre = enemy.centre(transform);
        let (kind, radius) = (enemy.kind, enemy.radius);
        if !died {
            commands
                .entity(enemy.body)
                .insert((Flash(0.07), MeshMaterial3d(effects.flash.clone())));
        }

        let nearby = |range: f32| {
            let mut found: Vec<_> = enemies
                .iter()
                .filter(|(other, _, health, _)| *other != hit.enemy && health.current > 0.0)
                .map(|(other, at, _, enemy)| (other, enemy.centre(at)))
                .filter(|(_, at)| at.distance(centre) <= range)
                .collect();
            found.sort_by(|a, b| a.1.distance(centre).total_cmp(&b.1.distance(centre)));
            found
        };

        // How often an Item triggers on this hit, unless it already acted in this chain.
        let mut triggers = |item| match inventory {
            Some(inventory) if !hit.chain.has(item) => inventory.triggers(item, &mut rng),
            _ => 0,
        };
        let sparks = triggers(Item::ChainSpark) as usize;
        let bombs = triggers(Item::StickyBomb);
        let mut effect = |item: Item, enemy: Entity, damage: f32| {
            let first = hurt.insert((hit.chain.shot, item, enemy));
            if first {
                queue.push_back(Hit {
                    by: hit.by,
                    enemy,
                    damage,
                    chain: hit.chain.with(item),
                    is_bomb: false,
                });
            }
            first
        };

        if sparks > 0 {
            let reached = sparks * inventory.map_or(0, Inventory::spark_targets);
            nearby(SPARK_RANGE)
                .into_iter()
                .filter(|(other, _)| effect(Item::ChainSpark, *other, hit.damage * SPARK_DAMAGE))
                .take(reached)
                .for_each(|(_, at)| {
                    arcs += 1;
                    if arcs > MOST_ARCS_PER_FRAME {
                        return;
                    }
                    commands.spawn((
                        part_of_run(),
                        Arc {
                            from: centre,
                            to: at,
                            life: 0.14,
                            points: Vec::new(),
                        },
                    ));
                });
        }

        if bombs > 0 && !died && has_bomb.insert(hit.enemy) {
            let damage = inventory.map_or(0.0, Inventory::bomb_damage);
            commands.spawn((
                Bomb {
                    by: hit.by,
                    damage: bombs as f32 * damage,
                    fuse: BOMB_FUSE,
                    chain: hit.chain.with(Item::StickyBomb),
                },
                ChildOf(hit.enemy),
                part_of_run(),
                NotShadowCaster,
                Mesh3d(effects.ball.clone()),
                MeshMaterial3d(effects.bomb.clone()),
                Transform::from_xyz(0.0, 2.0 * radius, 0.0).with_scale(Vec3::splat(BOMB_SIZE)),
                children![(
                    NotShadowCaster,
                    Mesh3d(effects.ball.clone()),
                    MeshMaterial3d(effects.shot.clone()),
                    Transform::from_xyz(0.0, 1.1, 0.0).with_scale(Vec3::splat(0.4)),
                )],
            ));
        }

        let bomb = hit.is_bomb.then_some(Explosion {
            radius: BOMB_RADIUS,
            damage: hit.damage,
        });
        let heart = inventory
            .filter(|_| died && !hit.chain.has(Item::VolatileHeart))
            .and_then(Inventory::explosion);
        for (item, explosion) in [(Item::StickyBomb, bomb), (Item::VolatileHeart, heart)] {
            let Some(explosion) = explosion else { continue };
            for (other, _) in nearby(explosion.radius) {
                effect(item, other, explosion.damage);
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

        if died {
            if let Some((_, kills)) = &mut by {
                kills.0 += 1;
            }
            killed.write(EnemyKilled {
                kind,
                floor: Vec3::new(floor.x, ground.floor_below(floor), floor.z),
            });
            commands.entity(hit.enemy).despawn();
        }
    }
}

/// Put a Downed player back on their skates, where they are, with this much health and a
/// moment of safety. Does nothing for someone who is already standing.
///
/// This happens when the commands are applied. To move them somewhere else too, do that later.
pub fn get_up(player: &mut EntityCommands, health: f32) {
    player.queue(move |mut player: EntityWorldMut| {
        if player.take::<Downed>().is_none() {
            return;
        }
        if let Some(mut current) = player.get_mut::<Health>() {
            current.current = health.min(current.max);
        }
        if let Some(mut safe_for) = player.get_mut::<SafeTime>() {
            safe_for.0 = GET_UP_SAFE_TIME;
        }
        if let Some(mut transform) = player.get_mut::<Transform>() {
            transform.translation -= Downed::LIFT;
            transform.rotate_local_z(-Downed::TILT);
        }
    });
}

/// A friend who stays close gets a Downed player up. They are free to do anything else meanwhile.
fn revive(
    mut commands: Commands,
    time: Res<Time>,
    mut downed: Query<(Entity, &Transform, &Health, &mut Revival), With<Downed>>,
    standing: Query<&Transform, (With<Player>, Without<Downed>)>,
) {
    for (player, place, health, mut revival) in &mut downed {
        let close = |friend: &Transform| in_revive_range(friend.translation, place.translation);
        revival.helped = standing.iter().any(close);
        let change = match revival.helped {
            true => time.delta_secs(),
            false => -REVIVE_DRAIN * time.delta_secs(),
        };
        revival.seconds = (revival.seconds + change).clamp(0.0, REVIVE_TIME);
        if revival.seconds >= REVIVE_TIME {
            get_up(&mut commands.entity(player), REVIVE_HEALTH * health.max);
        }
    }
}

/// The Run goes on until the last player is Downed.
fn damage_players(
    mut commands: Commands,
    time: Res<Time>,
    mut hits: MessageReader<PlayerHit>,
    mut next: ResMut<NextState<GameState>>,
    mut players: Query<
        (Entity, &mut Health, &mut SafeTime, &mut Transform),
        (With<Player>, Without<Downed>),
    >,
) {
    for (_, _, mut safe_for, _) in &mut players {
        safe_for.0 -= time.delta_secs();
    }
    for hit in hits.read() {
        if let Ok((_, mut health, mut safe_for, _)) = players.get_mut(hit.player)
            && safe_for.0 <= 0.0
        {
            health.current -= hit.damage;
            safe_for.0 = PLAYER_SAFE_TIME;
        }
    }

    let (mut standing, mut fallen) = (0, 0);
    for (player, mut health, _, mut transform) in &mut players {
        if health.current <= 0.0 {
            fallen += 1;
            health.current = 0.0;
            transform.rotate_local_z(Downed::TILT);
            transform.translation += Downed::LIFT;
            commands.entity(player).insert(Downed);
        } else {
            standing += 1;
            health.current = (health.current + PLAYER_REGEN * time.delta_secs()).min(health.max);
        }
    }
    if fallen > 0 && standing == 0 {
        next.set(GameState::Dead);
    }
}

/// Reviving comes first: a friend who goes down just as it completes was in time.
fn revive_then_damage() -> ScheduleConfigs<ScheduleSystem> {
    (revive, damage_players).chain()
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
                ((fly, shoot).chain(), burn_fuses).in_set(Step::Attack),
                (damage_enemies, revive_then_damage()).in_set(Step::Damage),
                show_effects.in_set(Step::Present),
            ),
        );
}

#[cfg(test)]
pub mod testing {
    use bevy::{gizmos::AppGizmoBuilder, state::app::StatesPlugin};

    use super::*;
    use crate::ground;

    /// Everything the game does in a fight, without a window, at 60 frames per second.
    pub fn app() -> App {
        let mut app = ground::testing::app(60.0, []);
        StatesPlugin.build(&mut app);
        app.insert_state(GameState::Playing)
            .init_asset::<ToonMaterial>()
            .init_asset::<GizmoAsset>()
            .init_gizmo_group::<DefaultGizmoConfigGroup>()
            .insert_resource(Rng::new(1))
            .configure_sets(Update, (Step::Attack, Step::Damage, Step::Present).chain());
        plugin(&mut app);
        app
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{ecs::system::RunSystemOnce, state::app::StatesPlugin, time::TimeUpdateStrategy};

    use super::*;
    use crate::{
        enemy::{self, Slime},
        ground::testing,
        items::Item,
        player::{LocalPlayer, Velocity, follow_player},
    };

    fn no_effects() -> Effects {
        Effects {
            ball: default(),
            shot: default(),
            blast: default(),
            bomb: default(),
            flash: default(),
        }
    }

    /// Fire once at an enemy placed under the crosshair, and report whether it was hit.
    fn hits_what_the_crosshair_covers(look: Look, distance: f32) -> bool {
        let forward = look.rotation() * Vec3::NEG_Z;
        let facing = Quat::from_rotation_y(look.yaw);
        let mut app = testing::app(60.0, []);
        let world = app.world_mut();
        world.init_resource::<Messages<Hit>>();
        world.insert_resource(no_effects());
        world.spawn((
            LocalPlayer,
            look,
            Intent {
                fire: true,
                ..default()
            },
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
                    let look = Look {
                        yaw,
                        pitch,
                        ..default()
                    };
                    assert!(
                        hits_what_the_crosshair_covers(look, distance),
                        "missed at distance {distance}, yaw {yaw}, pitch {pitch}"
                    );
                }
            }
        }
    }

    /// A place to shoot in, with nothing in it yet.
    fn shooting_range() -> App {
        let mut app = testing::app(60.0, []);
        let world = app.world_mut();
        world.init_resource::<Messages<Hit>>();
        world.insert_resource(no_effects());
        app
    }

    /// Whether a shot hits an enemy of this size when it passes this far beside its middle.
    fn hits_in_passing(radius: f32, beside: f32) -> bool {
        let mut app = shooting_range();
        let world = app.world_mut();
        world.spawn((Enemy::other(radius), Transform::default()));
        world.spawn((
            Shot {
                by: Entity::PLACEHOLDER,
                velocity: Vec3::NEG_Z * SHOT_SPEED,
                life: 2.0,
            },
            Transform::from_xyz(beside, radius, 10.0),
        ));
        for _ in 0..30 {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(16));
            world.run_system_once(fly).unwrap();
        }
        !world.resource::<Messages<Hit>>().is_empty()
    }

    #[test]
    fn shots_hit_an_enemy_at_its_own_size() {
        assert!(hits_in_passing(enemy::RADIUS, 0.8), "a Slime, as ever");
        assert!(!hits_in_passing(enemy::RADIUS, 0.9));
        assert!(hits_in_passing(2.0, 2.1), "this would miss a Slime");
        assert!(!hits_in_passing(2.0, 2.2));
        assert!(hits_in_passing(0.2, 0.3));
        assert!(!hits_in_passing(0.2, 0.4), "this would hit a Slime");
    }

    #[test]
    fn shots_are_aimed_at_what_the_crosshair_covers_of_a_large_enemy() {
        let mut app = shooting_range();
        let world = app.world_mut();
        // Looking level, past a Slime's width but not past this one's.
        let middle = Vec3::new(2.5, 2.0, -12.0);
        let feet = Transform::from_translation(middle - Vec3::Y * 3.0);
        world.spawn((Enemy::other(3.0), feet));
        let look = Look {
            yaw: 0.0,
            pitch: 0.0,
            eye: Vec3::Y * 2.0,
        };
        let fire = Intent {
            fire: true,
            ..default()
        };
        world.spawn((Player, look, fire, Inventory::default()));
        world.run_system_once(shoot).unwrap();

        let (shot, from) = world.query::<(&Shot, &Transform)>().single(world).unwrap();
        let surface = ray_sphere(Vec3::Y * 2.0, Vec3::NEG_Z, middle, 3.0).unwrap();
        let covered = Vec3::new(0.0, 2.0, -surface);
        let towards = (covered - from.translation).normalize();
        assert!(surface > 9.0 && surface < 12.0, "{surface}");
        assert!(shot.velocity.normalize().dot(towards) > 0.99999);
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

    #[test]
    fn hits_and_kills_count_for_whoever_caused_them() {
        let mut app = testing::app(60.0, []);
        app.add_message::<Hit>()
            .add_message::<EnemyKilled>()
            .insert_resource(no_effects())
            .insert_resource(Rng::new(1))
            .add_systems(Update, (fly, shoot, damage_enemies).chain());
        let world = app.world_mut();

        // Two players back to back, each with a weak Slime ahead and a tough one beside that.
        let mut explosive = Inventory::default();
        explosive.add(Item::VolatileHeart);
        let mut place = |yaw: f32, inventory: Inventory| {
            let facing = Quat::from_rotation_y(yaw);
            let at = facing * Vec3::NEG_Z * 5.0;
            let look = Look {
                yaw,
                pitch: 0.0,
                eye: at + Vec3::Y,
            };
            let fire = Intent {
                fire: true,
                ..default()
            };
            let stance = Transform::from_translation(at).with_rotation(facing);
            let player = world.spawn((Player, look, fire, inventory, stance)).id();
            let mut slime = |offset: Vec3, health: f32| {
                let spot = Transform::from_translation(at + facing * offset);
                let mut enemy = Enemy::dummy();
                enemy.body = world.spawn_empty().id();
                world.spawn((enemy, Health::full(health), spot)).id()
            };
            let ahead = slime(Vec3::new(0.0, 0.3, -8.0), 1.0);
            let beside = slime(Vec3::new(2.0, 0.3, -8.0), 100.0);
            (player, ahead, beside)
        };
        let one = place(0.0, explosive);
        let other = place(std::f32::consts::PI, Inventory::default());
        for _ in 0..12 {
            app.update();
        }

        let world = app.world();
        for (player, ahead, _) in [one, other] {
            assert!(world.get_entity(ahead).is_err(), "hit what they aimed at");
            assert_eq!(world.get::<KillCount>(player).unwrap().0, 1);
        }
        let health = |slime| world.get::<Health>(slime).unwrap().current;
        assert_eq!(health(one.2), 86.0, "their Item made it explode");
        assert_eq!(health(other.2), 100.0, "they have no such Item");
    }

    /// How many hits the last update went through, to see how much work a crowd is.
    #[derive(Resource, Default)]
    pub struct HitsHandled(pub usize);

    /// A player holding these Items, and enemies that stay where they are put.
    struct Crowd {
        app: App,
        player: Entity,
    }

    impl Crowd {
        fn new(items: &[(Item, u32)]) -> Self {
            let mut app = testing::app(60.0, []);
            app.add_message::<Hit>()
                .add_message::<EnemyKilled>()
                .insert_resource(no_effects())
                .insert_resource(Rng::new(1))
                .init_resource::<HitsHandled>()
                .add_systems(PreUpdate, |mut hits: ResMut<HitsHandled>| hits.0 = 0)
                .add_systems(Update, (burn_fuses, damage_enemies).chain());
            let player = app.world_mut().spawn(Player).id();
            let mut crowd = Self { app, player };
            for &(item, copies) in items {
                crowd.give(item, copies);
            }
            crowd
        }

        fn give(&mut self, item: Item, copies: u32) {
            let mut player = self.app.world_mut().entity_mut(self.player);
            let mut inventory = player.get_mut::<Inventory>().unwrap();
            (0..copies).for_each(|_| inventory.add(item));
        }

        fn enemy(&mut self, x: f32, z: f32, health: f32) -> Entity {
            self.add(Enemy::dummy(), Vec3::new(x, 0.0, z), health)
        }

        fn add(&mut self, mut enemy: Enemy, feet: Vec3, health: f32) -> Entity {
            let world = self.app.world_mut();
            let middle = Transform::from_xyz(0.0, enemy.radius, 0.0);
            enemy.body = world.spawn(middle).id();
            let at = Transform::from_translation(feet);
            world.spawn((enemy, Health::full(health), at)).id()
        }

        /// Land a shot, with the Items that already acted before it.
        fn hit_after(&mut self, enemy: Entity, acted: &[Item]) {
            let shot = self.app.world_mut().spawn_empty().id();
            let chain = Chain::started_by(shot);
            self.app.world_mut().write_message(Hit {
                by: self.player,
                enemy,
                damage: SHOT_DAMAGE,
                chain: acted.iter().fold(chain, |chain, item| chain.with(*item)),
                is_bomb: false,
            });
            self.app.update();
        }

        fn hit(&mut self, enemy: Entity) {
            self.hit_after(enemy, &[]);
        }

        fn wait(&mut self, seconds: f32) {
            (0..(seconds * 60.0) as usize).for_each(|_| self.app.update());
        }

        fn lost(&self, enemy: Entity) -> f32 {
            let health = self.app.world().get::<Health>(enemy).unwrap();
            health.max - health.current
        }

        fn count<C: Component>(&mut self) -> usize {
            let world = self.app.world_mut();
            world.query::<&C>().iter(world).len()
        }
    }

    #[test]
    fn a_chain_remembers_which_items_acted() {
        let shot = Chain::started_by(Entity::PLACEHOLDER);
        assert!(Item::ALL.into_iter().all(|item| !shot.has(item)));
        let spark = shot.with(Item::ChainSpark);
        let both = spark.with(Item::StickyBomb).with(Item::ChainSpark);
        assert!(spark.has(Item::ChainSpark) && !spark.has(Item::StickyBomb));
        assert!(both.has(Item::ChainSpark) && both.has(Item::StickyBomb));
        assert!(!both.has(Item::VolatileHeart));
    }

    #[test]
    fn a_spark_that_triggers_twice_reaches_twice_as_many() {
        for (copies, reached) in [(4, 9), (8, 34)] {
            let mut crowd = Crowd::new(&[(Item::ChainSpark, copies)]);
            let aimed = crowd.enemy(0.0, 0.0, 1e3);
            let others: Vec<_> = (0..50)
                .map(|i| crowd.enemy(1.0 + 0.1 * i as f32, 0.0, 1e3))
                .collect();
            crowd.hit(aimed);
            let hurt = others.iter().filter(|&&other| crowd.lost(other) > 0.0);
            assert_eq!(hurt.count(), reached, "{copies} copies");
            let lost = crowd.lost(others[0]);
            assert!((lost - SHOT_DAMAGE * SPARK_DAMAGE).abs() < 0.01, "{lost}");
        }
    }

    #[test]
    fn a_bomb_hurts_everyone_near_when_its_fuse_runs_out() {
        // 20 copies trigger exactly three times.
        let mut crowd = Crowd::new(&[(Item::StickyBomb, 20)]);
        let aimed = crowd.enemy(0.0, 0.0, 1e4);
        let near = crowd.enemy(BOMB_RADIUS - 0.1, 0.0, 1e4);
        let far = crowd.enemy(BOMB_RADIUS + 0.1, 0.0, 1e4);
        crowd.hit(aimed);
        assert_eq!(crowd.count::<Bomb>(), 1, "one, however often it triggers");
        // More hits don't add another, or start the fuse again.
        crowd.wait(BOMB_FUSE - 0.2);
        crowd.hit(aimed);
        assert_eq!(crowd.count::<Bomb>(), 1);
        assert_eq!(crowd.lost(near), 0.0);

        crowd.wait(0.3);
        assert_eq!((crowd.count::<Bomb>(), crowd.count::<Blast>()), (0, 1));
        let damage = 3.0 * 20.0 * 20.0;
        assert_eq!(crowd.lost(aimed), 2.0 * SHOT_DAMAGE + damage);
        assert_eq!((crowd.lost(near), crowd.lost(far)), (damage, 0.0));
    }

    #[test]
    fn a_bomb_sits_on_a_large_enemy_and_goes_off_from_its_middle() {
        let mut crowd = Crowd::new(&[(Item::StickyBomb, 20)]);
        let aimed = crowd.add(Enemy::other(2.0), Vec3::ZERO, 1e4);
        // Only the middle of one is in range, and only the feet of the other.
        let middle = crowd.add(Enemy::other(3.5), Vec3::new(2.0, -2.0, 0.0), 1e4);
        let feet = crowd.add(Enemy::other(0.5), Vec3::new(2.2, 0.0, 0.0), 1e4);
        fn height<C: Component>(crowd: &mut Crowd) -> f32 {
            let world = crowd.app.world_mut();
            let mut places = world.query_filtered::<&Transform, With<C>>();
            places.single(world).unwrap().translation.y
        }
        crowd.hit(aimed);
        assert_eq!(height::<Bomb>(&mut crowd), 4.0, "on top at once");
        crowd.wait(0.1);
        assert_eq!(height::<Bomb>(&mut crowd), 4.0, "and it stays there");
        let world = crowd.app.world_mut();
        let body = world.get::<Enemy>(aimed).unwrap().body;
        *world.get_mut(body).unwrap() =
            Transform::from_xyz(0.0, 1.0, 0.0).with_scale(Vec3::splat(0.5));
        crowd.wait(0.1);
        assert_eq!(height::<Bomb>(&mut crowd), 2.0, "also on a squashed one");

        crowd.wait(BOMB_FUSE);
        assert_eq!(height::<Blast>(&mut crowd), 2.0);
        assert!(crowd.lost(middle) > 0.0);
        assert_eq!(crowd.lost(feet), 0.0);
    }

    #[test]
    fn in_the_game_bombs_go_off_and_friends_get_up() {
        let mut app = super::testing::app();
        let world = app.world_mut();
        let mut inventory = Inventory::default();
        (0..20).for_each(|_| inventory.add(Item::StickyBomb));
        let by = world.spawn((Player, inventory)).id();
        let lying = Health {
            current: 0.0,
            max: 100.0,
        };
        let beside = Transform::from_xyz(1.0, 0.0, 0.0);
        let friend = world.spawn((Player, Downed, lying, beside)).id();
        let mut enemy = Enemy::dummy();
        enemy.body = world.spawn_empty().id();
        let place = Transform::from_xyz(0.0, 0.0, -10.0);
        let enemy = world.spawn((enemy, Health::full(1e4), place)).id();
        let shot = world.spawn_empty().id();
        world.write_message(Hit {
            by,
            enemy,
            damage: SHOT_DAMAGE,
            chain: Chain::started_by(shot),
            is_bomb: false,
        });
        app.update();
        let mut bombs = app.world_mut().query::<&Bomb>();
        assert_eq!(bombs.iter(app.world()).len(), 1);

        for _ in 0..((REVIVE_TIME + 0.2) * 60.0) as usize {
            app.update();
        }
        let world = app.world();
        assert_eq!(bombs.iter(world).len(), 0);
        // 20 copies trigger three times.
        let left = world.get::<Health>(enemy).unwrap().current;
        assert_eq!(1e4 - left, SHOT_DAMAGE + 3.0 * 20.0 * 20.0);
        assert!(world.get::<Downed>(friend).is_none());
    }

    #[test]
    fn a_bomb_goes_away_quietly_with_its_slime() {
        let mut crowd = Crowd::new(&[(Item::StickyBomb, 20)]);
        let aimed = crowd.enemy(0.0, 0.0, 20.0);
        let near = crowd.enemy(1.0, 0.0, 1e4);
        crowd.hit(aimed);
        assert_eq!(crowd.count::<Bomb>(), 1);
        crowd.hit(aimed);
        assert_eq!(crowd.count::<Bomb>(), 0);
        crowd.wait(2.0 * BOMB_FUSE);
        assert_eq!((crowd.count::<Blast>(), crowd.lost(near)), (0, 0.0));
    }

    #[test]
    fn a_spark_can_plant_a_bomb_that_never_sparks_again() {
        let items = [(Item::ChainSpark, 4), (Item::StickyBomb, 20)];
        let mut crowd = Crowd::new(&items);
        let aimed = crowd.enemy(0.0, 0.0, 1e5);
        let sparked = crowd.enemy(5.0, 0.0, 1e5);
        let beside = crowd.enemy(5.0 + BOMB_RADIUS - 0.1, 0.0, 1e5);
        crowd.hit_after(sparked, &[Item::ChainSpark]);
        assert_eq!((crowd.count::<Bomb>(), crowd.count::<Arc>()), (1, 0));
        crowd.wait(2.0 * BOMB_FUSE);
        assert!(crowd.lost(beside) > 0.0, "it went off");
        assert_eq!((crowd.count::<Arc>(), crowd.lost(aimed)), (0, 0.0));

        // From the start: the shot sparks, and each of those sparks plants a bomb.
        crowd.hit(aimed);
        assert_eq!((crowd.count::<Bomb>(), crowd.count::<Arc>()), (3, 2));
    }

    #[test]
    fn a_bomb_from_a_shot_can_spark_but_that_spark_plants_no_bomb() {
        let mut crowd = Crowd::new(&[(Item::StickyBomb, 20)]);
        let aimed = crowd.enemy(0.0, 0.0, 1e5);
        let far = crowd.enemy(5.0, 0.0, 1e5);
        crowd.hit(aimed);
        crowd.give(Item::ChainSpark, 4);
        crowd.wait(BOMB_FUSE + 0.1);
        assert_eq!((crowd.count::<Bomb>(), crowd.count::<Arc>()), (0, 1));
        assert!(crowd.lost(far) > 0.0);
    }

    #[test]
    fn a_slime_killed_by_an_explosion_does_not_explode_again() {
        let mut crowd = Crowd::new(&[(Item::VolatileHeart, 1)]);
        let aimed = crowd.enemy(0.0, 0.0, 1.0);
        let next = crowd.enemy(2.5, 0.0, 1.0);
        let last = crowd.enemy(5.0, 0.0, 100.0);
        crowd.hit(aimed);
        assert!(crowd.app.world().get_entity(next).is_err());
        assert_eq!((crowd.count::<Blast>(), crowd.lost(last)), (1, 0.0));
    }

    #[test]
    fn explosions_of_one_chain_do_not_add_up() {
        let mut crowd = Crowd::new(&[(Item::ChainSpark, 4), (Item::VolatileHeart, 1)]);
        let strong = crowd.enemy(0.0, 0.0, 1000.0);
        let weak = [-1.0, 1.0].map(|x| crowd.enemy(x, 0.0, 1.0));
        // The shot sparks to both weak ones, and both explode beside the strong one.
        crowd.hit(strong);
        for enemy in weak {
            assert!(crowd.app.world().get_entity(enemy).is_err());
        }
        assert_eq!(crowd.count::<Blast>(), 2);
        assert_eq!(crowd.lost(strong), SHOT_DAMAGE + 14.0);
    }

    #[test]
    fn every_chain_ends_however_large_the_stacks_and_the_crowd() {
        const ENEMIES: usize = 250;
        let copies = 1000;
        let mut crowd = Crowd::new(&Item::ALL.map(|item| (item, copies)));
        // All within reach of each other. Some die at once and explode, the others last.
        let enemies: Vec<_> = (0..ENEMIES)
            .map(|i| {
                let health = if i % 5 == 1 { 1.0 } else { 1e9 };
                let (x, z) = ((i % 16) as f32 * 0.1, (i / 16) as f32 * 0.1);
                crowd.enemy(x, z, health)
            })
            .collect();

        // One chain hurts an enemy at most once with the shot and once with each Item.
        let held = crowd.app.world().get::<Inventory>(crowd.player).unwrap();
        let bomb = held.bomb_damage() * (0.15 * copies as f32).ceil();
        let heart = held.explosion().unwrap().damage;
        let spark = bomb.max(heart) * SPARK_DAMAGE;
        let most = (SHOT_DAMAGE + spark + bomb + heart) * 1.001;
        crowd.hit(enemies[0]);
        let hits = crowd.app.world().resource::<HitsHandled>().0;
        assert!(hits <= 1 + 3 * ENEMIES, "{hits} hits in one update");
        assert!(crowd.count::<Bomb>() > ENEMIES / 2, "it did spread");
        assert!(crowd.count::<Arc>() <= MOST_ARCS_PER_FRAME);
        crowd.wait(2.0 * BOMB_FUSE);
        assert_eq!(crowd.count::<Bomb>(), 0, "it ended");
        let left = enemies
            .iter()
            .filter(|&&enemy| crowd.app.world().get_entity(enemy).is_ok());
        let left: Vec<_> = left.copied().collect();
        assert_eq!(left.len(), ENEMIES * 4 / 5);
        for &enemy in &left {
            let lost = crowd.lost(enemy);
            assert!(lost >= bomb && lost <= most, "{lost} of at most {most}");
        }

        // Many chains through each other, for longer than a fuse. In one update a shot lands, and
        // the bombs of one earlier shot go off. Each of those chains hits everyone once with each
        // Item at most.
        let most_hits = 2 * (1 + 3 * ENEMIES);
        let mut busiest = 0;
        for shot in 0..120 {
            crowd.hit(left[shot * 7 % left.len()]);
            assert!(crowd.count::<Bomb>() <= left.len(), "one on each at most");
            let hits = crowd.app.world().resource::<HitsHandled>().0;
            assert!(hits <= most_hits, "{hits} hits in one update");
            busiest = busiest.max(hits);
        }
        assert!(busiest >= 2 * left.len(), "it was busy: {busiest}");
        crowd.wait(2.0 * BOMB_FUSE);
        assert_eq!(crowd.count::<Bomb>(), 0);
    }

    #[test]
    fn a_kill_says_which_kind_of_enemy_died() {
        let mut app = shooting_range();
        app.add_message::<EnemyKilled>()
            .insert_resource(Rng::new(1))
            .add_systems(Update, damage_enemies);
        let world = app.world_mut();
        for (enemy, x) in [(Enemy::other(2.0), 0.0), (Enemy::dummy(), 9.0)] {
            let weak = (Health::full(1.0), Transform::from_xyz(x, 0.0, 0.0));
            let enemy = world.spawn((enemy, weak)).id();
            world.write_message(Hit {
                by: Entity::PLACEHOLDER,
                enemy,
                damage: SHOT_DAMAGE,
                chain: Chain::started_by(Entity::PLACEHOLDER),
                is_bomb: false,
            });
        }
        app.update();

        let mut killed = app.world_mut().resource_mut::<Messages<EnemyKilled>>();
        let kinds: Vec<Kind> = killed.drain().map(|kill| kill.kind).collect();
        assert_eq!(kinds, [Kind::Other, Kind::Slime]);
    }

    #[test]
    fn the_run_is_lost_when_nobody_is_left_standing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .insert_state(GameState::Playing)
            .add_message::<PlayerHit>()
            .add_systems(Update, damage_players);
        let players = [0, 1].map(|_| app.world_mut().spawn(Player).id());
        let hurt = |app: &mut App, player: Entity, damage: f32| {
            app.world_mut().write_message(PlayerHit { player, damage });
            (0..2).for_each(|_| app.update());
            let world = app.world();
            let health = players.map(|player| world.get::<Health>(player).unwrap().current);
            (health, **world.resource::<State<GameState>>())
        };

        let (health, _) = hurt(&mut app, players[0], 30.0);
        assert!(health[0] < 71.0 && health[1] == 100.0, "{health:?}");
        // Each has their own moment of safety after a hit.
        let (health, _) = hurt(&mut app, players[1], 40.0);
        assert!(health[0] < 71.0 && health[1] < 61.0, "{health:?}");

        (0..30).for_each(|_| app.update());
        let (health, state) = hurt(&mut app, players[0], 200.0);
        assert_eq!((health[0], state), (0.0, GameState::Playing));
        assert!(app.world().get::<Downed>(players[0]).is_some());
        let (_, state) = hurt(&mut app, players[1], 200.0);
        assert_eq!(state, GameState::Dead);
    }

    /// Two players 2 m apart, in a Run that can be lost.
    struct Pair {
        app: App,
        players: [Entity; 2],
        fps: f32,
    }

    impl Pair {
        fn new(fps: f32) -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                    1.0 / fps,
                )))
                .insert_state(GameState::Playing)
                .add_message::<PlayerHit>()
                .add_systems(Update, revive_then_damage());
            let players = [0.0, 2.0].map(|x| {
                let place = Transform::from_xyz(x, 0.0, 0.0);
                app.world_mut().spawn((Player, place)).id()
            });
            app.update();
            Self { app, players, fps }
        }

        fn hit(&mut self, index: usize, damage: f32) {
            let player = self.players[index];
            let hit = PlayerHit { player, damage };
            self.app.world_mut().write_message(hit);
            self.app.update();
        }

        fn wait(&mut self, seconds: f32) {
            let frames = (seconds * self.fps).round() as usize;
            (0..frames).for_each(|_| self.app.update());
        }

        fn get<C: Component>(&self, index: usize) -> Option<&C> {
            self.app.world().get(self.players[index])
        }

        fn place(&mut self, index: usize, x: f32) {
            let mut player = self.app.world_mut().entity_mut(self.players[index]);
            player.get_mut::<Transform>().unwrap().translation.x = x;
        }

        fn is_down(&self, index: usize) -> bool {
            self.get::<Downed>(index).is_some()
        }

        fn progress(&self, index: usize) -> f32 {
            self.get::<Revival>(index).unwrap().progress()
        }

        fn health(&self, index: usize) -> f32 {
            self.get::<Health>(index).unwrap().current
        }

        /// Going to another state takes one more frame.
        fn is_lost(&mut self) -> bool {
            self.app.update();
            **self.app.world().resource::<State<GameState>>() == GameState::Dead
        }
    }

    #[test]
    fn a_friend_who_stays_close_revives_you_at_any_frame_rate() {
        for fps in [30.0, 60.0, 240.0] {
            let mut pair = Pair::new(fps);
            let before = *pair.get::<Transform>(0).unwrap();
            pair.hit(0, 200.0);
            assert!(pair.is_down(0));
            assert_ne!(pair.get::<Transform>(0), Some(&before), "lies down");

            pair.wait(REVIVE_TIME - 0.1);
            assert!(pair.is_down(0), "too early at {fps} fps");
            assert!(pair.get::<Revival>(0).unwrap().helped);
            assert!(pair.progress(0) > 0.9 && pair.progress(0) < 1.0);
            pair.wait(0.2);
            assert!(!pair.is_down(0), "too late at {fps} fps");

            assert!(pair.get::<Revival>(0).is_none());
            assert!((pair.health(0) - 40.0).abs() < 1.0, "{}", pair.health(0));
            let after = *pair.get::<Transform>(0).unwrap();
            assert!(after.translation.distance(before.translation) < 1e-5);
            assert!(after.rotation.angle_between(before.rotation) < 1e-3);
        }
    }

    #[test]
    fn getting_up_comes_with_a_moment_of_safety() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        pair.wait(REVIVE_TIME + 0.1);
        pair.hit(0, 200.0);
        assert!(!pair.is_down(0), "still safe");
        pair.wait(GET_UP_SAFE_TIME);
        pair.hit(0, 200.0);
        assert!(pair.is_down(0), "can go down again");
        assert!(pair.progress(0) < 0.1, "and has to wait all over again");
    }

    #[test]
    fn the_time_runs_back_when_the_friend_leaves() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        pair.wait(2.0);
        let most = pair.progress(0);
        pair.place(1, REVIVE_RANGE + 0.5);
        pair.wait(1.0);
        assert!(!pair.get::<Revival>(0).unwrap().helped);
        let left = pair.progress(0);
        assert!((most - left - REVIVE_DRAIN / REVIVE_TIME).abs() < 0.02);
        pair.wait(5.0);
        assert!(pair.is_down(0));
        assert_eq!(pair.progress(0), 0.0);
    }

    #[test]
    fn a_downed_friend_revives_nobody_and_several_are_no_faster() {
        let mut pair = Pair::new(60.0);
        // Someone too far away to help keeps the Run going.
        let far = Transform::from_xyz(50.0, 0.0, 0.0);
        let third = pair.app.world_mut().spawn((Player, far)).id();
        pair.hit(0, 200.0);
        pair.hit(1, 200.0);
        pair.wait(2.0 * REVIVE_TIME);
        assert!(pair.is_down(0) && pair.is_down(1));
        assert_eq!(pair.progress(0), 0.0);

        // Now two stand close to the first.
        get_up(
            &mut pair.app.world_mut().commands().entity(pair.players[1]),
            50.0,
        );
        let mut third = pair.app.world_mut().entity_mut(third);
        third.get_mut::<Transform>().unwrap().translation.x = 1.0;
        pair.wait(REVIVE_TIME - 0.1);
        assert!(!pair.is_down(1) && pair.is_down(0));
        pair.wait(0.2);
        assert!(!pair.is_down(0));
    }

    #[test]
    fn the_run_is_lost_when_the_friend_goes_down_during_a_revive() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        pair.wait(REVIVE_TIME - 0.5);
        pair.hit(1, 200.0);
        assert!(pair.is_down(0) && pair.is_down(1));
        assert!(pair.is_lost());
    }

    #[test]
    fn a_revive_that_completes_as_the_friend_goes_down_saves_the_run() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        let mut player = pair.app.world_mut().entity_mut(pair.players[0]);
        player.get_mut::<Revival>().unwrap().seconds = REVIVE_TIME - 0.001;
        pair.hit(1, 200.0);
        assert!(!pair.is_down(0) && pair.is_down(1));
        assert!(!pair.is_lost());
    }

    #[test]
    fn the_time_so_far_goes_away_with_being_downed() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        pair.wait(2.0);
        let mut player = pair.app.world_mut().entity_mut(pair.players[0]);
        player.remove::<Downed>();
        pair.app.world_mut().flush();
        assert!(pair.get::<Revival>(0).is_none());
        pair.app.update();
        assert!(pair.is_down(0), "still out of health");
        assert!(pair.progress(0) < 0.1, "{}", pair.progress(0));
    }

    #[test]
    fn getting_up_twice_changes_nothing() {
        let mut pair = Pair::new(60.0);
        pair.hit(0, 200.0);
        let player = pair.players[0];
        for health in [500.0, 10.0] {
            get_up(&mut pair.app.world_mut().commands().entity(player), health);
            pair.app.update();
        }
        assert_eq!(pair.health(0), 100.0, "never more than fits");
        assert!(pair.get::<Transform>(0).unwrap().translation.length() < 1e-5);
    }
    #[test]
    fn slimes_go_after_a_revived_player_again() {
        let floor = avian3d::prelude::Collider::cuboid(200.0, 2.0, 200.0);
        let mut app = testing::app(60.0, [(floor, Transform::from_xyz(0.0, -1.0, 0.0))]);
        StatesPlugin.build(&mut app);
        app.insert_state(GameState::Playing)
            .init_asset::<ToonMaterial>()
            .init_resource::<crate::demo::Options>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Rng::new(1))
            .add_message::<PlayerHit>();
        enemy::plugin(&mut app);
        app.add_systems(Update, revive_then_damage().after(Step::Move));
        app.update();

        let world = app.world_mut();
        let [you, friend] = [1.0, -2.5].map(|x| {
            let place = Transform::from_xyz(x, 0.0, 0.0);
            world.spawn((Player, place)).id()
        });
        world.spawn((
            Enemy::dummy(),
            Slime::default(),
            Velocity::default(),
            Transform::default(),
        ));
        world.write_message(PlayerHit {
            player: you,
            damage: 200.0,
        });
        let health = |app: &App, player| app.world().get::<Health>(player).unwrap().current;
        for _ in 0..150 {
            app.update();
            assert_eq!(health(&app, you), 0.0);
        }
        assert!(health(&app, friend) < 100.0, "the only one left to hit");

        // Once you're up, the friend skates off and leaves you with the Slime.
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().get::<Downed>(you).is_none());
        let mut place = app.world_mut().get_mut::<Transform>(friend).unwrap();
        place.translation.x = -90.0;
        let before = health(&app, you);
        for _ in 0..240 {
            app.update();
        }
        assert!(health(&app, you) < before);
    }
}
