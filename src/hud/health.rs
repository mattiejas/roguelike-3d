//! The health meter: a strip that tears off where your health ends.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::Since;
use crate::{
    combat::Health,
    panel::{Border, Panel},
    player::LocalPlayer,
    theme::{INK, PAPER, RED, RED_DARK, RED_LIGHT, Theme, black},
};

/// Below this share of your health, the heart beats.
const LOW: f32 = 0.3;

/// The torn strip, which follows the real health with a short delay.
#[derive(Component)]
pub struct Meter {
    shown: f32,
    /// The real health a frame ago.
    before: f32,
}

#[derive(Component)]
pub struct Number;

/// Counts how long health has been low.
#[derive(Component)]
pub struct Heart(f32);

pub fn build(corner: &mut ChildSpawnerCommands, theme: &Theme) {
    let corners = [(52.0, 645.0), (330.0, 640.0), (321.0, 686.0), (50.0, 688.0)];
    let border = Border::pen(3.0, 4.0, 6.0, 3.0).with_shadow(5.0);
    corner.spawn(Panel::quad(corners, INK, border));
    let corners = [
        (143.0, 646.0),
        (326.0, 643.0),
        (318.0, 684.0),
        (143.0, 684.0),
    ];
    let strip = Panel::quad(corners, RED, Border::pen(0.0, 0.0, 0.0, 0.0));
    corner.spawn((
        Meter {
            shown: 1.0,
            before: 0.0,
        },
        strip.bar(1.0, RED_DARK, RED_LIGHT),
    ));
    corner.spawn((
        Number,
        theme.words(black(36.0).centred().color(PAPER), (114.0, 677.0), ""),
        UiTransform::IDENTITY,
    ));
    corner.spawn((
        Heart(0.0),
        Since::LONG_AGO,
        theme.image("hud/heart.png", (13.5, 632.0), (73.0, 64.0)),
        UiTransform::IDENTITY,
    ));
}

pub fn update(
    time: Res<Time>,
    health: Single<&Health, With<LocalPlayer>>,
    meter: Single<(&mut Meter, &mut Panel)>,
    number: Single<(&mut Text, &mut TextColor, &mut UiTransform), With<Number>>,
    heart: Single<(&mut Heart, &mut Since, &mut UiTransform), Without<Number>>,
) {
    let (mut meter, mut strip) = meter.into_inner();
    let (mut heart, mut hurt, mut heart_place) = heart.into_inner();
    if health.current < meter.before {
        *hurt = Since::NOW;
    }
    meter.before = health.current;

    // Nearly there after 0.12 seconds.
    let share = health.current / health.max;
    let ease = 1.0 - (-time.delta_secs() / 0.05).exp();
    meter.shown += (share - meter.shown) * ease;
    if (share - meter.shown).abs() < 0.001 {
        meter.shown = share;
    }
    if let Some(bar) = &strip.bar
        && bar.value != meter.shown
        && let Some(bar) = &mut strip.bar
    {
        bar.value = meter.shown;
    }

    let (mut text, mut color, mut place) = number.into_inner();
    let whole = health.current.ceil();
    text.set_if_neq(Text(whole.to_string()));
    color.set_if_neq(TextColor(match hurt.0 < 0.1 {
        true => RED_LIGHT,
        false => PAPER,
    }));
    let size = if whole < 100.0 { 1.0 } else { 0.83 };
    place.set_if_neq(UiTransform::from_scale(Vec2::splat(size)));

    heart.0 = match share < LOW {
        true => heart.0 + time.delta_secs(),
        false => 0.0,
    };
    let beat = (heart.0 / 0.7 * PI).sin().powi(2);
    let calm = 1.0 - hurt.progress(0.2);
    let shake = match calm > 0.0 {
        true => 4.0 * calm * Vec2::new((hurt.0 * 14.0 * TAU).cos(), (hurt.0 * 9.0 * TAU).sin()),
        false => Vec2::ZERO,
    };
    heart_place.set_if_neq(UiTransform {
        translation: Val2::px(shake.x, shake.y),
        scale: Vec2::splat(1.0 + 0.12 * beat),
        ..default()
    });
}
