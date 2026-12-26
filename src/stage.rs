//! From one Stage to the next. The Run goes on: its clock, and everyone's Items, health and
//! kills stay as they are.
//!
//! To add something to a Stage, spawn it with [`crate::flow::part_of_stage`] when
//! [`StageStarted`] arrives.

use bevy::prelude::*;

use crate::{
    GameState, Step,
    combat::{Arc, Blast, Downed, Health, Shot, get_up},
    enemy::{Enemy, Run},
    flow::{PartOfStage, Screen},
    items::Pickup,
    player::{Look, Player, Velocity, start},
    skate::Skating,
};

/// The share of their health with which a Downed player returns at the next Stage.
const RETURN_HEALTH: f32 = 0.4;

/// Take the whole group to the next Stage, this frame.
#[derive(Message)]
pub struct LeaveStage;

/// A Stage begins, also the first of a Run. What was in the last one is already gone, and
/// [`Run::stage`] has the new number.
#[derive(Message)]
pub struct StageStarted;

/// When Stages change: after the input and before anything moves, so that nothing that is
/// still going on in the old Stage ends up in the new one.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StageChange;

fn start_first_stage(mut started: MessageWriter<StageStarted>) {
    started.write(StageStarted);
}

pub fn move_on(
    mut commands: Commands,
    mut leave: MessageReader<LeaveStage>,
    mut started: MessageWriter<StageStarted>,
    mut run: ResMut<Run>,
    mut players: Query<
        (
            Entity,
            &mut Velocity,
            &mut Skating,
            &mut Look,
            &Health,
            Has<Downed>,
        ),
        With<Player>,
    >,
    left_behind: Query<
        Entity,
        Or<(
            With<PartOfStage>,
            With<Enemy>,
            With<Pickup>,
            With<Shot>,
            With<Blast>,
            With<Arc>,
        )>,
    >,
) {
    // However many ask at once, it is one Stage further.
    if leave.read().count() == 0 {
        return;
    }
    for entity in &left_behind {
        // It may already have gone along with its parent.
        commands.entity(entity).try_despawn();
    }
    for (index, player) in players.iter_mut().enumerate() {
        let (entity, mut velocity, mut skating, mut look, health, downed) = player;
        if downed {
            get_up(&mut commands.entity(entity), RETURN_HEALTH * health.max);
        }
        // Getting up happens when the commands are applied, and moves them off their side. So
        // they are placed by a command too, after it.
        let place = Transform::from_translation(start(index));
        commands.entity(entity).insert(place);
        velocity.0 = Vec3::ZERO;
        *skating = Skating::default();
        *look = Look::default();
    }
    run.next_stage();
    started.write(StageStarted);
}

pub fn plugin(app: &mut App) {
    app.add_message::<LeaveStage>()
        .add_message::<StageStarted>()
        .configure_sets(
            Update,
            StageChange
                .after(Step::Input)
                .before(Step::Move)
                .run_if(in_state(Screen::Playing)),
        )
        .add_systems(OnEnter(GameState::Playing), start_first_stage)
        .add_systems(Update, move_on.in_set(StageChange));
}

#[cfg(test)]
mod tests {
    use bevy::{gizmos::AppGizmoBuilder, state::app::StatesPlugin};

    use super::*;
    use crate::{
        combat::{self, KillCount, Revival},
        flow::{part_of_run, part_of_stage},
        ground::testing,
        items::{Inventory, Item},
        player::Intent,
        playground::START,
        rng::Rng,
        toon::ToonMaterial,
    };

    #[derive(Resource, Default)]
    struct Started(u32);

    fn app() -> App {
        let mut app = App::new();
        let mut run = Run::default();
        (run.seconds, run.stage) = (321.0, 1);
        app.insert_resource(run)
            .init_resource::<Started>()
            .add_message::<LeaveStage>()
            .add_message::<StageStarted>()
            .add_systems(
                Update,
                (
                    move_on,
                    |mut started: MessageReader<StageStarted>, mut count: ResMut<Started>| {
                        count.0 += started.read().count() as u32;
                    },
                )
                    .chain(),
            );
        app
    }

    #[test]
    fn everyone_goes_along_with_their_items_and_health() {
        let mut app = app();
        let mut inventory = Inventory::default();
        (0..3).for_each(|_| inventory.add(Item::ChainSpark));
        let mut join = |at: Vec3, health: f32| {
            let state = (
                Transform::from_translation(at),
                Velocity(Vec3::X * 20.0),
                Health {
                    current: health,
                    max: 100.0,
                },
                inventory.clone(),
                KillCount(7),
            );
            app.world_mut().spawn((Player, state)).id()
        };
        let players = [
            join(Vec3::new(30.0, 0.0, 30.0), 62.0),
            join(Vec3::new(-44.0, 3.0, -44.0), 5.0),
            join(Vec3::new(10.0, 0.0, 0.0) + Downed::LIFT, 0.0),
        ];
        let mut fallen = app.world_mut().entity_mut(players[2]);
        fallen.insert(Downed);
        let mut place = fallen.get_mut::<Transform>().unwrap();
        place.rotate_local_z(1.45);
        app.world_mut().write_message(LeaveStage);
        app.update();

        let world = app.world();
        let mut places = Vec::new();
        for (player, health) in players.into_iter().zip([62.0, 5.0, 40.0]) {
            let player = world.entity(player);
            assert_eq!(player.get::<Health>().unwrap().current, health);
            let inventory = player.get::<Inventory>().unwrap();
            assert_eq!(inventory.count(Item::ChainSpark), 3);
            assert_eq!(player.get::<KillCount>().unwrap().0, 7);
            assert!(!player.contains::<Downed>());
            assert_eq!(player.get::<Velocity>().unwrap().0, Vec3::ZERO);
            let place = player.get::<Transform>().unwrap();
            assert_eq!(place.rotation, Quat::IDENTITY, "standing up");
            places.push(place.translation);
        }
        places.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(places, [0, 1, 2].map(start));
        assert_eq!(places[0], START);
    }

    #[test]
    fn the_next_stage_starts_empty_and_the_clock_runs_on() {
        let mut app = app();
        let world = app.world_mut();
        let old = [
            world.spawn(Enemy::dummy()).id(),
            world.spawn(Pickup(Item::QuickTrigger)).id(),
            world.spawn(part_of_stage()).id(),
            world.spawn((part_of_stage(), Enemy::dummy())).id(),
        ];
        let other = world.spawn_empty().id();
        app.update();
        assert!(
            old.iter()
                .all(|&entity| app.world().entities().contains(entity))
        );

        // Two people pressing at once don't skip a Stage.
        app.world_mut().write_message(LeaveStage);
        app.world_mut().write_message(LeaveStage);
        (0..3).for_each(|_| app.update());
        let world = app.world();
        assert!(!old.iter().any(|&entity| world.entities().contains(entity)));
        assert!(world.entities().contains(other));
        let run = world.resource::<Run>();
        assert_eq!((run.stage, run.seconds), (2, 321.0));
        assert_eq!(world.resource::<Started>().0, 1);
    }

    #[test]
    fn returning_at_the_next_stage_ends_the_revive_too() {
        let mut app = app();
        let player = app.world_mut().spawn((Player, Downed)).id();
        assert!(app.world().get::<Revival>(player).is_some());
        app.world_mut().write_message(LeaveStage);
        app.update();
        let player = app.world().entity(player);
        assert!(!player.contains::<Downed>());
        assert!(
            !player.contains::<Revival>(),
            "or the HUD still says Downed!"
        );
        assert_eq!(player.get::<Transform>().unwrap().translation, start(0));
    }

    #[test]
    fn a_bomb_goes_with_its_slime_at_the_next_stage() {
        let mut app = app();
        let world = app.world_mut();
        let slime = world.spawn(Enemy::dummy()).id();
        let bomb = world.spawn((ChildOf(slime), part_of_run())).id();
        let part = world.spawn(ChildOf(bomb)).id();
        world.write_message(LeaveStage);
        app.update();
        for entity in [slime, bomb, part] {
            assert!(!app.world().entities().contains(entity));
        }
    }

    #[test]
    fn no_shot_explosion_or_spark_reaches_the_next_stage() {
        let mut app = testing::app(60.0, []);
        StatesPlugin.build(&mut app);
        app.insert_state(GameState::Playing)
            .init_asset::<ToonMaterial>()
            .init_asset::<GizmoAsset>()
            .init_gizmo_group::<DefaultGizmoConfigGroup>()
            .insert_resource(Rng::new(1))
            .init_resource::<Run>()
            .add_message::<LeaveStage>()
            .add_message::<StageStarted>()
            .configure_sets(Update, (Step::Attack, Step::Damage, Step::Present).chain())
            .add_systems(Update, move_on.before(Step::Attack));
        combat::plugin(&mut app);

        // Shooting fast at one that dies at once, which explodes and sparks to the other.
        let mut inventory = Inventory::default();
        for item in [Item::VolatileHeart, Item::ChainSpark, Item::QuickTrigger] {
            (0..20).for_each(|_| inventory.add(item));
        }
        let world = app.world_mut();
        let look = Look {
            pitch: 0.0,
            eye: Vec3::Y * crate::enemy::RADIUS,
            ..default()
        };
        let fire = Intent {
            fire: true,
            ..default()
        };
        let player = world.spawn((Player, look, fire, inventory)).id();
        for (x, health) in [(0.0, 1.0), (2.0, 1e6)] {
            let mut enemy = Enemy::dummy();
            enemy.body = world.spawn_empty().id();
            world.spawn((
                enemy,
                Health::full(health),
                Transform::from_xyz(x, 0.0, -12.0),
            ));
        }

        let in_the_air = |app: &mut App| {
            let world = app.world_mut();
            [
                world.query::<&Shot>().iter(world).count(),
                world.query::<&Blast>().iter(world).count(),
                world.query::<&Arc>().iter(world).count(),
            ]
        };
        let all_at_once = (0..60).any(|_| {
            app.update();
            !in_the_air(&mut app).contains(&0)
        });
        assert!(all_at_once, "{:?}", in_the_air(&mut app));

        let world = app.world_mut();
        world.get_mut::<Intent>(player).unwrap().fire = false;
        world.write_message(LeaveStage);
        app.update();
        assert_eq!(in_the_air(&mut app), [0; 3]);
    }
}
