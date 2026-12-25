//! Going fast turns the view into a comic panel: a paper frame and speed lines around it.

use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::approach;
use crate::{
    player::{LocalPlayer, Velocity},
    settings::{Setting, Settings},
    skate::CRUISE,
    theme::{INK, PAPER},
};

/// How often the lines are drawn anew, per second.
const DRAWINGS: f32 = 12.0;

/// How much of each there is, from 0 to 1.
#[derive(Component, Default, Clone, Copy, Debug, PartialEq)]
pub struct Rush {
    frame: f32,
    lines: f32,
}

impl Rush {
    fn at(speed: f32) -> Self {
        let frame = ((speed - CRUISE) / 2.0).clamp(0.0, 1.0);
        let faster = ((speed - CRUISE) / 12.0).clamp(0.0, 1.0);
        // A good start straight away, but nothing that flickers right at cruising speed.
        let lines = frame * (0.4 + 0.6 * faster);
        Self { frame, lines }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct RushMaterial {
    #[uniform(0)]
    look: Look,
}

/// Matches the struct in `rush.wesl`.
#[derive(ShaderType, Clone, Debug)]
struct Look {
    ink: LinearRgba,
    paper: LinearRgba,
    frame: f32,
    lines: f32,
    /// Which drawing of the lines this is.
    drawing: f32,
}

impl RushMaterial {
    fn new(rush: Rush, seconds: f32) -> Self {
        Self {
            look: Look {
                ink: INK.to_linear(),
                paper: PAPER.to_linear(),
                frame: EaseFunction::SmoothStep.sample_clamped(rush.frame),
                lines: rush.lines,
                drawing: (seconds * DRAWINGS).floor() % 1000.0,
            },
        }
    }
}

impl UiMaterial for RushMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://roguelike_3d/hud/rush.wesl".into()
    }
}

pub fn build(hud: &mut ChildSpawnerCommands, materials: &mut Assets<RushMaterial>) {
    let still = Rush::default();
    hud.spawn((
        still,
        MaterialNode(materials.add(RushMaterial::new(still, 0.0))),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
}

pub fn update(
    time: Res<Time>,
    settings: Res<Settings>,
    velocity: Single<&Velocity, With<LocalPlayer>>,
    rush: Single<(&mut Rush, &MaterialNode<RushMaterial>, &mut Visibility)>,
    mut materials: ResMut<Assets<RushMaterial>>,
) {
    let (mut rush, material, mut visible) = rush.into_inner();
    let wanted = match settings.is_on(Setting::SpeedLines) {
        true => Rush::at(velocity.0.length()),
        false => Rush::default(),
    };
    let ease = |now, wanted| approach(now, wanted, 0.25, 0.5, time.delta_secs());
    rush.frame = ease(rush.frame, wanted.frame);
    rush.lines = ease(rush.lines, wanted.lines);
    // Most of the time there is nothing to paint, so don't go over every pixel for it.
    if *rush == Rush::default() {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    visible.set_if_neq(Visibility::Inherited);
    // A missing asset can't happen: the node holds the only handle.
    let _ = materials.insert(material, RushMaterial::new(*rush, time.elapsed_secs()));
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "rush.wesl");
    app.add_plugins(UiMaterialPlugin::<RushMaterial>::default());
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};

    use super::*;

    #[test]
    fn the_view_is_quiet_up_to_cruising_speed() {
        assert_eq!(Rush::at(0.0), Rush::default());
        assert_eq!(Rush::at(CRUISE), Rush::default());
        // Rounding errors while cruising must not show.
        assert!(Rush::at(CRUISE + 0.001).lines < 0.001);
        assert_eq!(Rush::at(14.0).frame, 1.0);
        assert!(Rush::at(15.0).lines > 0.4);
        let flat_out = Rush {
            frame: 1.0,
            lines: 1.0,
        };
        assert_eq!(Rush::at(24.0), flat_out);
        assert_eq!(Rush::at(60.0), flat_out);
    }

    #[test]
    fn the_setting_turns_it_off() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .init_resource::<Settings>()
            .init_resource::<Assets<RushMaterial>>()
            .add_systems(Update, update);
        app.world_mut()
            .spawn((LocalPlayer, Velocity(Vec3::X * 30.0)));
        let start = |mut commands: Commands, mut materials: ResMut<Assets<RushMaterial>>| {
            let hud = commands.spawn_empty().id();
            commands
                .entity(hud)
                .with_children(|hud| build(hud, &mut materials));
        };
        app.world_mut().run_system_once(start).unwrap();
        let mut after_a_second = |on: f32| {
            let mut settings = app.world_mut().resource_mut::<Settings>();
            settings.set(Setting::SpeedLines, on);
            (0..10).for_each(|_| app.update());
            let mut rush = app.world_mut().query::<(&Rush, &Visibility)>();
            let (rush, visible) = rush.single(app.world()).unwrap();
            (rush.frame, *visible)
        };
        assert_eq!(after_a_second(1.0), (1.0, Visibility::Inherited));
        assert_eq!(after_a_second(0.0), (0.0, Visibility::Hidden));
    }
}
