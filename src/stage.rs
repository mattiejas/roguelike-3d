//! From one Stage to the next. The Run goes on: its clock, and everyone's Items, health and
//! kills stay as they are.
//!
//! To add something to a Stage, spawn it with [`crate::flow::part_of_stage`] when
//! [`StageStarted`] arrives.

use bevy::prelude::*;

use crate::{
    GameState, Step,
    combat::{Arc, Blast, Downed, Health, Shot},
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
            &mut Transform,
            &mut Velocity,
            &mut Skating,
            &mut Look,
            &mut Health,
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
        let (entity, mut place, mut velocity, mut skating, mut look, mut health, downed) = player;
        if downed {
            get_up(&mut commands, entity, &mut place, &mut health);
        }
        place.translation = start(index);
        velocity.0 = Vec3::ZERO;
        *skating = Skating::default();
        *look = Look::default();
    }
    run.next_stage();
    started.write(StageStarted);
}

/// Stand someone up where they lie. Their health has to be above zero in the same frame, or
/// they are Downed again at once.
fn get_up(commands: &mut Commands, player: Entity, place: &mut Transform, health: &mut Health) {
    commands.entity(player).remove::<Downed>();
    place.translation -= Downed::LIFT;
    place.rotation = Quat::IDENTITY;
    health.current = health.max * RETURN_HEALTH;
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
    use super::*;
    use crate::{
        combat::KillCount,
        flow::part_of_stage,
        items::{Inventory, Item},
        playground::START,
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
}
