mod combat;
mod demo;
mod enemy;
mod ground;
mod hud;
mod items;
mod player;
mod playground;
mod rng;
mod skate;
mod toon;

use std::time::Duration;

use bevy::{prelude::*, window::WindowResolution};

/// Everything in a run carries `DespawnOnExit(GameState::Dead)`, so it stays visible behind
/// the death screen and is cleared just before the next run spawns.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    Playing,
    Dead,
}

/// The order gameplay runs in each frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Input,
    Move,
    Attack,
    Damage,
    Present,
}

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Roguelike 3D".into(),
            resolution: WindowResolution::new(1280, 720),
            ..default()
        }),
        ..default()
    }))
    .init_state::<GameState>()
    .configure_sets(
        Update,
        (
            Step::Input,
            Step::Move,
            Step::Attack,
            Step::Damage,
            Step::Present,
        )
            .chain(),
    )
    .add_plugins((
        toon::plugin,
        rng::plugin,
        ground::plugin,
        playground::plugin,
        player::plugin,
        enemy::plugin,
        combat::plugin,
        items::plugin,
        hud::plugin,
        demo::plugin,
    ));
    // After a hitch, slow down rather than letting things jump through walls.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_millis(50));
    app.run();
}
