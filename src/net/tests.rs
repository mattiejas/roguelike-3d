//! Whole computers playing together. The first half connects them in memory, which is exact
//! and lets a test decide what arrives. The second half uses real UDP on this computer.

use std::net::UdpSocket;

use bevy::prelude::*;
use bevy_replicon::prelude::*;

use super::{testing::*, *};
use crate::{
    flow::{Go, Screen},
    player::{self, Look, Player, Velocity},
    skate::{Skating, Surface},
};

fn own(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut own = world.query_filtered::<Entity, With<LocalPlayer>>();
    own.single(world).expect("one player of its own")
}

fn own_place(app: &mut App) -> Vec3 {
    let own = own(app);
    app.world().get::<Transform>(own).unwrap().translation
}

/// Put this computer's own Skater somewhere, as the tour does.
fn put_own(app: &mut App, position: Vec3, velocity: Vec3) {
    let own = own(app);
    let mut own = app.world_mut().entity_mut(own);
    own.insert((
        Transform::from_translation(position),
        Velocity(velocity),
        Skating::default(),
    ));
}

/// Let go of the keys and stop on the spot, which on skates takes far longer.
fn stand_still(app: &mut App) {
    hold(app, &[]);
    let here = own_place(app);
    put_own(app, here, Vec3::ZERO);
}

/// Something about the player in that seat as this computer has them.
fn seated<C: Component, T>(app: &mut App, seat: u8, read: impl Fn(&C) -> T) -> T {
    let world = app.world_mut();
    let mut players = world.query::<(&Seat, &C)>();
    let found = players.iter(world).find(|(theirs, _)| theirs.0 == seat);
    read(found.expect("nobody in that seat").1)
}

fn largest_step(places: &[Vec3]) -> f32 {
    let steps = places.windows(2).map(|pair| pair[0].distance(pair[1]));
    steps.fold(0.0, f32::max)
}

fn way(places: &[Vec3]) -> f32 {
    places
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

#[test]
fn a_joiner_and_the_host_see_each_other_skate_aim_and_shoot() {
    let (mut host, mut joiner) = (computer(&["--name", "Ada"]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    let ada = (0, "Ada".to_string());
    let other = (1, "Player 2".to_string());
    // Seat, name, whether it is this computer's own, and whether another computer steers it.
    assert_eq!(
        players(&mut host),
        [
            (ada.0, ada.1.clone(), true, false),
            (1, other.1.clone(), false, true)
        ]
    );
    assert_eq!(
        players(&mut joiner),
        [(0, ada.1, false, true), (other.0, other.1, true, false)]
    );
    let start = player::start(1);
    assert!(
        own_place(&mut joiner).distance(start) < 0.6,
        "starts in its place"
    );

    // The joiner skates off, looking to the side and shooting.
    hold(&mut joiner, &[KeyCode::KeyW]);
    let world = joiner.world_mut();
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    let own = own(&mut joiner);
    joiner.world_mut().get_mut::<Look>(own).unwrap().yaw = 1.0;
    frames(&mut host, &mut [&mut joiner], 90);
    let there = own_place(&mut joiner);
    assert!(there.distance(start) > 8.0, "skated to {there}");
    let seen = place(&mut host, 1);
    assert!(seen.distance(start) > 6.0, "the Host sees them go: {seen}");
    assert!(
        seen.distance(there) < 3.0,
        "a moment behind: {seen} for {there}"
    );
    assert!((seated(&mut host, 1, |look: &Look| look.yaw) - 1.0).abs() < 1e-3);
    assert!(seated(&mut host, 1, |intent: &Intent| intent.fire));
    let turned = seated(&mut host, 1, |place: &Transform| place.rotation);
    assert!(turned.angle_between(Quat::from_rotation_y(1.0)) < 1e-3);

    // Once they stand still, they do so in the same place on both computers.
    stand_still(&mut joiner);
    frames(&mut host, &mut [&mut joiner], 60);
    let (there, seen) = (own_place(&mut joiner), place(&mut host, 1));
    assert!(seen.distance(there) < 0.01, "{seen} for {there}");

    // And the Host's skating shows on the joiner's computer.
    hold(&mut host, &[KeyCode::KeyW]);
    frames(&mut host, &mut [&mut joiner], 90);
    let (there, seen) = (own_place(&mut host), place(&mut joiner, 0));
    assert!(there.distance(player::start(0)) > 8.0);
    assert!(seen.distance(there) < 3.0, "{seen} for {there}");
}

#[test]
fn four_players_fit_and_a_fifth_is_refused() {
    let mut host = computer(&[]);
    let mut others: Vec<App> = (0..4).map(|_| computer(&[])).collect();
    let mut joiners: Vec<&mut App> = others.iter_mut().collect();
    share(&mut host, &mut joiners);
    frames(&mut host, &mut joiners, 10);

    assert_eq!(MAX_PLAYERS, 4);
    let seats = |app: &mut App| -> Vec<u8> {
        let players = players(app);
        players.into_iter().map(|(seat, ..)| seat).collect()
    };
    assert_eq!(seats(&mut host), [0, 1, 2, 3]);
    for (index, joiner) in joiners.iter_mut().take(3).enumerate() {
        assert_eq!(seats(joiner), [0, 1, 2, 3]);
        assert_eq!(ended(joiner), None);
        let own = own(joiner);
        let seat = joiner.world().get::<Seat>(own).unwrap().0;
        assert_eq!(seat as usize, index + 1, "everyone has a seat of their own");
    }

    // Joiners see each other too, by way of the Host.
    let start = own_place(joiners[0]);
    hold(joiners[0], &[KeyCode::KeyW]);
    frames(&mut host, &mut joiners, 90);
    let there = own_place(joiners[0]);
    for joiner in &mut joiners[1..3] {
        let seen = place(joiner, 1);
        assert!(seen.distance(there) < 3.0, "{seen} for {there}");
        assert!(seen.distance(start) > 6.0, "{seen} from {start}");
    }

    let fifth = &mut *joiners[3];
    assert_eq!(ended(fifth), Some(Ending::Full));
    assert_eq!(part(fifth), Role::Solo);
    assert!(seats(fifth).is_empty());
}

/// Skate a set line with the keys, and say where it ended.
fn ride(app: &mut App, mut frame: impl FnMut(&mut App)) -> Vec3 {
    use KeyCode::*;
    put_own(app, Vec3::new(3.0, 0.5, 10.0), Vec3::ZERO);
    let line: [(&[KeyCode], f32); 5] = [
        (&[KeyW], 1.0),
        (&[KeyW, KeyD], 0.5),
        (&[KeyW, Space], 0.3),
        (&[KeyA], 0.7),
        (&[], 0.5),
    ];
    for (keys, seconds) in line {
        hold(app, keys);
        for _ in 0..(seconds * FPS) as usize {
            frame(app);
        }
    }
    own_place(app)
}

#[test]
fn your_own_skating_is_what_it_is_solo_however_slow_the_connection() {
    let mut solo = computer(&[]);
    go(&mut solo, Go::Play);
    solo.update();
    let alone = ride(&mut solo, |app| app.update());
    assert!(
        alone.distance(Vec3::new(3.0, 0.5, 10.0)) > 10.0,
        "went to {alone}"
    );

    for lag in ["0", "150"] {
        let (mut host, mut joiner) = (computer(&[]), computer(&["--lag", lag]));
        share(&mut host, &mut [&mut joiner]);
        let joined = ride(&mut joiner, |joiner| frames(&mut host, &mut [joiner], 1));
        assert_eq!(joined, alone, "with {lag} ms each way");
    }

    // Nothing arrives at all, in either direction.
    let (mut host, mut joiner) = (computer(&[]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    let cut_off = ride(&mut joiner, |joiner| joiner.update());
    assert_eq!(cut_off, alone);
}

#[test]
fn others_glide_along_however_slow_the_connection() {
    for lag in ["0", "150"] {
        let (mut host, mut joiner) = (computer(&[]), computer(&["--lag", lag]));
        share(&mut host, &mut [&mut joiner]);
        frames(&mut host, &mut [&mut joiner], 30);
        let (mut ridden, mut seen) = (Vec::new(), Vec::new());
        ride(&mut joiner, |joiner| {
            frames(&mut host, &mut [joiner], 1);
            ridden.push(own_place(joiner));
            seen.push(place(&mut host, 1));
        });
        // Being put at the start of the line is no skating.
        let (ridden, seen) = (&ridden[30..], &seen[30..]);
        let (fastest, shown) = (largest_step(ridden), largest_step(seen));
        assert!(
            shown < 1.25 * fastest,
            "{lag} ms: steps of {shown} for {fastest}"
        );
        // Shaking would make the way longer, and standing still shorter.
        let (went, shown) = (way(ridden), way(seen));
        assert!(
            (shown / went - 1.0).abs() < 0.1,
            "{lag} ms: {shown} m for {went} m"
        );
        let highest = seen.iter().map(|place| place.y).fold(0.0, f32::max);
        assert!(highest > 1.2, "{lag} ms: seen jumping {highest} m high");

        stand_still(&mut joiner);
        frames(&mut host, &mut [&mut joiner], 60);
        let (there, seen) = (own_place(&mut joiner), place(&mut host, 1));
        assert!(seen.distance(there) < 0.01, "{lag} ms: {seen} for {there}");
    }
}

#[test]
fn a_wallride_and_the_leap_off_it_show_on_the_other_computer() {
    let (mut host, mut joiner) = (computer(&[]), computer(&["--lag", "150"]));
    share(&mut host, &mut [&mut joiner]);
    let at_the_wall = Vec3::new(WALL + 1.0, 3.0, 0.0);
    put_own(&mut joiner, at_the_wall, Vec3::new(-3.0, 0.0, -12.0));
    hold(&mut joiner, &[KeyCode::KeyW, KeyCode::Space]);
    let mut seen = Vec::new();
    let mut watch = |host: &mut App, joiner: &mut App, count| {
        for _ in 0..count {
            frames(host, &mut [joiner], 1);
            let surface = seated(host, 1, |skating: &Skating| skating.surface);
            seen.push((place(host, 1), surface));
        }
    };
    watch(&mut host, &mut joiner, 120);
    hold(&mut joiner, &[KeyCode::KeyW]);
    watch(&mut host, &mut joiner, 40);

    let riding: Vec<_> = seen
        .iter()
        .filter(|(_, surface)| matches!(surface, Surface::Wall(_)))
        .map(|(place, _)| *place)
        .collect();
    assert!(
        riding.len() > 60,
        "seen on the wall for {} frames",
        riding.len()
    );
    let heights = riding.iter().map(|place| place.y);
    let lowest = heights.clone().fold(f32::MAX, f32::min);
    assert!(lowest > 2.0, "stays up there: {lowest}");
    assert!(
        riding.iter().all(|place| place.x < WALL + 1.0),
        "against the wall"
    );
    let places: Vec<_> = seen[40..].iter().map(|(place, _)| *place).collect();
    assert!(
        largest_step(&places) < 0.5,
        "no jumps: {}",
        largest_step(&places)
    );

    let (last, surface) = seen.last().copied().unwrap();
    assert_eq!(surface, Surface::Air, "leapt off");
    assert!(last.x > WALL + 1.5, "away from the wall: {last}");
    let leaps = seated(&mut host, 1, |skating: &Skating| skating.leaps);
    assert_eq!(leaps, 1, "which is heard once");
}

#[test]
fn a_menu_stops_a_solo_run_but_not_a_shared_one() {
    let moves_on = |app: &mut App, frame: &mut dyn FnMut(&mut App)| {
        hold(app, &[KeyCode::KeyW]);
        (0..60).for_each(|_| frame(app));
        go(app, Go::Pause);
        (0..3).for_each(|_| frame(app));
        let screen = **app.world().resource::<State<Screen>>();
        assert_eq!(screen, Screen::Pause);
        let before = own_place(app);
        (0..30).for_each(|_| frame(app));
        (
            own_place(app).distance(before),
            app.world().resource::<Time<Virtual>>().is_paused(),
        )
    };

    let mut solo = computer(&[]);
    go(&mut solo, Go::Play);
    solo.update();
    assert_eq!(moves_on(&mut solo, &mut |app| app.update()), (0.0, true));

    let (mut host, mut joiner) = (computer(&[]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    let (rolled, paused) = moves_on(&mut joiner, &mut |joiner| {
        frames(&mut host, &mut [joiner], 1);
    });
    assert!(!paused);
    // Nobody is at the controls, so they slow down instead of skating on.
    assert!(rolled > 2.0 && rolled < 5.9, "rolled on for {rolled} m");
    let own = own(&mut joiner);
    let intent = joiner.world().get::<Intent>(own).unwrap();
    assert_eq!(intent.movement, Vec2::ZERO);
    let seen = place(&mut host, 1);
    assert!(
        seen.distance(own_place(&mut joiner)) < 1.5,
        "and the Host sees it"
    );

    // The Host's menu doesn't hold up the joiner either.
    go(&mut joiner, Go::Back);
    go(&mut host, Go::Pause);
    frames(&mut host, &mut [&mut joiner], 3);
    let before = (own_place(&mut joiner), place(&mut host, 1));
    hold(&mut joiner, &[KeyCode::KeyW]);
    frames(&mut host, &mut [&mut joiner], 60);
    assert!(own_place(&mut joiner).distance(before.0) > 5.0);
    assert!(place(&mut host, 1).distance(before.1) > 4.0);
}

#[test]
fn only_the_host_can_start_a_shared_run_again() {
    let (mut host, mut joiner) = (computer(&[]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    hold(&mut joiner, &[KeyCode::KeyW]);
    frames(&mut host, &mut [&mut joiner], 60);
    let (first, far) = (own(&mut joiner), own_place(&mut joiner));

    go(&mut joiner, Go::Play);
    frames(&mut host, &mut [&mut joiner], 5);
    assert_eq!(own(&mut joiner), first, "a joiner asking changes nothing");
    assert!(own_place(&mut joiner).distance(far) < 2.0);

    hold(&mut joiner, &[]);
    go(&mut host, Go::Play);
    frames(&mut host, &mut [&mut joiner], 10);
    assert_ne!(own(&mut joiner), first, "everyone gets a new Skater");
    assert!(own_place(&mut joiner).distance(player::start(1)) < 0.6);
    let seats = |app: &mut App| players(app).len();
    assert_eq!((seats(&mut host), seats(&mut joiner)), (2, 2));
    frames(&mut host, &mut [&mut joiner], 30);
    assert!(place(&mut host, 1).distance(player::start(1)) < 0.6);
}

#[test]
fn jumps_are_counted_afresh_after_a_restart() {
    let (mut host, mut joiner) = (computer(&[]), computer(&["--lag", "50"]));
    share(&mut host, &mut [&mut joiner]);
    let jump = |host: &mut App, joiner: &mut App| {
        hold(joiner, &[KeyCode::Space]);
        frames(host, &mut [joiner], 6);
        hold(joiner, &[]);
        frames(host, &mut [joiner], 90);
    };
    let heard = |host: &mut App| seated(host, 1, |skating: &Skating| skating.jumps);
    frames(&mut host, &mut [&mut joiner], 30);
    (0..3).for_each(|_| jump(&mut host, &mut joiner));
    assert_eq!(heard(&mut host), 3);

    go(&mut host, Go::Play);
    frames(&mut host, &mut [&mut joiner], 60);
    // Poses of the Skater from before were still on their way.
    assert_eq!(heard(&mut host), 0);
    jump(&mut host, &mut joiner);
    assert_eq!(heard(&mut host), 1);
}

#[test]
fn a_long_frame_of_your_own_is_no_silence_from_the_host() {
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    let (mut host, mut joiner) = (computer(&[]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    // Something else kept this computer busy, while the Host just went on.
    joiner.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(7)));
    frames(&mut host, &mut [&mut joiner], 1);
    let usual = Duration::from_secs_f32(1.0 / FPS);
    joiner.insert_resource(TimeUpdateStrategy::ManualDuration(usual));
    frames(&mut host, &mut [&mut joiner], 5);
    assert_eq!(ended(&joiner), None);
    assert_eq!(
        (part(&joiner), players(&mut joiner).len()),
        (Role::Joined, 2)
    );
}

#[test]
fn a_connection_gets_one_guess_at_the_password() {
    let mut host = computer(&["--password", "skates"]);
    // Right behind the wrong one, in the same frame, comes the right one.
    let mut joiner = computer_with(&["--password", "boards"], |app| {
        let better = |mut pass: ResMut<Pass>| pass.password = "skates".into();
        app.add_systems(
            OnEnter(ClientState::Connected),
            (better, joining::ask).chain().after(joining::Asking),
        );
    });
    share(&mut host, &mut [&mut joiner]);
    frames(&mut host, &mut [&mut joiner], 10);
    assert_eq!(ended(&joiner), Some(Ending::WrongPassword));
    assert_eq!(players(&mut host).len(), 1);
}

#[test]
fn a_shared_run_has_no_slimes_or_pickups_yet() {
    let stock = |app: &mut App| {
        app.world_mut().resource_mut::<Waves>().0 = true;
        app.world_mut()
            .spawn(Pickup(crate::items::Item::ChainSpark));
    };
    let left = |app: &mut App| {
        let world = app.world_mut();
        let pickups = world.query::<&Pickup>().iter(world).count();
        (world.resource::<Waves>().0, pickups)
    };
    let mut solo = computer(&[]);
    go(&mut solo, Go::Play);
    stock(&mut solo);
    (0..3).for_each(|_| solo.update());
    assert_eq!(left(&mut solo), (true, 1));

    let (mut host, mut joiner) = (computer(&[]), computer(&[]));
    share(&mut host, &mut [&mut joiner]);
    stock(&mut host);
    stock(&mut joiner);
    frames(&mut host, &mut [&mut joiner], 3);
    assert_eq!(left(&mut host), (false, 0));
    assert_eq!(left(&mut joiner), (false, 0));
}

#[test]
fn a_joiner_has_no_skater_until_the_host_gives_one() {
    // Someone who listens but never answers.
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap().to_string();
    let mut joiner = computer(&["--join", &address]);
    assert_eq!(part(&joiner), Role::Joined);
    let world = joiner.world_mut();
    assert_eq!(world.query::<&Player>().iter(world).count(), 0);
    assert_eq!(**world.resource::<State<GameState>>(), GameState::Playing);
}

#[test]
fn every_ending_fits_on_two_lines_of_the_title() {
    let version = |text: &str| text.to_string();
    let endings = [
        Ending::WrongPassword,
        Ending::OtherVersion {
            host: version("0.10.0"),
            yours: version("0.10.1"),
        },
        Ending::OtherVersion {
            host: version("0.10.0"),
            yours: version("0.10.0"),
        },
        Ending::Full,
        Ending::TurnedAway,
        Ending::NobodyThere,
        Ending::HostLeft,
        Ending::Lost,
        Ending::CouldNotHost { port: 65535 },
    ];
    for ending in endings {
        let sentence = ending.sentence();
        let lines = in_lines(&sentence);
        assert_eq!(lines.replace('\n', " "), sentence);
        assert!(lines.lines().count() <= 2, "{lines}");
        assert!(lines.lines().all(|line| line.len() <= 28), "{lines}");
    }
}

// From here on, over real UDP.

fn on_title(app: &App) -> bool {
    **app.world().resource::<State<GameState>>() == GameState::Title
}

fn count(app: &mut App) -> usize {
    players(app).len()
}

const HOST: [&str; 7] = [
    "--host",
    "--port",
    "0",
    "--password",
    "skates",
    "--name",
    "Ada",
];

#[test]
fn two_copies_of_the_game_connect_on_one_computer() {
    let mut host = computer(&HOST);
    assert_eq!(part(&host), Role::Host);
    let mut joiner = joining(&host, &["--password", "skates", "--name", "Bo"]);
    until(
        &mut [&mut host, &mut joiner],
        "they see each other",
        |all| all.iter_mut().all(|app| count(app) == 2),
    );
    let names = |app: &mut App| -> Vec<String> {
        let players = players(app);
        players.into_iter().map(|(_, name, ..)| name).collect()
    };
    assert_eq!(names(&mut host), ["Ada", "Bo"]);
    assert_eq!(names(&mut joiner), ["Ada", "Bo"]);
    assert!(is_connected(&joiner));

    hold(&mut joiner, &[KeyCode::KeyW]);
    let start = player::start(1);
    until(
        &mut [&mut host, &mut joiner],
        "the Host sees Bo skate",
        |all| place(all[0], 1).distance(start) > 8.0,
    );
    hold(&mut host, &[KeyCode::KeyW]);
    let start = player::start(0);
    until(
        &mut [&mut host, &mut joiner],
        "Bo sees the Host skate",
        |all| place(all[1], 0).distance(start) > 8.0,
    );
    assert_eq!((ended(&host), ended(&joiner)), (None, None));
}

#[test]
fn whoever_is_refused_is_told_why() {
    let mut host = computer(&HOST);
    let refused = |host: &mut App, mut joiner: App, why: Ending, sentence: &str| {
        until(&mut [host, &mut joiner], sentence, |all| {
            ended(all[1]).is_some()
        });
        assert_eq!(ended(&joiner), Some(why.clone()));
        assert_eq!(why.sentence(), sentence);
        until(
            &mut [host, &mut joiner],
            "they are back on the title",
            |all| on_title(all[1]) && part(all[1]) == Role::Solo,
        );
        assert_eq!(count(&mut joiner), 0);
        assert_eq!(count(host), 1, "and the Host plays on alone");
    };

    let joiner = joining(&host, &["--password", "boards"]);
    refused(&mut host, joiner, Ending::WrongPassword, "Wrong password.");

    let mut joiner = joining(&host, &["--password", "skates"]);
    joiner.world_mut().resource_mut::<Pass>().version = "0.0.9".into();
    let other = Ending::OtherVersion {
        host: VERSION.into(),
        yours: "0.0.9".into(),
    };
    let sentence = format!("The Host has version {VERSION}, not 0.0.9.");
    refused(&mut host, joiner, other, &sentence);

    // The same version, built from source that sends something else as well.
    let address = format!("127.0.0.1:{}", port(&host));
    let args = ["--join", &address, "--password", "skates"];
    let joiner = computer_with(&args, |app| {
        #[derive(Message, serde::Serialize, serde::Deserialize, Clone)]
        struct Newer;
        app.add_client_message::<Newer>(Channel::Ordered)
            .add_server_message::<Newer>(Channel::Ordered);
    });
    let other = Ending::OtherVersion {
        host: VERSION.into(),
        yours: VERSION.into(),
    };
    let sentence = format!("The Host has another build of {VERSION}.");
    refused(&mut host, joiner, other, &sentence);

    let mut friends: Vec<App> = (1..MAX_PLAYERS)
        .map(|_| joining(&host, &["--password", "skates"]))
        .collect();
    let mut late = joining(&host, &["--password", "skates"]);
    let mut all: Vec<&mut App> = std::iter::once(&mut host).chain(&mut friends).collect();
    until(&mut all, "the Run is full", |all| {
        count(all[0]) == MAX_PLAYERS
    });
    all.push(&mut late);
    until(&mut all, "the Run is full for them", |all| {
        ended(all[MAX_PLAYERS]).is_some()
    });
    assert_eq!(ended(all[MAX_PLAYERS]), Some(Ending::Full));
    assert_eq!(Ending::Full.sentence(), "The Run is full.");
    assert_eq!(count(all[0]), MAX_PLAYERS);
}

#[test]
fn a_joiner_can_leave_and_when_the_host_leaves_everyone_is_told() {
    let mut host = computer(&HOST);
    let mut first = joining(&host, &["--password", "skates"]);
    let mut second = joining(&host, &["--password", "skates"]);
    let mut all = [&mut host, &mut first, &mut second];
    until(&mut all, "all three are in", |all| {
        all.iter_mut().all(|app| count(app) == 3)
    });

    // One goes back to the title. The others play on.
    go(all[1], Go::Title);
    until(&mut all, "the others see them gone", |all| {
        count(all[0]) == 2 && count(all[2]) == 2
    });
    assert_eq!((part(all[1]), ended(all[1])), (Role::Solo, None));
    assert_eq!(count(all[1]), 0);
    assert!(is_connected(all[2]));
    hold(all[2], &[KeyCode::KeyW]);
    let start = player::start(2);
    until(&mut all, "the Host still sees the other skate", |all| {
        place(all[0], 2).distance(start) > 8.0
    });

    // The Host goes back to the title, which ends the Run for everyone.
    go(all[0], Go::Title);
    until(&mut all, "the last one is told", |all| {
        ended(all[2]).is_some()
    });
    assert_eq!(ended(all[2]), Some(Ending::HostLeft));
    until(&mut all, "they are back on the title", |all| {
        on_title(all[2]) && part(all[2]) == Role::Solo
    });
    assert_eq!(count(all[2]), 0);
    assert_eq!((part(all[0]), ended(all[0])), (Role::Solo, None));
}

#[test]
fn a_host_who_quits_the_game_is_noticed_too() {
    let mut host = computer(&HOST);
    let mut joiner = joining(&host, &["--password", "skates"]);
    until(
        &mut [&mut host, &mut joiner],
        "they see each other",
        |all| all.iter_mut().all(|app| count(app) == 2),
    );
    host.world_mut().write_message(AppExit::Success);
    host.update();
    drop(host);
    until(&mut [&mut joiner], "the joiner is told", |all| {
        on_title(all[0])
    });
    assert_eq!(ended(&joiner), Some(Ending::HostLeft));
}

#[test]
fn a_host_who_vanishes_without_a_word_is_given_up_on() {
    let mut host = computer(&HOST);
    let mut joiner = joining(&host, &["--password", "skates"]);
    until(
        &mut [&mut host, &mut joiner],
        "they see each other",
        |all| all.iter_mut().all(|app| count(app) == 2),
    );
    // As if the power went out: nothing is said, and nobody listens any more.
    drop(host);
    until(&mut [&mut joiner], "the joiner gives up", |all| {
        on_title(all[0])
    });
    // Windows notices that nobody is listening. Elsewhere, the silence tells.
    let why = ended(&joiner);
    assert!(
        matches!(why, Some(Ending::Lost | Ending::HostLeft)),
        "{why:?}"
    );
    assert_eq!(part(&joiner), Role::Solo);
}

#[test]
fn joining_where_nobody_hosts_ends_on_the_title_with_that() {
    let unused = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = unused.local_addr().unwrap().to_string();
    drop(unused);
    let mut joiner = computer(&["--join", &address]);
    until(&mut [&mut joiner], "the joiner gives up", |all| {
        on_title(all[0])
    });
    assert_eq!(ended(&joiner), Some(Ending::NobodyThere));
    assert_eq!(part(&joiner), Role::Solo);

    let mut joiner = computer(&["--join", "no such place"]);
    until(&mut [&mut joiner], "the joiner gives up", |all| {
        on_title(all[0])
    });
    assert_eq!(ended(&joiner), Some(Ending::NobodyThere));
}

#[test]
fn hosting_on_a_port_that_is_taken_ends_on_the_title_with_that() {
    let taken = UdpSocket::bind("0.0.0.0:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let mut host = computer(&["--host", "--port", &port.to_string()]);
    until(&mut [&mut host], "the Host gives up", |all| {
        on_title(all[0])
    });
    assert_eq!(ended(&host), Some(Ending::CouldNotHost { port }));
    assert_eq!(part(&host), Role::Solo);
    // From there, it is an ordinary solo Run.
    go(&mut host, Go::Play);
    host.update();
    host.update();
    assert_eq!(ended(&host), None);
    let world = host.world_mut();
    assert_eq!(world.query::<&Player>().iter(world).count(), 1);
}

#[test]
fn the_connection_state_follows_the_part_played() {
    let host = computer(&HOST);
    let state = **host.world().resource::<State<ServerState>>();
    assert_eq!(state, ServerState::Running);
    let solo = computer(&[]);
    let state = **solo.world().resource::<State<ServerState>>();
    assert_eq!(state, ServerState::Stopped);
    assert_eq!(part(&solo), Role::Solo);
    // The mode that goes through the menus has no shared Run.
    let ui = computer(&["--host", "--ui", "somewhere"]);
    assert_eq!(part(&ui), Role::Solo);
}
