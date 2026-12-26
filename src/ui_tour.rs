//! A self-running mode for looking at the interface:
//!
//! `cargo run -- --ui shots` shows each screen and HUD situation in turn, saves a screenshot
//! of each into `shots`, and exits. To check something new, add a line to [`SCENES`].

use std::f32::consts::FRAC_PI_2;

use bevy::{
    ecs::system::RunSystemOnce,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};

use crate::{
    combat::{Bomb, Downed, Health, Hit, KillCount, Revival},
    demo::Options,
    enemy::{self, Enemy, EnemyLooks, Run, Waves},
    flow::{Flow, Go, part_of_run},
    items::{Inventory, Item, Pickup},
    menu,
    player::{Intent, LocalPlayer, Look, Player, Velocity},
    rng::Rng,
    settings::{Setting, Settings},
    teleporter::{Charge, Teleporter},
};

/// Long enough for shaders and images to load.
const START_AT: f32 = 3.0;

struct Scene {
    /// What to call the screenshot. Without a name, there is none.
    name: &'static str,
    /// Runs once when the scene starts.
    set_up: fn(&mut World),
    /// How long to wait for the screenshot.
    seconds: f32,
    /// Runs every frame. After those seconds, the screenshot waits until this says yes.
    ready: fn(&mut World) -> bool,
}

const fn scene(name: &'static str, set_up: fn(&mut World), seconds: f32) -> Scene {
    Scene {
        name,
        set_up,
        seconds,
        ready: |_| true,
    }
}

impl Scene {
    const fn when(self, ready: fn(&mut World) -> bool) -> Self {
        Self { ready, ..self }
    }
}

/// If a scene still isn't ready by then, take the screenshot as it is.
const GIVE_UP_AFTER: f32 = 10.0;

const SCENES: &[Scene] = &[
    scene("title", |_| {}, 1.0),
    scene(
        "title-other-choice",
        |world| press(world, KeyCode::ArrowDown),
        0.4,
    ),
    scene("title-settings", |world| press(world, KeyCode::Enter), 0.8),
    scene("settings-changed", change_settings, 0.8),
    scene(
        "settings-back",
        |world| press(world, KeyCode::ArrowDown),
        0.4,
    ),
    scene("", start_with_defaults, 0.3),
    scene("hud-calm", play_calmly, 0.8),
    scene("", start_slimes, 0.3),
    scene("hud-fast", play_fast, 0.8).when(|world| skate(world, 15.0)),
    scene("", start_run, 0.3),
    scene("hud-pickup", pick_up, 0.8).when(|world| skate(world, 9.0)),
    scene("hud-flat-out", play_late, 0.7).when(|world| skate(world, 31.0)),
    scene("hud-large", |world| resize(world, 130.0), 0.5).when(|world| skate(world, 31.0)),
    scene("hud-small", |world| resize(world, 80.0), 0.5).when(|world| skate(world, 15.0)),
    scene("hud-hurt", |world| set_health(world, 24.0), 0.05),
    scene("hud-warning", get_surrounded, 0.5).when(hit_and_warned),
    scene("pause", |world| go(world, Go::Pause), 0.8),
    scene(
        "pause-other-choice",
        |world| press(world, KeyCode::KeyW),
        0.4,
    ),
    scene("pause-settings", |world| go(world, Go::Settings), 0.8),
    scene("", start_run, 0.3),
    scene("death", die, 1.0),
    scene(
        "death-other-choice",
        |world| press(world, KeyCode::KeyS),
        0.4,
    ),
    scene("", start_run, 0.3),
    scene("death-empty-handed", |world| set_health(world, 0.0), 1.0),
    scene("", start_run, 0.3),
    scene("death-late", die_late, 1.0),
    // With a friend, until the last one.
    scene("", start_with_a_friend, 0.3),
    scene("friend-downed", down_friend, 0.8),
    scene("friend-to-the-side", |world| turn(world, 1.9), 0.5),
    scene("friend-behind", |world| turn(world, 2.9), 0.5),
    scene("reviving", go_to_friend, 0.5).when(halfway),
    scene("", |_| {}, 0.0).when(everyone_stands),
    scene("friend-up", |_| {}, 0.4),
    scene("downed", go_down_alone, 0.8),
    scene("downed-reviving", go_to_friend, 0.5).when(halfway),
    scene("", |_| {}, 0.0).when(everyone_stands),
    scene("back-up", |_| {}, 0.4),
    scene("", |world| set_idle(world, 0), 0.0),
    scene("", start_run, 0.3),
    scene("items-on-the-ground", look_at_items, 0.8),
    scene("items-sticky-bomb", take_sticky_bomb, 0.8),
    scene("items-bombs", stick_bombs, 0.8).when(shoot_until_bombed),
    scene("", start_run, 0.3),
    scene(
        "teleporter-found",
        |world| visit_teleporter(world, 4.0),
        0.8,
    ),
    scene("", |world| interact(world, true), 0.1),
    scene("teleporter-charging", charge_with_friends, 0.8),
    scene("teleporter-paused", leave_the_zone, 0.8),
    scene("teleporter-charged", finish_charging, 0.8),
    scene("", |world| interact(world, true), 0.1),
    scene("next-stage", |world| interact(world, false), 0.8),
    scene("", start_with_a_friend, 0.3),
    scene("teleporter-friend-downed", down_friend_while_charging, 0.8),
    scene("", |world| set_idle(world, 0), 0.0),
    scene("", start_run, 0.3),
];

fn go(world: &mut World, to: Go) {
    let result = world.run_system_once(move |mut flow: Flow| flow.go(to));
    result.expect("the flow is always there");
}

/// Choose something in a menu, as with the real key.
fn press(world: &mut World, key: KeyCode) {
    world.resource_mut::<ButtonInput<KeyCode>>().press(key);
    let result = world.run_system_once(menu::use_keys);
    result.expect("the menus are always there");
    world.resource_mut::<ButtonInput<KeyCode>>().reset(key);
}

/// Every control away from its default, with the last row selected.
fn change_settings(world: &mut World) {
    for (key, times) in [
        (KeyCode::KeyD, 7),
        (KeyCode::KeyS, 1),
        (KeyCode::Space, 1),
        (KeyCode::KeyS, 1),
        (KeyCode::KeyA, 10),
        (KeyCode::KeyS, 1),
        (KeyCode::KeyA, 1),
        (KeyCode::KeyS, 1),
        (KeyCode::KeyD, 6),
        (KeyCode::KeyS, 2),
        (KeyCode::KeyA, 9),
        (KeyCode::KeyS, 1),
        (KeyCode::KeyA, 1),
    ] {
        (0..times).for_each(|_| press(world, key));
    }
}

fn set(world: &mut World, setting: Setting, value: f32) {
    world.resource_mut::<Settings>().set(setting, value);
}

/// Change something about the player on this computer.
fn with_player<C: Component<Mutability = bevy::ecs::component::Mutable>>(
    world: &mut World,
    change: impl FnOnce(&mut C),
) {
    let mut player = world.query_filtered::<&mut C, With<LocalPlayer>>();
    if let Ok(mut component) = player.single_mut(world) {
        change(&mut component);
    }
}

fn set_health(world: &mut World, health: f32) {
    with_player(world, |player: &mut Health| player.current = health);
}

fn resize(world: &mut World, percent: f32) {
    set(world, Setting::HudSize, percent);
    place(world, LANE);
}

fn set_run(world: &mut World, seconds: f32, kills: u32) {
    world.resource_mut::<Run>().seconds = seconds;
    with_player(world, |player: &mut KillCount| player.0 = kills);
}

fn give(world: &mut World, item: Item, copies: u32) {
    with_player(world, |inventory: &mut Inventory| {
        (0..copies).for_each(|_| inventory.add(item));
    });
}

fn start_run(world: &mut World) {
    go(world, Go::Play);
}

fn start_with_defaults(world: &mut World) {
    world.insert_resource(Settings::default());
    start_run(world);
}

/// So that the hint about it goes away. The first ones would take 3 seconds to come.
fn start_slimes(world: &mut World) {
    world.resource_mut::<Waves>().0 = true;
    start_run(world);
}

/// The start of the open lane between the walls.
const LANE: Vec3 = Vec3::new(9.0, 0.1, 38.0);

fn place(world: &mut World, at: Vec3) {
    with_player(world, |place: &mut Transform| place.translation = at);
}

/// Hold a speed, straight ahead.
fn skate(world: &mut World, speed: f32) -> bool {
    with_player(world, |velocity: &mut Velocity| {
        velocity.0 = Vec3::NEG_Z * speed;
    });
    true
}

fn play_calmly(world: &mut World) {
    set_run(world, 84.0, 6);
    give(world, Item::QuickTrigger, 1);
    give(world, Item::ChainSpark, 1);
}

/// The real way: by touching it.
fn pick_up(world: &mut World) {
    set_run(world, 372.0, 48);
    set_health(world, 39.5);
    give(world, Item::QuickTrigger, 3);
    give(world, Item::ChainSpark, 2);
    place(world, LANE);
    let mut pickups = world.query::<(&Pickup, &mut Transform)>();
    for (pickup, mut transform) in pickups.iter_mut(world) {
        if pickup.0 == Item::VolatileHeart {
            transform.translation = LANE + Vec3::Y;
        }
    }
}

fn play_fast(world: &mut World) {
    world.resource_mut::<Waves>().0 = false;
    set_run(world, 277.0, 31);
    set_health(world, 70.5);
    give(world, Item::QuickTrigger, 3);
    give(world, Item::ChainSpark, 1);
    give(world, Item::VolatileHeart, 2);
    place(world, LANE);
}

/// The most that has to fit.
fn play_late(world: &mut World) {
    set_run(world, 2412.0, 1234);
    set_health(world, 100.0);
    give(world, Item::QuickTrigger, 9);
    give(world, Item::ChainSpark, 98);
    place(world, LANE);
}

/// With a wall behind you, the camera is too close to see who is next to you.
fn get_surrounded(world: &mut World) {
    set(world, Setting::HudSize, 100.0);
    set_run(world, 640.0, 112);
    set_health(world, 90.0);
    let here = Vec3::new(-6.0, 0.1, 46.0);
    place(world, here);
    skate(world, 0.0);
    with_player(world, |look: &mut Look| look.pitch = -0.1);
    let spawned = world.run_system_once(
        move |mut commands: Commands, looks: Res<EnemyLooks>, mut rng: ResMut<Rng>| {
            for (x, z) in [(-1.6, 0.4), (1.7, 0.5), (-1.4, 1.0), (0.4, -9.0)] {
                let spot = here + Vec3::new(x, 0.0, z);
                enemy::spawn(&mut commands, &looks, spot, 1e6, &mut rng);
            }
        },
    );
    spawned.expect("Slimes have their looks from the start");
}

/// Shoot at the nearest Slime in front until one of them winds up somewhere out of view.
fn hit_and_warned(world: &mut World) -> bool {
    with_player(world, |intent: &mut Intent| intent.fire = true);
    let hit = !world.resource::<Messages<Hit>>().is_empty();
    let mut player = world.query_filtered::<Entity, With<LocalPlayer>>();
    let Ok(you) = player.single(world) else {
        return false;
    };
    let mut slimes = world.query::<&Enemy>();
    let about_to_strike = |slime: &Enemy| slime.strikes_in(you).is_some_and(|left| left < 0.25);
    hit && slimes.iter(world).any(about_to_strike)
}

fn die(world: &mut World) {
    set_run(world, 372.0, 48);
    give(world, Item::QuickTrigger, 3);
    give(world, Item::ChainSpark, 2);
    give(world, Item::VolatileHeart, 1);
    set_health(world, 0.0);
}

/// The largest numbers that have to fit on the death screen.
fn die_late(world: &mut World) {
    play_late(world);
    give(world, Item::VolatileHeart, 1);
    set_health(world, 0.0);
}

fn set_idle(world: &mut World, players: usize) {
    world.resource_mut::<Options>().idle = players;
}

fn start_with_a_friend(world: &mut World) {
    set_idle(world, 1);
    start_run(world);
}

/// Change something about the player who isn't on this computer.
fn with_friend<C: Component<Mutability = bevy::ecs::component::Mutable>>(
    world: &mut World,
    change: impl FnOnce(&mut C),
) {
    let mut friend = world.query_filtered::<&mut C, (With<Player>, Without<LocalPlayer>)>();
    if let Ok(mut component) = friend.single_mut(world) {
        change(&mut component);
    }
}

/// Far away, but in view.
fn down_friend(world: &mut World) {
    place(world, LANE);
    with_friend(world, |place: &mut Transform| {
        place.translation = LANE + Vec3::new(-3.0, 0.0, -28.0);
    });
    with_friend(world, |friend: &mut Health| friend.current = 0.0);
}

fn turn(world: &mut World, yaw: f32) {
    with_player(world, |look: &mut Look| look.yaw = yaw);
}

/// Both at the start of the lane, whoever of them is Downed.
fn go_to_friend(world: &mut World) {
    turn(world, 0.0);
    with_player(world, |place: &mut Transform| {
        place.translation.x = LANE.x;
        place.translation.z = LANE.z;
    });
    with_friend(world, |place: &mut Transform| {
        place.translation.x = LANE.x + 2.0;
        place.translation.z = LANE.z - 2.0;
    });
}

fn go_down_alone(world: &mut World) {
    with_friend(world, |place: &mut Transform| {
        place.translation.z = LANE.z - 28.0;
    });
    set_health(world, 0.0);
}

fn halfway(world: &mut World) -> bool {
    let mut revivals = world.query::<&Revival>();
    revivals.iter(world).any(|revival| revival.progress() > 0.5)
}

fn everyone_stands(world: &mut World) -> bool {
    let mut downed = world.query::<&Downed>();
    downed.iter(world).next().is_none()
}

/// The ones every Run starts with, a Rare Item among them.
fn look_at_items(world: &mut World) {
    world.resource_mut::<Waves>().0 = false;
    set(world, Setting::HudSize, 100.0);
    set_run(world, 20.0, 0);
    let mut pickups = world.query_filtered::<&Transform, With<Pickup>>();
    let places: Vec<_> = pickups.iter(world).map(|at| at.translation).collect();
    let middle = places.iter().sum::<Vec3>() / places.len().max(1) as f32;
    place(world, middle + Vec3::new(0.0, -0.9, 4.0));
    with_player(world, |look: &mut Look| {
        (look.yaw, look.pitch) = (0.0, -0.05);
    });
}

/// Bring the pickup to the player, so that they touch it.
fn take_sticky_bomb(world: &mut World) {
    place(world, LANE);
    let mut pickups = world.query::<(&Pickup, &mut Transform)>();
    for (pickup, mut transform) in pickups.iter_mut(world) {
        if pickup.0 == Item::StickyBomb {
            transform.translation = LANE + Vec3::Y;
        }
    }
}

/// Enough copies that every shot and every spark sticks one.
fn stick_bombs(world: &mut World) {
    give(world, Item::StickyBomb, 6);
    give(world, Item::ChainSpark, 4);
    let spawned = world.run_system_once(
        |mut commands: Commands, looks: Res<EnemyLooks>, mut rng: ResMut<Rng>| {
            for (x, z) in [(0.0, -7.0), (-2.4, -8.0), (2.4, -8.0), (1.0, -10.0)] {
                let spot = LANE + Vec3::new(x, 0.0, z);
                enemy::spawn(&mut commands, &looks, spot, 1e6, &mut rng);
            }
        },
    );
    spawned.expect("Slimes have their looks from the start");
}

fn shoot_until_bombed(world: &mut World) -> bool {
    with_player(world, |intent: &mut Intent| intent.fire = true);
    let mut bombs = world.query::<&Bomb>();
    bombs.iter(world).len() >= 3
}

/// Stand this far from the Teleporter, looking at it.
fn visit_teleporter(world: &mut World, away: f32) {
    let mut teleporters = world.query_filtered::<&Transform, With<Teleporter>>();
    let Ok(at) = teleporters.single(world).map(|place| place.translation) else {
        return;
    };
    place(world, at - Vec3::X * away);
    skate(world, 0.0);
    with_player(world, |look: &mut Look| look.yaw = -FRAC_PI_2);
}

fn interact(world: &mut World, pressed: bool) {
    with_player(world, |intent: &mut Intent| intent.interact = pressed);
}

fn set_charge(world: &mut World, charge: Charge) {
    let mut teleporters = world.query::<&mut Teleporter>();
    for mut teleporter in teleporters.iter_mut(world) {
        teleporter.charge = charge;
    }
}

/// One friend is in the Zone too, and two aren't. They have no looks, and go with the Run.
fn charge_with_friends(world: &mut World) {
    interact(world, false);
    set_charge(world, Charge::Charging(0.42));
    visit_teleporter(world, 12.0);
    let mut you = world.query_filtered::<&Transform, With<LocalPlayer>>();
    let here = you.single(world).map_or(LANE, |place| place.translation);
    for at in [here, LANE, LANE] {
        world.spawn((Player, part_of_run(), Transform::from_translation(at)));
    }
}

fn leave_the_zone(world: &mut World) {
    let mut friends = world.query_filtered::<&mut Transform, With<Player>>();
    for mut friend in friends.iter_mut(world) {
        friend.translation = LANE;
    }
    visit_teleporter(world, 24.0);
}

fn finish_charging(world: &mut World) {
    set_charge(world, Charge::Full);
    visit_teleporter(world, 4.0);
}

/// Their marker ends up where the Teleporter's meter is: far ahead, for someone looking down.
fn down_friend_while_charging(world: &mut World) {
    set_charge(world, Charge::Charging(0.42));
    visit_teleporter(world, 6.0);
    with_player(world, |look: &mut Look| {
        (look.yaw, look.pitch) = (FRAC_PI_2, -0.47);
    });
    let mut you = world.query_filtered::<&Transform, With<LocalPlayer>>();
    let here = you.single(world).map_or(LANE, |place| place.translation);
    with_friend(world, |place: &mut Transform| {
        place.translation = here - Vec3::X * 30.0;
    });
    with_friend(world, |friend: &mut Health| friend.current = 0.0);
}

/// Plays the scenes after each other.
fn play(world: &mut World, mut index: Local<usize>, mut started: Local<Option<f32>>) {
    let elapsed = world.resource::<Time<Real>>().elapsed_secs();
    if elapsed < START_AT {
        return;
    }
    let Some(scene) = SCENES.get(*index) else {
        // Leave the last screenshot time to be written.
        if elapsed > *started.get_or_insert(elapsed) + 1.0 {
            go(world, Go::Quit);
        }
        return;
    };
    let Some(start) = *started else {
        (scene.set_up)(world);
        *started = Some(elapsed);
        return;
    };
    let passed = elapsed - start;
    let ready = (scene.ready)(world);
    if (ready && passed > scene.seconds) || passed > GIVE_UP_AFTER {
        if !scene.name.is_empty() {
            let folder = world.resource::<Options>().ui.clone().unwrap_or_default();
            let number = SCENES[..=*index].iter().filter(|s| !s.name.is_empty());
            let file = format!("{:02}-{}.png", number.count(), scene.name);
            world
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(folder.join(file)));
        }
        *index += 1;
        *started = None;
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PreUpdate,
        play.run_if(|options: Res<Options>| options.ui.is_some()),
    );
}
