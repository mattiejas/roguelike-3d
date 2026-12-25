//! Stackable items. Each one is a hook into combat, and its strength is a function of how
//! many you hold, so new items are a new variant plus the place that asks about it.

use bevy::prelude::*;

use crate::{
    GameState, Step,
    combat::{Downed, EnemyKilled},
    flow::part_of_run,
    player::Player,
    playground::START,
    rng::Rng,
    toon::{ToonMaterial, glowing},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Passive: fire faster.
    QuickTrigger,
    /// On hit: lightning may arc to nearby enemies.
    ChainSpark,
    /// On kill: the enemy explodes, which can kill more enemies and chain.
    VolatileHeart,
}

impl Item {
    pub const ALL: [Item; 3] = [Item::QuickTrigger, Item::ChainSpark, Item::VolatileHeart];

    pub fn name(self) -> &'static str {
        match self {
            Item::QuickTrigger => "Quick Trigger",
            Item::ChainSpark => "Chain Spark",
            Item::VolatileHeart => "Volatile Heart",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Item::QuickTrigger => "+20% fire rate",
            Item::ChainSpark => "25% chance on hit to arc lightning",
            Item::VolatileHeart => "Enemies explode when killed",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Item::QuickTrigger => Color::srgb(1.0, 0.80, 0.25),
            Item::ChainSpark => Color::srgb(0.40, 0.75, 1.0),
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
            Item::VolatileHeart => "items/volatile_heart.png",
        }
    }

    /// What its card is printed on.
    pub fn paper(self) -> Color {
        match self {
            Item::QuickTrigger => Color::srgb_u8(0xFF, 0xE3, 0xA3),
            Item::ChainSpark => Color::srgb_u8(0xBF, 0xE3, 0xF2),
            Item::VolatileHeart => Color::srgb_u8(0xFF, 0xE3, 0xEC),
        }
    }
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

    /// How many extra enemies a spark reaches, if it goes off.
    pub fn spark_targets(&self) -> usize {
        match self.count(Item::ChainSpark) {
            0 => 0,
            stacks => 1 + 2 * stacks as usize,
        }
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

#[derive(Resource)]
struct PickupLooks {
    mesh: Handle<Mesh>,
    materials: [Handle<ToonMaterial>; Item::ALL.len()],
}

impl FromWorld for PickupLooks {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::from_length(0.55));
        let mut materials = world.resource_mut::<Assets<ToonMaterial>>();
        Self {
            mesh,
            materials: Item::ALL.map(|item| materials.add(glowing(item.color(), 0.35))),
        }
    }
}

fn spawn_pickup(commands: &mut Commands, looks: &PickupLooks, item: Item, position: Vec3) {
    commands.spawn((
        Pickup(item),
        part_of_run(),
        Mesh3d(looks.mesh.clone()),
        MeshMaterial3d(looks.materials[item as usize].clone()),
        Transform::from_translation(position + Vec3::Y),
    ));
}

/// Offer one of each at the start of a run, so every effect can be tried straight away.
fn spawn_starting_items(mut commands: Commands, looks: Res<PickupLooks>) {
    for (index, item) in Item::ALL.into_iter().enumerate() {
        let x = (index as f32 - 1.0) * 3.0;
        spawn_pickup(&mut commands, &looks, item, START + Vec3::new(x, 0.0, -6.0));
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

fn spin(time: Res<Time>, mut pickups: Query<&mut Transform, With<Pickup>>) {
    for mut transform in &mut pickups {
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
        assert_eq!(empty.explosion(), None);
    }

    #[test]
    fn every_extra_stack_is_stronger() {
        for stacks in 0..6 {
            let rate = |n| holding(Item::QuickTrigger, n).shots_per_second();
            assert!(rate(stacks + 1) > rate(stacks));
            let sparks = |n| holding(Item::ChainSpark, n).spark_targets();
            assert!(sparks(stacks + 1) > sparks(stacks));
        }
        let one = holding(Item::VolatileHeart, 1).explosion().unwrap();
        let three = holding(Item::VolatileHeart, 3).explosion().unwrap();
        assert!(three.radius > one.radius && three.damage > one.damage);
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
