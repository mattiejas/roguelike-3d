//! Small things that both the HUD and the menus are made of: Item cards and keycaps.

use bevy::prelude::*;

use crate::{
    items::Item,
    panel::{Border, Panel},
    theme::{INK, PAPER, Theme, YELLOW, area, black},
};

/// The front of an Item card. It fills its parent, a square with sides of `size`.
pub fn card(parent: &mut ChildSpawnerCommands, theme: &Theme, item: Item, size: f32) {
    let icon = if item.is_rare() {
        parent.spawn(Panel::foil(Vec2::splat(size / 2.0), 0.554 * size));
        0.68 * size
    } else {
        let corners = [
            (1.0, 1.0),
            (size, 0.0),
            (size - 2.0, size),
            (0.0, size - 1.0),
        ];
        let panel = Panel::quad(corners, item.paper(), Border::pen(2.2, 3.0, 4.5, 2.4));
        parent.spawn(panel.split((0.0, 0.72 * size), (size, 0.45 * size), INK.with_alpha(0.1)));
        0.84 * size
    };
    let corner = Vec2::splat((size - icon) / 2.0);
    parent.spawn(theme.image(item.icon(), corner, Vec2::splat(icon)));
}

/// How many copies there are, sticking out over the bottom right corner of a [`card`].
pub fn badge<'a>(
    card: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    copies: u32,
    size: f32,
) -> EntityCommands<'a> {
    let text = format!("x{copies}");
    // Three digits get smaller, so that they don't hide the card.
    let natural = 16.0 + 8.0 * text.len() as f32;
    let width = natural.min(40.0);
    let font = 20.0 * width / natural;
    let mut badge = card.spawn((
        area((size + 7.0 - width, size - 16.0), (width, 22.0)),
        Pickable::IGNORE,
    ));
    badge.with_children(|badge| {
        let corners = [(2.0, 0.0), (width, -2.0), (width - 2.0, 22.0), (0.0, 23.0)];
        let border = Border::pen(2.5, 3.0, 4.0, 2.5);
        badge.spawn(Panel::quad(corners, YELLOW, border));
        badge.spawn(theme.words(
            black(font).centred(),
            (width / 2.0, 11.0 + 0.35 * font),
            text,
        ));
    });
    badge
}

/// A key on the keyboard, with its label in the given font size.
pub fn keycap(
    parent: &mut ChildSpawnerCommands,
    theme: &Theme,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    label: &str,
    size: f32,
) {
    let corners = [
        (x, y),
        (x + width, y - 1.0),
        (x + width - 1.0, y + height),
        (x - 1.0, y + height + 1.0),
    ];
    parent.spawn(Panel::quad(corners, PAPER, Border::KEYCAP));
    let middle = (x + width / 2.0 - 1.0, y + height / 2.0 + 0.36 * size);
    parent.spawn(theme.words(black(size).centred(), middle, label));
}
