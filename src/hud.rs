//! Everything you see on top of the world while playing. Each part has its own file, and what
//! they share to move is here.
//!
//! Motion depends only on how long ago something happened, so it looks the same at any frame
//! rate, and nothing needs a new layout: things move with a [`UiTransform`].

mod aim;
mod friends;
mod health;
mod items;
mod rush;
mod speed;
mod stats;
mod teleporter;

use std::f32::consts::PI;

use bevy::prelude::*;

pub use stats::clock;

use crate::{
    GameState, Step,
    enemy::Waves,
    flow::{Screen, part_of_run},
    panel::{Border, Panel},
    parts::keycap,
    player::follow_player,
    theme::{INK, PAPER, Pin, Theme, black, stage},
};

/// The parent of everything on the HUD.
#[derive(Component)]
struct Hud;

/// Seconds since something happened to this.
#[derive(Component, Clone, Copy)]
pub struct Since(pub f32);

impl Since {
    pub const NOW: Self = Self(0.0);
    pub const LONG_AGO: Self = Self(f32::INFINITY);

    /// From 0 to 1 in this many seconds.
    pub fn progress(self, seconds: f32) -> f32 {
        (self.0 / seconds).min(1.0)
    }

    /// Quickly up to `peak` times the size, and back.
    pub fn pop(self, peak: f32, seconds: f32) -> f32 {
        match self.progress(seconds) {
            1.0 => 1.0,
            progress => 1.0 + (peak - 1.0) * (progress.sqrt() * PI).sin(),
        }
    }

    /// From 0 to 1, going 15% too far on the way.
    pub fn arrive(self, seconds: f32) -> f32 {
        const BEYOND: f32 = 2.2;
        let left = self.progress(seconds) - 1.0;
        1.0 + left * left * ((BEYOND + 1.0) * left + BEYOND)
    }
}

fn tick(time: Res<Time>, mut all: Query<&mut Since>) {
    for mut since in &mut all {
        since.0 += time.delta_secs();
    }
}

/// How visible everything inside this is, from 0 to 1.
#[derive(Component, Clone, Copy, PartialEq)]
struct Fade(f32);

fn fade(
    groups: Query<(Entity, &Fade), Changed<Fade>>,
    children: Query<&Children>,
    mut panels: Query<&mut Panel>,
    mut texts: Query<&mut TextColor>,
    mut images: Query<&mut ImageNode>,
) {
    for (group, fade) in &groups {
        for part in children.iter_descendants(group) {
            if let Ok(mut panel) = panels.get_mut(part) {
                panel.opacity = fade.0;
            }
            if let Ok(mut text) = texts.get_mut(part) {
                text.0.set_alpha(fade.0);
            }
            if let Ok(mut image) = images.get_mut(part) {
                image.color.set_alpha(fade.0);
            }
        }
    }
}

/// Move at a steady pace, given as the seconds it takes from 0 to 1 and from 1 to 0.
pub fn approach(value: f32, target: f32, up: f32, down: f32, seconds: f32) -> f32 {
    value + (target - value).clamp(-seconds / down, seconds / up)
}

/// Only up until you know: the playground starts without Slimes, so there's room to practise.
#[derive(Component)]
struct Hint;

fn build(mut commands: Commands, theme: Res<Theme>, mut rush: ResMut<Assets<rush::RushMaterial>>) {
    let root = Node {
        width: percent(100),
        height: percent(100),
        ..default()
    };
    commands
        .spawn((Hud, part_of_run(), root, Pickable::IGNORE))
        .with_children(|hud| {
            rush::build(hud, &mut rush);
            hud.spawn(stage(Pin::Centre))
                .with_children(|centre| aim::build(centre, &theme));
            hud.spawn(stage(Pin::TopLeft))
                .with_children(|corner| stats::build(corner, &theme));
            hud.spawn(stage(Pin::TopRight)).with_children(items::build);
            hud.spawn(stage(Pin::BottomLeft)).with_children(|corner| {
                speed::build(corner, &theme);
                health::build(corner, &theme);
            });
            hud.spawn((Hint, stage(Pin::BottomRight)))
                .with_children(|corner| hint(corner, &theme));
            teleporter::build(hud, &theme);
            // Over the Teleporter's meter, where the marker of a friend far ahead can end up.
            hud.spawn(stage(Pin::Centre))
                .with_children(|centre| friends::build(centre, &theme));
        });
}

fn hint(corner: &mut ChildSpawnerCommands, theme: &Theme) {
    let plate = [
        (1068.0, 653.0),
        (1254.0, 650.0),
        (1249.0, 686.0),
        (1066.0, 688.0),
    ];
    corner.spawn(Panel::quad(plate, INK, Border::PLATE));
    keycap(corner, theme, (1078.0, 657.0), (26.0, 22.0), "T", 16.0);
    corner.spawn(theme.words(
        black(16.0).color(PAPER),
        (1114.0, 675.0),
        "Start the Slimes",
    ));
}

fn show_hint(waves: Res<Waves>, mut known: Local<bool>, hint: Single<&mut Visibility, With<Hint>>) {
    *known |= waves.0;
    hint.into_inner().set_if_neq(match *known {
        true => Visibility::Hidden,
        false => Visibility::Inherited,
    });
}

fn show_while_playing(screen: Res<State<Screen>>, mut hud: Single<&mut Visibility, With<Hud>>) {
    hud.set_if_neq(match **screen {
        Screen::Playing => Visibility::Inherited,
        _ => Visibility::Hidden,
    });
}

pub fn plugin(app: &mut App) {
    app.add_plugins(rush::plugin)
        .add_systems(OnEnter(GameState::Playing), build)
        .add_systems(
            Update,
            (
                show_while_playing,
                (
                    tick,
                    (
                        aim::update,
                        health::update,
                        (
                            items::announce,
                            items::deal_cards,
                            items::fit_message,
                            items::move_cards,
                            items::move_message,
                        )
                            .chain(),
                        rush::update,
                        show_hint,
                        speed::update,
                        stats::update,
                        // A marker has to match this frame's picture, not the last one.
                        (friends::mark, friends::move_markers.after(follow_player)).chain(),
                        friends::show_revive,
                        stats::show_stage,
                        teleporter::update,
                    ),
                    fade,
                )
                    .chain()
                    .run_if(in_state(Screen::Playing)),
            )
                .in_set(Step::Present),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::{Health, KillCount},
        enemy::Run,
        items::{Collected, Inventory, Item},
        player::{LocalPlayer, Player},
        settings::Settings,
        theme,
    };

    #[test]
    fn motion_starts_and_ends_at_rest() {
        assert_eq!(Since::LONG_AGO.pop(1.5, 0.25), 1.0);
        assert_eq!(Since::LONG_AGO.arrive(0.25), 1.0);
        assert!((Since::NOW.pop(1.5, 0.25) - 1.0).abs() < 1e-6);
        assert!(Since::NOW.arrive(0.25).abs() < 1e-6);

        let highest = |motion: fn(Since) -> f32| {
            let moments = (0..=100).map(|step| motion(Since(step as f32 * 0.0025)));
            moments.fold(0.0, f32::max)
        };
        assert!((highest(|since| since.pop(1.5, 0.25)) - 1.5).abs() < 0.01);
        assert!((highest(|since| since.arrive(0.25)) - 1.15).abs() < 0.01);
    }

    #[test]
    fn approaching_takes_as_long_at_any_frame_rate() {
        for fps in [15.0, 60.0, 240.0] {
            let run = |from: f32, to: f32, seconds: f32| {
                let frames = (seconds * fps) as usize;
                (0..frames).fold(from, |value, _| approach(value, to, 0.2, 0.4, 1.0 / fps))
            };
            assert!((run(0.0, 1.0, 0.1) - 0.5).abs() < 0.2);
            assert_eq!(run(0.0, 1.0, 0.3), 1.0);
            assert!((run(1.0, 0.0, 0.2) - 0.5).abs() < 0.01);
            assert_eq!(run(1.0, 0.0, 0.5), 0.0);
        }
    }

    #[test]
    fn it_shows_the_player_on_this_computer() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Font>()
            .init_resource::<UiScale>()
            .init_resource::<Settings>()
            .init_resource::<Run>()
            .add_message::<Collected>()
            .add_plugins(theme::plugin)
            .add_systems(Startup, |mut commands: Commands, theme: Res<Theme>| {
                commands.spawn_empty().with_children(|hud| {
                    stats::build(hud, &theme);
                    health::build(hud, &theme);
                    items::build(hud);
                });
            })
            .add_systems(
                Update,
                (
                    health::update,
                    stats::update,
                    items::announce,
                    items::deal_cards,
                ),
            );
        let mut add = |health: f32, kills: u32, item: Item| {
            let mut inventory = Inventory::default();
            inventory.add(item);
            let state = (Health::full(health), KillCount(kills), inventory);
            app.world_mut().spawn((Player, state)).id()
        };
        let other = add(11.0, 22, Item::ChainSpark);
        let you = add(33.0, 44, Item::QuickTrigger);
        app.world_mut().entity_mut(you).insert(LocalPlayer);
        app.update();

        let shown = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let mut texts = world.query::<&Text>();
            let texts: Vec<_> = texts.iter(world).map(|text| text.0.clone()).collect();
            move |words: &str| texts.iter().any(|text| text == words)
        };
        let now = shown(&mut app);
        assert!(now("33") && now("44"));
        assert!(!now("11") && !now("22"));
        let world = app.world_mut();
        let cards = world.query::<&items::Card>().iter(world).count();
        assert_eq!(cards, 1);

        // Only your own Items are announced.
        let item = Item::VolatileHeart;
        for (by, announced) in [(other, false), (you, true)] {
            app.world_mut().write_message(Collected { by, item });
            assert_eq!(shown(&mut app)(item.name()), announced);
        }
    }
}
