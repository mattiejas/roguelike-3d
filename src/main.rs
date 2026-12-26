mod combat;
mod demo;
mod enemy;
mod flow;
mod ground;
mod hud;
mod items;
mod menu;
mod panel;
mod parts;
mod player;
mod playground;
mod rng;
mod settings;
mod skate;
mod skater;
mod sound;
mod stage;
mod teleporter;
mod theme;
mod toon;
mod ui_tour;

use std::time::Duration;

use bevy::{prelude::*, window::WindowResolution};

use flow::GameState;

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
    .insert_resource(demo::Options::from_args(std::env::args().skip(1)))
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
        flow::plugin,
        settings::plugin,
        theme::plugin,
        panel::plugin,
        hud::plugin,
        menu::plugin,
    ))
    .add_plugins((
        toon::plugin,
        rng::plugin,
        ground::plugin,
        playground::plugin,
        player::plugin,
        enemy::plugin,
        combat::plugin,
        items::plugin,
        sound::plugin,
        stage::plugin,
        teleporter::plugin,
    ))
    .add_plugins((demo::plugin, ui_tour::plugin));
    // After a hitch, slow down rather than letting things jump through walls.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_millis(50));
    app.run();
}
