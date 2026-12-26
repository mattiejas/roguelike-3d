//! The Teleporter: the way to the next Stage. Someone switches it on, it charges while players
//! are in its Zone, and then anyone can take the whole group along.

use std::f32::consts::{FRAC_PI_2, TAU};

use avian3d::prelude::Collider;
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    GameState, Step,
    combat::Downed,
    demo::Options,
    flow::part_of_stage,
    ground::Ground,
    player::{Intent, Player},
    playground::{HALF_SIZE, START},
    rng::Rng,
    stage::{LeaveStage, StageChange, StageStarted, move_on},
    theme::{BLUE, GREEN, ORANGE, PINK, YELLOW},
    toon::{ToonMaterial, glowing, toon},
};

/// How far the Zone reaches, whatever the height.
const ZONE: f32 = 18.0;
/// Seconds to charge with every living player in the Zone.
const CHARGE_TIME: f32 = 60.0;
/// How close you have to be to use it.
const REACH: f32 = 5.0;

/// How far it stays from where players start, and from where it was in the last Stage.
const AWAY_FROM_START: f32 = 25.0;
const AWAY_FROM_LAST: f32 = 25.0;
/// How far it stays from the outer walls, so that they don't cut off most of the Zone.
const FROM_EDGE: f32 = 8.0;
/// The level floor it needs around it.
const ROOM: f32 = 3.0;
/// How much higher or lower than the start it can be. Every Character has to get there.
const CLIMB: f32 = 3.0;
/// Where it always is in the scripted modes: out of view in their screenshots.
const SCRIPTED_SPOT: Vec3 = Vec3::new(38.0, 0.0, 40.0);

#[derive(Component, Default)]
pub struct Teleporter {
    pub charge: Charge,
    /// How many living players are in the Zone.
    pub inside: usize,
    /// How many there are in all.
    pub living: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Charge {
    #[default]
    Off,
    /// From 0 to 1.
    Charging(f32),
    Full,
}

/// Whether the group can go to the next Stage. A Boss that has to die first belongs in here.
pub fn may_group_leave(teleporters: Query<&Teleporter>) -> bool {
    teleporters
        .iter()
        .any(|teleporter| teleporter.charge == Charge::Full)
}

/// Whether enemies keep coming: until the group can leave.
pub fn may_enemies_appear(teleporters: Query<&Teleporter>) -> bool {
    !may_group_leave(teleporters)
}

/// Whether someone at `player` can use the Teleporter at `teleporter`.
pub fn in_reach(player: Vec3, teleporter: Vec3) -> bool {
    player.distance(teleporter) < REACH
}

/// Jumping and riding a wall count too, so only the horizontal distance matters.
fn in_zone(player: Vec3, teleporter: Vec3) -> bool {
    player.xz().distance(teleporter.xz()) < ZONE
}

/// Where the Teleporter goes: level floor, away from the start and from the `last` spot.
fn find_spot(ground: &Ground, rng: &mut Rng, last: Option<Vec3>) -> Vec3 {
    const SKY: f32 = 30.0;
    let limit = HALF_SIZE - FROM_EDGE;
    let home = START.with_y(ground.floor_below(START));
    let pad = Collider::cylinder(ROOM, 1.0);
    let fits = |spot: Vec3| {
        let level = |floor: f32| (floor - spot.y).abs() < 0.1;
        // Nothing sticks out of the floor, and nowhere does it drop.
        let landed = ground.touch(&pad, spot.with_y(SKY), Vec3::NEG_Y, 2.0 * SKY);
        let top = landed.is_some_and(|touch| level(SKY - 0.5 - touch.distance));
        let edge = (0..8).all(|step| {
            let around = Quat::from_rotation_y(TAU * step as f32 / 8.0) * Vec3::X * ROOM;
            level(ground.floor_below((spot + around).with_y(SKY)))
        });
        top && edge
    };
    (0..500)
        .map(|_| Vec3::new(rng.range(-limit, limit), SKY, rng.range(-limit, limit)))
        .filter(|spot| spot.xz().distance(home.xz()) > AWAY_FROM_START)
        .filter(|spot| last.is_none_or(|last| spot.xz().distance(last.xz()) > AWAY_FROM_LAST))
        .map(|spot| spot.with_y(ground.floor_below(spot)))
        .find(|&spot| (spot.y - home.y).abs() < CLIMB && fits(spot))
        // Only when nearly the whole Stage is unsuitable.
        .unwrap_or(SCRIPTED_SPOT)
}

fn place(
    mut commands: Commands,
    mut started: MessageReader<StageStarted>,
    mut last: Local<Option<Vec3>>,
    mut rng: ResMut<Rng>,
    options: Res<Options>,
    ground: Ground,
) {
    if started.read().count() == 0 {
        return;
    }
    let spot = match options.scripted() {
        true => SCRIPTED_SPOT,
        false => find_spot(&ground, &mut rng, *last),
    };
    *last = Some(spot);
    commands.spawn((
        Teleporter::default(),
        part_of_stage(),
        Transform::from_translation(spot),
        Visibility::default(),
    ));
}

/// Switch it on, or once the group can leave, take everyone along.
fn operate(
    players: Query<(&Transform, &Intent), (With<Player>, Without<Downed>)>,
    mut teleporters: ParamSet<(Query<&Teleporter>, Query<(&Transform, &mut Teleporter)>)>,
    mut leave: MessageWriter<LeaveStage>,
) {
    let may_leave = may_group_leave(teleporters.p0());
    for (place, mut teleporter) in &mut teleporters.p1() {
        let used = players
            .iter()
            .any(|(at, intent)| intent.interact && in_reach(at.translation, place.translation));
        if !used {
            continue;
        }
        if teleporter.charge == Charge::Off {
            teleporter.charge = Charge::Charging(0.0);
        } else if may_leave {
            leave.write(LeaveStage);
        }
    }
}

/// Everyone in the Zone is full speed, half of them half speed, and nobody a pause.
fn fill(
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<Downed>)>,
    mut teleporters: Query<(&Transform, &mut Teleporter)>,
) {
    for (place, mut teleporter) in &mut teleporters {
        let inside = |at: &&Transform| in_zone(at.translation, place.translation);
        teleporter.inside = players.iter().filter(inside).count();
        teleporter.living = players.iter().len();
        if let Charge::Charging(charge) = teleporter.charge
            && teleporter.living > 0
        {
            let share = teleporter.inside as f32 / teleporter.living as f32;
            let charge = charge + share * time.delta_secs() / CHARGE_TIME;
            teleporter.charge = match charge < 1.0 {
                true => Charge::Charging(charge),
                false => Charge::Full,
            };
        }
    }
}

/// How many lamps there are around the hoop. They light up one by one with the charge.
const LAMPS: usize = 12;
const HOOP: f32 = 2.2;

#[derive(Resource)]
struct Looks {
    pad: Handle<Mesh>,
    hoop: Handle<Mesh>,
    lamp: Handle<Mesh>,
    curtain: Handle<Mesh>,
    beam: Handle<Mesh>,
    stone: Handle<ToonMaterial>,
    paint: Handle<ToonMaterial>,
    dark: Handle<ToonMaterial>,
    lit: Handle<ToonMaterial>,
    ready: Handle<ToonMaterial>,
    charging: Handle<StandardMaterial>,
    paused: Handle<StandardMaterial>,
    open: Handle<StandardMaterial>,
}

/// An upright tube without ends, given how solid it is at each height from the bottom up.
fn tube(radius: f32, rows: &[(f32, f32)]) -> Mesh {
    const SIDES: u32 = 96;
    let (mut positions, mut colors, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
    for (row, &(height, alpha)) in (0..).zip(rows) {
        for side in 0..=SIDES {
            let (sin, cos) = (TAU * side as f32 / SIDES as f32).sin_cos();
            positions.push([cos * radius, height, sin * radius]);
            colors.push([1.0, 1.0, 1.0, alpha]);
            if row > 0 && side > 0 {
                let above = row * (SIDES + 1) + side;
                let below = above - (SIDES + 1);
                triangles.extend([below - 1, below, above, below - 1, above, above - 1]);
            }
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(triangles))
}

impl FromWorld for Looks {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut mesh = |mesh: Mesh| meshes.add(mesh);
        let pad = mesh(Cylinder::new(ROOM, 0.12).mesh().resolution(48).into());
        let hoop = Torus {
            minor_radius: 0.17,
            major_radius: HOOP,
        };
        let hoop = mesh(hoop.mesh().minor_resolution(12).major_resolution(48).into());
        let lamp = mesh(Sphere::new(0.27).mesh().ico(3).unwrap());
        // It reaches below the floor too, for where the ground around it is lower.
        let rows = [(-CLIMB, 0.75), (0.35, 0.75), (0.36, 0.38), (6.0, 0.0)];
        let curtain = mesh(tube(ZONE, &rows));
        let beam = mesh(tube(0.7, &[(0.0, 0.65), (70.0, 0.15)]));

        let mut toons = world.resource_mut::<Assets<ToonMaterial>>();
        let stone = toons.add(toon(Color::srgb(0.36, 0.30, 0.52)));
        let paint = toons.add(toon(PINK));
        let dark = toons.add(toon(Color::srgb(0.20, 0.16, 0.30)));
        let lit = toons.add(glowing(YELLOW, 0.6));
        let ready = toons.add(glowing(GREEN, 0.6));

        let mut lights = world.resource_mut::<Assets<StandardMaterial>>();
        let mut light = |color: Color| {
            lights.add(StandardMaterial {
                base_color: color,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            })
        };
        Self {
            pad,
            hoop,
            lamp,
            curtain,
            beam,
            stone,
            paint,
            dark,
            lit,
            ready,
            charging: light(BLUE),
            paused: light(ORANGE),
            open: light(GREEN),
        }
    }
}

/// Turns while the Teleporter is on.
#[derive(Component)]
struct Hoop;

/// Lit once the charge has reached this share.
#[derive(Component)]
struct Lamp(f32);

/// The light around the edge of the Zone, while being there matters.
#[derive(Component)]
struct Curtain;

/// Shows from anywhere where the Teleporter is, but only once it is on.
#[derive(Component)]
struct Beam;

/// Give a new Teleporter its looks.
fn dress(
    mut commands: Commands,
    looks: Res<Looks>,
    new: Query<Entity, (With<Teleporter>, Added<Teleporter>)>,
) {
    for teleporter in &new {
        let light = |mesh: &Handle<Mesh>| {
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(looks.charging.clone()),
                NotShadowCaster,
                Visibility::Hidden,
            )
        };
        commands.entity(teleporter).with_children(|parts| {
            parts.spawn((
                Mesh3d(looks.pad.clone()),
                MeshMaterial3d(looks.stone.clone()),
            ));
            parts.spawn((Curtain, light(&looks.curtain)));
            parts.spawn((Beam, light(&looks.beam)));
            let middle = Transform::from_xyz(0.0, HOOP + 0.2, 0.0);
            let mut hoop = parts.spawn((Hoop, middle, Visibility::default()));
            hoop.insert(children![(
                Mesh3d(looks.hoop.clone()),
                MeshMaterial3d(looks.paint.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            )])
            .with_children(|hoop| {
                for index in 0..LAMPS {
                    // Clockwise from the top.
                    let (x, y) = (TAU * index as f32 / LAMPS as f32).sin_cos();
                    hoop.spawn((
                        Lamp((index + 1) as f32 / LAMPS as f32),
                        Mesh3d(looks.lamp.clone()),
                        MeshMaterial3d(looks.dark.clone()),
                        Transform::from_xyz(x * HOOP, y * HOOP, 0.0),
                    ));
                }
            });
        });
    }
}

type Light<'a> = (&'a mut MeshMaterial3d<StandardMaterial>, &'a mut Visibility);

fn glow(
    time: Res<Time>,
    looks: Res<Looks>,
    teleporter: Single<&Teleporter>,
    mut hoop: Single<&mut Transform, With<Hoop>>,
    mut lamps: Query<(&Lamp, &mut MeshMaterial3d<ToonMaterial>)>,
    curtain: Single<Light, (With<Curtain>, Without<Beam>)>,
    beam: Single<Light, (With<Beam>, Without<Curtain>)>,
) {
    let paused = teleporter.inside == 0;
    let (charge, light, lamp, turning) = match teleporter.charge {
        Charge::Off => (0.0, &looks.paused, &looks.lit, 0.0),
        Charge::Charging(charge) if paused => (charge, &looks.paused, &looks.lit, 0.0),
        Charge::Charging(charge) => (charge, &looks.charging, &looks.lit, 0.8),
        Charge::Full => (1.0, &looks.open, &looks.ready, 2.4),
    };
    hoop.rotate_y(turning * time.delta_secs());
    for (at, mut material) in &mut lamps {
        let wanted = if charge >= at.0 { lamp } else { &looks.dark };
        material.set_if_neq(MeshMaterial3d(wanted.clone()));
    }
    let on = teleporter.charge != Charge::Off;
    let charging = matches!(teleporter.charge, Charge::Charging(_));
    for ((mut material, mut visibility), shown) in
        [(curtain.into_inner(), charging), (beam.into_inner(), on)]
    {
        material.set_if_neq(MeshMaterial3d(light.clone()));
        visibility.set_if_neq(match shown {
            true => Visibility::Inherited,
            false => Visibility::Hidden,
        });
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Looks>().add_systems(
        Update,
        (
            (operate.before(move_on), place.after(move_on)).in_set(StageChange),
            // After everyone has moved.
            fill.in_set(Step::Attack),
            (dress, glow)
                .chain()
                .in_set(Step::Present)
                .run_if(in_state(GameState::Playing)),
        ),
    );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};

    use super::*;
    use crate::{
        enemy::{Run, keep_time},
        ground::testing,
        playground,
    };

    const HERE: Vec3 = Vec3::new(20.0, 0.0, -10.0);
    const STEP: f32 = 0.05;

    /// How often enemies got to appear.
    #[derive(Resource, Default)]
    struct Appeared(u32);

    /// A Teleporter that is already on, with a player at each of these places from it.
    fn group<const N: usize>(places: [Vec3; N]) -> (App, [Entity; N]) {
        let mut app = App::new();
        let step = Duration::from_secs_f32(STEP);
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .init_resource::<Run>()
            .init_resource::<Appeared>()
            .add_message::<LeaveStage>()
            .add_systems(
                Update,
                (
                    operate,
                    fill,
                    keep_time,
                    (|mut appeared: ResMut<Appeared>| appeared.0 += 1).run_if(may_enemies_appear),
                )
                    .chain(),
            );
        // The first frame takes no time.
        app.update();
        let world = app.world_mut();
        let teleporter = Teleporter {
            charge: Charge::Charging(0.0),
            ..default()
        };
        world.spawn((teleporter, Transform::from_translation(HERE)));
        let join = |at: Vec3| {
            let place = Transform::from_translation(HERE + at);
            world.spawn((Player, place)).id()
        };
        let players = places.map(join);
        (app, players)
    }

    fn set(app: &mut App, charge: Charge) {
        let world = app.world_mut();
        let mut teleporters = world.query::<&mut Teleporter>();
        teleporters.single_mut(world).unwrap().charge = charge;
    }

    fn charge(app: &mut App) -> Charge {
        let world = app.world_mut();
        world.query::<&Teleporter>().single(world).unwrap().charge
    }

    fn wait(app: &mut App, seconds: f32) {
        (0..(seconds / STEP).round() as usize).for_each(|_| app.update());
    }

    /// The seconds until it is charged.
    fn time_to_charge(app: &mut App) -> f32 {
        let frames = (0..10_000).take_while(|_| {
            app.update();
            charge(app) != Charge::Full
        });
        frames.count() as f32 * STEP
    }

    const INSIDE: Vec3 = Vec3::new(10.0, 0.0, 10.0);
    const OUTSIDE: Vec3 = Vec3::new(ZONE, 0.0, 1.0);

    #[test]
    fn it_charges_in_proportion_to_the_living_players_in_the_zone() {
        let takes = |seconds: f32, mut app: App| {
            let took = time_to_charge(&mut app);
            assert!((took - seconds).abs() < 0.5, "{took} instead of {seconds}");
        };
        takes(CHARGE_TIME, group([INSIDE]).0);
        takes(CHARGE_TIME, group([INSIDE, Vec3::Y * 9.0]).0);
        let two_of_four = [INSIDE, OUTSIDE, -INSIDE, -OUTSIDE];
        takes(2.0 * CHARGE_TIME, group(two_of_four).0);

        // Someone Downed counts neither in the Zone nor out of it.
        let (mut app, [_, _, downed]) = group([INSIDE, OUTSIDE, INSIDE]);
        app.world_mut().entity_mut(downed).insert(Downed);
        takes(2.0 * CHARGE_TIME, app);
    }

    #[test]
    fn charging_pauses_when_nobody_is_inside() {
        let (mut app, [you, downed]) = group([OUTSIDE, INSIDE]);
        app.world_mut().entity_mut(downed).insert(Downed);
        set(&mut app, Charge::Charging(0.4));
        wait(&mut app, 10.0);
        assert_eq!(charge(&mut app), Charge::Charging(0.4));

        let mut place = app.world_mut().get_mut::<Transform>(you).unwrap();
        place.translation = HERE + INSIDE;
        wait(&mut app, 1.0);
        assert!(matches!(charge(&mut app), Charge::Charging(now) if now > 0.41));
    }

    #[test]
    fn once_charged_enemies_stop_appearing_but_the_clock_runs_on() {
        let (mut app, _) = group([INSIDE]);
        let so_far = |app: &App| {
            let world = app.world();
            (
                world.resource::<Appeared>().0,
                world.resource::<Run>().seconds,
            )
        };
        let before = so_far(&app);
        wait(&mut app, 1.0);
        let charging = so_far(&app);
        assert!(charging.0 > before.0 && charging.1 > before.1);

        set(&mut app, Charge::Full);
        wait(&mut app, 5.0);
        let charged = so_far(&app);
        assert_eq!(charged.0, charging.0);
        assert!((charged.1 - charging.1 - 5.0).abs() < 0.01);
    }

    /// Press the key, and tell whether that takes the group along.
    fn press(app: &mut App, player: Entity) -> bool {
        let interact = |app: &mut App, pressed: bool| {
            let mut intent = app.world_mut().get_mut::<Intent>(player).unwrap();
            intent.interact = pressed;
        };
        app.world_mut()
            .resource_mut::<Messages<LeaveStage>>()
            .clear();
        interact(app, true);
        app.update();
        interact(app, false);
        !app.world().resource::<Messages<LeaveStage>>().is_empty()
    }

    #[test]
    fn anyone_near_can_switch_it_on_and_later_leave_with_it() {
        let near = Vec3::X * (REACH - 1.0);
        let (mut app, [far, close, downed]) = group([INSIDE, near, near]);
        app.world_mut().entity_mut(downed).insert(Downed);
        set(&mut app, Charge::Off);
        wait(&mut app, 1.0);
        for player in [far, downed] {
            assert!(!press(&mut app, player));
            assert_eq!(charge(&mut app), Charge::Off, "too far, or Downed");
        }
        assert!(!press(&mut app, close));
        assert!(matches!(charge(&mut app), Charge::Charging(_)));
        assert!(!press(&mut app, close), "not charged yet");

        set(&mut app, Charge::Full);
        assert!(!press(&mut app, far) && !press(&mut app, downed));
        assert!(press(&mut app, close));
    }

    #[test]
    fn each_stage_has_it_somewhere_else_on_level_floor() {
        let spots = testing::app(60.0, playground::colliders())
            .world_mut()
            .run_system_once(|ground: Ground| {
                let mut rng = Rng::new(7);
                let mut last = None;
                let mut spots = Vec::new();
                for _ in 0..60 {
                    let spot = find_spot(&ground, &mut rng, last);
                    spots.push(spot);
                    last = Some(spot);
                }
                spots.push(SCRIPTED_SPOT);
                // How far the floor around each is from level, at worst.
                let unevenness = |spot: Vec3| {
                    let around = (0..96).map(|index| {
                        let turn = Quat::from_rotation_y(TAU * index as f32 / 32.0);
                        let out = (ROOM - 0.1) * (index % 3 + 1) as f32 / 3.0;
                        let at = spot + turn * Vec3::X * out;
                        (ground.floor_below(at.with_y(30.0)) - spot.y).abs()
                    });
                    around.fold(0.0, f32::max)
                };
                spots
                    .into_iter()
                    .map(|spot| (spot, unevenness(spot)))
                    .collect::<Vec<_>>()
            })
            .unwrap();
        for (spot, unevenness) in &spots {
            assert!(*unevenness < 0.1, "{unevenness} off level at {spot}");
            assert!(spot.y < CLIMB, "out of reach at {spot}");
            assert!(spot.distance(START) > AWAY_FROM_START);
            assert!(spot.xz().abs().max_element() < HALF_SIZE - ROOM);
        }
        let (random, _) = spots.split_at(60);
        for pair in random.windows(2) {
            assert!(pair[0].0.distance(pair[1].0) > AWAY_FROM_LAST);
        }
        assert!(random.iter().all(|(spot, _)| *spot != SCRIPTED_SPOT));
    }

    #[test]
    fn a_new_stage_gets_one_teleporter() {
        let mut run = Run::default();
        run.stage = 1;
        let mut app = testing::app(60.0, playground::colliders());
        app.insert_resource(Rng::new(3))
            .insert_resource(run)
            .init_resource::<Options>()
            .add_message::<LeaveStage>()
            .add_message::<StageStarted>()
            .add_systems(Update, (operate, move_on, place).chain());
        app.world_mut().write_message(StageStarted);
        app.update();
        let find = |app: &mut App| {
            let world = app.world_mut();
            let mut all = world.query::<(&Transform, &mut Teleporter)>();
            let (place, mut teleporter) = all.single_mut(world).expect("exactly one");
            let was = std::mem::replace(&mut teleporter.charge, Charge::Full);
            (place.translation, was)
        };
        let (first, charge) = find(&mut app);
        assert_eq!(charge, Charge::Off);

        let intent = Intent {
            interact: true,
            ..default()
        };
        let place = Transform::from_translation(first);
        app.world_mut().spawn((Player, intent, place));
        app.update();
        let (second, charge) = find(&mut app);
        assert_eq!(charge, Charge::Off);
        assert!(second.distance(first) > AWAY_FROM_LAST);
        assert_eq!(app.world().resource::<Run>().stage, 2);
    }
}
