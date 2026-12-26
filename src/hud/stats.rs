//! The panel with the Run time, your kills and the difficulty.

use bevy::prelude::*;

use super::Since;
use crate::{
    combat::KillCount,
    enemy::{Difficulty, Run},
    panel::{Border, Panel},
    player::LocalPlayer,
    theme::{INK, PAPER, Theme, area, black},
};

/// The outline of a skate wheel that isn't lit yet.
const UNLIT: Color = Color::srgb_u8(0x6A, 0x5F, 0x92);

#[derive(Component)]
pub struct Clock;

#[derive(Component)]
pub struct Kills(u32);

#[derive(Component)]
pub struct KillIcon;

#[derive(Component)]
pub struct Name(Difficulty);

/// The number of the Stage it shows.
#[derive(Component)]
pub struct Stage(u32);

/// One lights up for every difficulty reached.
#[derive(Component)]
pub struct Wheel(Difficulty);

pub fn build(corner: &mut ChildSpawnerCommands, theme: &Theme) {
    build_stage(corner, theme);
    let corners = [(26.0, 25.0), (250.0, 22.0), (242.0, 90.0), (24.0, 89.0)];
    let panel = Panel::quad(corners, PAPER, Border::HUD);
    corner.spawn(panel.split((10.0, 62.0), (260.0, 60.0), INK));
    corner.spawn(theme.image("hud/clock.png", (31.5, 27.0), (31.0, 32.0)));
    corner.spawn((Clock, theme.words(black(35.0), (66.0, 57.0), "")));
    corner.spawn((
        KillIcon,
        Since::LONG_AGO,
        theme.image("hud/kills.png", (161.5, 28.0), (37.0, 30.0)),
        UiTransform::IDENTITY,
    ));
    corner.spawn((
        Kills(0),
        theme.words(black(29.0), (203.0, 56.0), "0"),
        UiTransform::IDENTITY,
    ));

    let now = Difficulty::EasySkate;
    let style = black(17.5).color(now.color());
    corner.spawn((
        Name(now),
        Since::LONG_AGO,
        theme.words(style, (35.0, 81.5), now.name().to_uppercase()),
        UiTransform::IDENTITY,
    ));
    for (index, difficulty) in Difficulty::ALL.into_iter().enumerate() {
        let node = Node {
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::MAX,
            ..area((175.5 + 16.0 * index as f32, 69.0), (13.0, 13.0))
        };
        corner.spawn((
            Wheel(difficulty),
            Since::LONG_AGO,
            node,
            BorderColor::all(UNLIT),
            BackgroundColor(Color::NONE),
            UiTransform::IDENTITY,
        ));
    }
}

/// The tab under the panel, with the number of the Stage.
fn build_stage(corner: &mut ChildSpawnerCommands, theme: &Theme) {
    let corners = [(30.0, 107.0), (121.0, 105.0), (117.0, 130.0), (28.0, 131.0)];
    corner.spawn(Panel::quad(corners, INK, Border::PLATE));
    corner.spawn((
        Stage(0),
        Since::LONG_AGO,
        theme.words(black(17.5).centred().color(PAPER), (74.0, 124.5), ""),
        UiTransform::IDENTITY,
    ));
}

pub fn show_stage(
    run: Res<Run>,
    label: Single<(&mut Stage, &mut Text, &mut Since, &mut UiTransform)>,
) {
    let (mut shown, mut text, mut since, mut place) = label.into_inner();
    if shown.0 != run.stage {
        shown.0 = run.stage;
        text.0 = format!("STAGE {}", run.stage);
        *since = Since::NOW;
    }
    place.set_if_neq(UiTransform::from_scale(Vec2::splat(since.pop(1.4, 0.35))));
}

/// Minutes and seconds.
pub fn clock(seconds: f32) -> String {
    let seconds = seconds as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn update(
    run: Res<Run>,
    killed: Single<&KillCount, With<LocalPlayer>>,
    mut time: Single<&mut Text, With<Clock>>,
    kills: Single<(&mut Kills, &mut Text, &mut UiTransform), Without<Clock>>,
    icon: Single<(&mut Since, &mut UiTransform), (With<KillIcon>, Without<Kills>)>,
    name: Single<
        (
            &mut Name,
            &mut Text,
            &mut TextColor,
            &mut Since,
            &mut UiTransform,
        ),
        (Without<Clock>, Without<Kills>, Without<KillIcon>),
    >,
    mut wheels: Query<
        (
            &Wheel,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Since,
            &mut UiTransform,
        ),
        (Without<Kills>, Without<KillIcon>, Without<Name>),
    >,
) {
    time.set_if_neq(Text(clock(run.seconds)));

    let (mut kills, mut number, mut number_place) = kills.into_inner();
    let (mut since, mut icon_place) = icon.into_inner();
    if kills.0 != killed.0 {
        kills.0 = killed.0;
        number.0 = killed.0.to_string();
        // With more digits it needs some help to stay on the panel.
        number_place.scale = Vec2::splat(match killed.0 {
            0..100 => 1.0,
            100..1000 => 0.78,
            _ => 0.6,
        });
        *since = Since::NOW;
    }
    icon_place.set_if_neq(UiTransform::from_scale(Vec2::splat(since.pop(1.12, 0.15))));

    let (mut shown, mut text, mut color, mut since, mut place) = name.into_inner();
    let now = run.difficulty();
    let before = shown.0;
    if now != before {
        shown.0 = now;
        text.0 = now.name().to_uppercase();
        color.0 = now.color();
        *since = Since::NOW;
    }
    place.set_if_neq(UiTransform::from_scale(Vec2::splat(since.pop(1.4, 0.35))));

    for (wheel, mut fill, mut ring, mut since, mut place) in &mut wheels {
        let (color, border, size) = match wheel.0 <= now {
            true => (now.color(), PAPER, since.progress(0.2)),
            false => (Color::NONE, UNLIT, 1.0),
        };
        if wheel.0 <= now && wheel.0 > before {
            *since = Since::NOW;
        }
        fill.set_if_neq(BackgroundColor(color));
        ring.set_if_neq(BorderColor::all(border));
        place.set_if_neq(UiTransform::from_scale(Vec2::splat(size)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_counts_minutes() {
        assert_eq!(clock(0.0), "00:00");
        assert_eq!(clock(59.99), "00:59");
        assert_eq!(clock(277.0), "04:37");
        assert_eq!(clock(2400.0), "40:00");
    }
}
