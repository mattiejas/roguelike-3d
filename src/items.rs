//! Stackable items. Each one is a hook into combat, and its strength is a function of how
//! many you hold, so new items are a new variant plus the place that asks about it.

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    GameState, Step,
    combat::{Downed, EnemyKilled},
    flow::part_of_run,
    player::Player,
    playground::START,
    rng::Rng,
    toon::{ToonMaterial, glowing},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// Passive: fire faster.
    QuickTrigger,
    /// On hit: lightning may arc to nearby enemies.
    ChainSpark,
    /// On hit: a bomb may stick to the enemy, and go off a moment later.
    StickyBomb,
    /// On kill: the enemy explodes.
    VolatileHeart,
}

impl Item {
    pub const ALL: [Item; 4] = [
        Item::QuickTrigger,
        Item::ChainSpark,
        Item::StickyBomb,
        Item::VolatileHeart,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Item::QuickTrigger => "Quick Trigger",
            Item::ChainSpark => "Chain Spark",
            Item::StickyBomb => "Sticky Bomb",
            Item::VolatileHeart => "Volatile Heart",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Item::QuickTrigger => "+20% fire rate",
            Item::ChainSpark => "+25% chance on hit to arc lightning",
            Item::StickyBomb => "+15% chance on hit to stick a bomb",
            Item::VolatileHeart => "Enemies explode when killed",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Item::QuickTrigger => Color::srgb(1.0, 0.80, 0.25),
            Item::ChainSpark => Color::srgb(0.40, 0.75, 1.0),
            Item::StickyBomb => Color::srgb(0.50, 0.85, 0.30),
            Item::VolatileHeart => Color::srgb(1.0, 0.35, 0.45),
        }
    }

    pub fn is_rare(self) -> bool {
        self == Item::VolatileHeart
    }

    pub fn icon(self) -> &'static str {
        match self {
            Item::QuickTrigger => "items/quick_trigger.png",
            Item::ChainSpark => "items/chain_spark.png",
            Item::StickyBomb => "items/sticky_bomb.png",
            Item::VolatileHeart => "items/volatile_heart.png",
        }
    }

    /// What its card is printed on.
    pub fn paper(self) -> Color {
        match self {
            Item::QuickTrigger => Color::srgb_u8(0xFF, 0xE3, 0xA3),
            Item::ChainSpark => Color::srgb_u8(0xBF, 0xE3, 0xF2),
            Item::StickyBomb => Color::srgb_u8(0xD3, 0xEC, 0xB4),
            Item::VolatileHeart => Color::srgb_u8(0xFF, 0xE3, 0xEC),
        }
    }
}

/// Chances and damage of the first copy, and of every copy after that.
const SPARK_CHANCE: f32 = 0.25;
const BOMB_CHANCE: f32 = 0.15;
const BOMB_DAMAGE: f32 = 20.0;

/// The rule for every Item that triggers by chance: above 100% it triggers for certain, with a
/// chance of once more. So 250% is twice, and half of the time a third time.
fn triggers(chance: f32, rng: &mut Rng) -> u32 {
    chance.trunc() as u32 + u32::from(rng.chance(chance.fract()))
}

#[derive(Component, Default, Clone)]
pub struct Inventory {
    counts: [u32; Item::ALL.len()],
}

impl Inventory {
    pub fn count(&self, item: Item) -> u32 {
        self.counts[item as usize]
    }

    pub fn add(&mut self, item: Item) {
        self.counts[item as usize] += 1;
    }

    pub fn shots_per_second(&self) -> f32 {
        4.0 * (1.0 + 0.2 * self.count(Item::QuickTrigger) as f32)
    }

    /// How likely an Item is to trigger on a hit. Each copy adds the same again, without limit.
    fn chance(&self, item: Item) -> f32 {
        let per_copy = match item {
            Item::ChainSpark => SPARK_CHANCE,
            Item::StickyBomb => BOMB_CHANCE,
            Item::QuickTrigger | Item::VolatileHeart => 0.0,
        };
        per_copy * self.count(item) as f32
    }

    /// How many times an Item triggers on this hit. More than once makes a single effect
    /// stronger, rather than giving several.
    pub fn triggers(&self, item: Item, rng: &mut Rng) -> u32 {
        triggers(self.chance(item), rng)
    }

    /// How many extra enemies a spark reaches each time it triggers.
    pub fn spark_targets(&self) -> usize {
        match self.count(Item::ChainSpark) {
            0 => 0,
            stacks => 1 + 2 * stacks as usize,
        }
    }

    /// What a bomb does to everyone near it, for each time it triggers.
    pub fn bomb_damage(&self) -> f32 {
        BOMB_DAMAGE * self.count(Item::StickyBomb) as f32
    }

    pub fn explosion(&self) -> Option<Explosion> {
        match self.count(Item::VolatileHeart) {
            0 => None,
            stacks => Some(Explosion {
                radius: 3.0 + 0.8 * (stacks - 1) as f32,
                damage: 14.0 * stacks as f32,
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Explosion {
    pub radius: f32,
    pub damage: f32,
}

#[derive(Component)]
pub struct Pickup(pub Item);

/// A player picked this up.
#[derive(Message)]
pub struct Collected {
    pub by: Entity,
    pub item: Item,
}

/// The part of a pickup that tumbles around.
#[derive(Component)]
struct Tumbles;

/// The ring and the beam of light that only a Rare Item has on the ground. They are gold for
/// all of them, so that you can tell from afar without knowing the Items.
#[derive(Component)]
struct RareGlow;

const BEAM_HEIGHT: f32 = 7.0;

#[derive(Resource)]
pub struct PickupLooks {
    mesh: Handle<Mesh>,
    materials: [Handle<ToonMaterial>; Item::ALL.len()],
    ring: Handle<Mesh>,
    beam: Handle<Mesh>,
    gold: Handle<ToonMaterial>,
}

impl FromWorld for PickupLooks {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mesh = meshes.add(Cuboid::from_length(0.55));
        let ring = meshes.add(Torus::new(0.72, 0.88));
        let beam = meshes.add(Cylinder::new(0.07, BEAM_HEIGHT));
        let mut materials = world.resource_mut::<Assets<ToonMaterial>>();
        Self {
            mesh,
            materials: Item::ALL.map(|item| materials.add(glowing(item.color(), 0.35))),
            ring,
            beam,
            gold: materials.add(glowing(Color::srgb(1.0, 0.78, 0.2), 0.8)),
        }
    }
}

/// Leave an Item at a spot on the floor, for whoever comes first.
pub fn spawn_pickup(commands: &mut Commands, looks: &PickupLooks, item: Item, floor: Vec3) {
    let mut pickup = commands.spawn((
        Pickup(item),
        part_of_run(),
        Transform::from_translation(floor + Vec3::Y),
        Visibility::default(),
    ));
    pickup.with_child((
        Tumbles,
        Mesh3d(looks.mesh.clone()),
        MeshMaterial3d(looks.materials[item as usize].clone()),
    ));
    if item.is_rare() {
        let glow = |mesh: &Handle<Mesh>, up: f32| {
            (
                RareGlow,
                NotShadowCaster,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(looks.gold.clone()),
                Transform::from_xyz(0.0, up, 0.0),
            )
        };
        pickup.with_child(glow(&looks.ring, -0.85));
        // Starts above the Item, so that it doesn't hide it.
        pickup.with_child(glow(&looks.beam, 0.7 + BEAM_HEIGHT / 2.0));
    }
}

/// Offer one of each at the start of a run, so every effect can be tried straight away.
fn spawn_starting_items(mut commands: Commands, looks: Res<PickupLooks>) {
    for (index, item) in Item::ALL.into_iter().enumerate() {
        let x = (index as f32 - (Item::ALL.len() - 1) as f32 / 2.0) * 3.0;
        spawn_pickup(
            &mut commands,
            &looks,
            item,
            Vec3::new(START.x + x, 0.0, START.z - 6.0),
        );
    }
}

fn drop_items(
    mut commands: Commands,
    mut kills: MessageReader<EnemyKilled>,
    mut rng: ResMut<Rng>,
    looks: Res<PickupLooks>,
) {
    for kill in kills.read() {
        if rng.chance(0.07) {
            let item = Item::ALL[(rng.unit() * Item::ALL.len() as f32) as usize];
            spawn_pickup(&mut commands, &looks, item, kill.floor);
        }
    }
}

fn spin(time: Res<Time>, mut tumbling: Query<&mut Transform, With<Tumbles>>) {
    for mut transform in &mut tumbling {
        let tilt = Quat::from_rotation_x(0.6);
        transform.rotation = Quat::from_rotation_y(time.elapsed_secs() * 1.8) * tilt;
    }
}

fn collect(
    mut commands: Commands,
    mut collected: MessageWriter<Collected>,
    mut players: Query<(Entity, &Transform, &mut Inventory), (With<Player>, Without<Downed>)>,
    pickups: Query<(Entity, &Transform, &Pickup)>,
) {
    for (entity, transform, &Pickup(item)) in &pickups {
        // Whoever is closest gets it.
        let nearest = players
            .iter_mut()
            .map(|(by, player, inventory)| {
                let reach = transform.translation.distance(player.translation + Vec3::Y);
                (reach, by, inventory)
            })
            .filter(|(reach, ..)| *reach < 1.3)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, by, mut inventory)) = nearest {
            inventory.add(item);
            collected.write(Collected { by, item });
            commands.entity(entity).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<PickupLooks>()
        .add_message::<Collected>()
        .add_systems(OnEnter(GameState::Playing), spawn_starting_items)
        .add_systems(
            Update,
            (
                collect.in_set(Step::Move),
                (drop_items, spin)
                    .in_set(Step::Present)
                    .run_if(in_state(GameState::Playing)),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(item: Item, stacks: u32) -> Inventory {
        let mut inventory = Inventory::default();
        (0..stacks).for_each(|_| inventory.add(item));
        inventory
    }

    #[test]
    fn items_do_nothing_until_picked_up() {
        let empty = Inventory::default();
        assert_eq!(empty.shots_per_second(), 4.0);
        assert_eq!(empty.spark_targets(), 0);
        assert_eq!(empty.bomb_damage(), 0.0);
        assert_eq!(empty.explosion(), None);
        let mut rng = Rng::new(1);
        for item in Item::ALL {
            assert!((0..100).all(|_| empty.triggers(item, &mut rng) == 0));
        }
    }

    #[test]
    fn every_extra_stack_is_stronger() {
        for stacks in 0..6 {
            let rate = |n| holding(Item::QuickTrigger, n).shots_per_second();
            assert!(rate(stacks + 1) > rate(stacks));
            let sparks = |n| holding(Item::ChainSpark, n).spark_targets();
            assert!(sparks(stacks + 1) > sparks(stacks));
            let damage = |n| holding(Item::StickyBomb, n).bomb_damage();
            assert!(damage(stacks + 1) > damage(stacks));
            for item in [Item::ChainSpark, Item::StickyBomb] {
                let chance = |n| holding(item, n).chance(item);
                assert!(chance(stacks + 1) > chance(stacks), "{item:?}");
            }
        }
        let one = holding(Item::VolatileHeart, 1).explosion().unwrap();
        let three = holding(Item::VolatileHeart, 3).explosion().unwrap();
        assert!(three.radius > one.radius && three.damage > one.damage);
    }

    #[test]
    fn the_whole_part_of_a_chance_is_certain_and_the_rest_is_rolled() {
        let mut rng = Rng::new(1);
        let mut average = |chance: f32, allowed: [u32; 2]| {
            let rolls = 10_000;
            let total: u32 = (0..rolls)
                .map(|_| {
                    let times = triggers(chance, &mut rng);
                    assert!(allowed.contains(&times), "{times} times at {chance}");
                    times
                })
                .sum();
            total as f32 / rolls as f32
        };
        assert_eq!(average(0.0, [0, 0]), 0.0);
        assert!((average(0.25, [0, 1]) - 0.25).abs() < 0.02);
        assert_eq!(average(1.0, [1, 1]), 1.0);
        assert!((average(1.4, [1, 2]) - 1.4).abs() < 0.02);
        assert_eq!(average(3.0, [3, 3]), 3.0);
    }

    #[test]
    fn the_cards_tell_the_real_chances() {
        for item in [Item::ChainSpark, Item::StickyBomb] {
            let chance = holding(item, 1).chance(item);
            let words = item.description();
            let expected = format!("+{}% chance", (chance * 100.0).round());
            assert!(words.starts_with(&expected), "{words}");
        }
    }

    #[test]
    fn only_volatile_heart_is_rare() {
        let rare: Vec<_> = Item::ALL.into_iter().filter(|i| i.is_rare()).collect();
        assert_eq!(rare, [Item::VolatileHeart]);
    }

    #[test]
    fn only_a_rare_item_stands_in_a_beam_on_the_ground() {
        for item in Item::ALL {
            let mut app = App::new();
            app.insert_resource(PickupLooks {
                mesh: default(),
                materials: default(),
                ring: default(),
                beam: default(),
                gold: default(),
            })
            .add_systems(
                Startup,
                move |mut commands: Commands, looks: Res<PickupLooks>| {
                    spawn_pickup(&mut commands, &looks, item, Vec3::ZERO);
                },
            );
            app.update();
            let world = app.world_mut();
            let beams = world.query::<&RareGlow>().iter(world).len();
            assert_eq!(beams > 0, item.is_rare(), "{item:?}");
        }
    }

    #[test]
    fn a_pickup_goes_to_the_closest_player_alone() {
        let mut app = App::new();
        app.add_message::<Collected>().add_systems(Update, collect);
        let world = app.world_mut();
        let players =
            [-0.8, 0.5].map(|x| world.spawn((Player, Transform::from_xyz(x, 0.0, 0.0))).id());
        let pickup = || (Pickup(Item::ChainSpark), Transform::from_xyz(0.0, 1.0, 0.0));
        let held = |app: &App| {
            players.map(|player| {
                let inventory = app.world().get::<Inventory>(player).unwrap();
                inventory.count(Item::ChainSpark)
            })
        };
        world.spawn(pickup());
        app.update();
        assert_eq!(held(&app), [0, 1]);

        // Someone Downed leaves it for the other.
        app.world_mut().entity_mut(players[1]).insert(Downed);
        app.world_mut().spawn(pickup());
        app.update();
        assert_eq!(held(&app), [1, 1]);
    }
}
