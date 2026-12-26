//! Several copies of the game in one test, without windows: each is a [`computer`] with the
//! real players, flow and network on a bare floor with one long wall.
//!
//! [`share`] connects them in memory, where a test decides what arrives and when. Give the
//! computers `--host` and `--join` instead and they talk over real UDP.

use std::time::Duration;

use avian3d::prelude::Collider;
use bevy::{
    input::mouse::AccumulatedMouseMotion, prelude::*, state::app::StatesPlugin,
    window::WindowFocused,
};
use bevy_replicon::{prelude::*, test_app::ServerTestAppExt};
use bevy_replicon_renet::netcode::NetcodeServerTransport;

use super::{Ended, Ending, PlayerName, Role, Seat, SteeredElsewhere};
use crate::{
    Step,
    demo::Options,
    enemy::Waves,
    flow::{self, Flow, GameState, Go},
    ground::testing,
    player::{self, LocalPlayer, Player},
    settings::Settings,
    toon::ToonMaterial,
};

pub const FPS: f32 = 60.0;
/// A long wall faces +x from here.
pub const WALL: f32 = -19.0;

/// A copy of the game started with these options, some frames in.
pub fn computer(args: &[&str]) -> App {
    computer_with(args, |_| {})
}

/// The same, but a build of the game that has `more` in it than the others.
pub fn computer_with(args: &[&str], more: impl FnOnce(&mut App)) -> App {
    let floor = (
        Collider::cuboid(400.0, 2.0, 400.0),
        Transform::from_xyz(0.0, -1.0, 0.0),
    );
    let wall = (
        Collider::cuboid(1.0, 40.0, 400.0),
        Transform::from_xyz(WALL - 0.5, 20.0, 0.0),
    );
    testing::app_with(FPS, [floor, wall], |app| {
        app.add_plugins(StatesPlugin)
            .init_asset::<ToonMaterial>()
            .insert_resource(Options::from_args(args.iter().map(|arg| arg.to_string())))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .init_resource::<Waves>()
            .add_message::<WindowFocused>()
            .add_plugins((flow::plugin, player::plugin, super::plugin));
        app.configure_sets(
            Update,
            (
                Step::Input,
                Step::Move,
                Step::Attack,
                Step::Damage,
                Step::Present,
            )
                .chain(),
        );
        more(app);
    })
}

/// Do what a menu or key would.
pub fn go(app: &mut App, to: Go) {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(move |mut flow: Flow| flow.go(to))
        .unwrap();
}

/// Start a Run on a computer that has this part in it, without a connection yet.
fn play_as(app: &mut App, role: Role) {
    app.insert_resource(role);
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Playing);
    app.update();
}

/// Put the computers in one Run, connected in memory, and wait until each was let in or not.
pub fn share(host: &mut App, joiners: &mut [&mut App]) {
    play_as(host, Role::Host);
    for joiner in joiners.iter_mut() {
        play_as(joiner, Role::Joined);
        host.connect_client(joiner);
    }
    for _ in 0..120 {
        let settled = |app: &mut App| ended(app).is_some() || players(app).iter().any(|it| it.2);
        if joiners.iter_mut().all(|joiner| settled(joiner)) {
            return;
        }
        frames(host, joiners, 1);
    }
    panic!("the Host never answered");
}

/// Let some frames pass on every computer, with all that is said arriving one frame later.
pub fn frames(host: &mut App, joiners: &mut [&mut App], count: usize) {
    for _ in 0..count {
        host.update();
        for joiner in joiners.iter_mut() {
            host.exchange_with_client(joiner);
            joiner.update();
            host.exchange_with_client(joiner);
        }
    }
}

/// The port a computer started with `--host --port 0` got.
pub fn port(host: &App) -> u16 {
    let transport = host.world().resource::<NetcodeServerTransport>();
    transport.addresses()[0].port()
}

/// The options to join that Host on this computer.
pub fn joining(host: &App, more: &[&str]) -> App {
    let address = format!("127.0.0.1:{}", port(host));
    let mut args = vec!["--join", address.as_str()];
    args.extend(more);
    computer(&args)
}

/// Let computers that talk over UDP run until `done`, or fail if that takes too long.
pub fn until(
    computers: &mut [&mut App],
    what: &str,
    mut done: impl FnMut(&mut [&mut App]) -> bool,
) {
    for _ in 0..1200 {
        if done(computers) {
            return;
        }
        for computer in computers.iter_mut() {
            computer.update();
        }
        // The packets go through the system, which may take a moment to hand them over.
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("waited too long until {what}");
}

/// Everyone in the Run as this computer sees it: seat, name, whether it is its own, and
/// whether another computer steers them. In order of seat.
pub fn players(app: &mut App) -> Vec<(u8, String, bool, bool)> {
    let world = app.world_mut();
    let mut players = world.query_filtered::<(
        &Seat,
        &PlayerName,
        Has<LocalPlayer>,
        Has<SteeredElsewhere>,
    ), With<Player>>();
    let mut players: Vec<_> = players
        .iter(world)
        .map(|(seat, name, own, elsewhere)| (seat.0, name.0.clone(), own, elsewhere))
        .collect();
    players.sort();
    players
}

/// Where this computer has the player in that seat.
pub fn place(app: &mut App, seat: u8) -> Vec3 {
    let world = app.world_mut();
    let mut players = world.query::<(&Seat, &Transform)>();
    let found = players.iter(world).find(|(theirs, _)| theirs.0 == seat);
    found.expect("nobody in that seat").1.translation
}

pub fn part(app: &App) -> Role {
    *app.world().resource::<Role>()
}

pub fn ended(app: &App) -> Option<Ending> {
    app.world().resource::<Ended>().0.clone()
}

pub fn is_connected(app: &App) -> bool {
    **app.world().resource::<State<ClientState>>() == ClientState::Connected
}

/// Hold these keys from now on, and no others.
pub fn hold(app: &mut App, keys: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    for key in keys {
        input.press(*key);
    }
}
