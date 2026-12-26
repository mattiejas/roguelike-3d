//! The Items you hold as a row of cards, and the message when you pick one up.

use bevy::{prelude::*, text::TextLayoutInfo};

use super::{Fade, Since};
use crate::{
    items::{Collected, Inventory, Item},
    panel::{Border, Panel, Shape},
    parts,
    player::LocalPlayer,
    theme::{INK, PAPER, Theme, YELLOW, area, black, bold},
};

const CARD: f32 = 56.0;
/// From one card to the next, and from one row to the next.
const STEP: f32 = 70.0;
const PER_ROW: usize = 8;
/// The middle of the last card in the first row.
const LAST: Vec2 = Vec2::new(1218.0, 60.0);

const MESSAGE_IN: f32 = 0.2;
const MESSAGE_STAYS: f32 = 2.5;
const MESSAGE_OUT: f32 = 0.15;
const MESSAGE_RIGHT: f32 = 1254.0;

#[derive(Component)]
pub struct Cards;

#[derive(Component)]
pub struct Card {
    item: Item,
    /// Counted from the left, in the order you found them.
    order: usize,
    copies: u32,
    at: Vec2,
}

#[derive(Component)]
pub struct Badge;

/// Behind the card that the message is about.
#[derive(Component)]
pub struct Highlight;

#[derive(Component)]
pub struct Message {
    item: Item,
}

#[derive(Component)]
pub struct MessagePanel;

#[derive(Component)]
pub struct MessageBurst;

pub fn build(corner: &mut ChildSpawnerCommands) {
    corner.spawn((
        Highlight,
        Panel {
            border: Border::pen(3.0, 3.0, 3.0, 3.0),
            ..Panel::burst(Vec2::ZERO, 41.0, 12, YELLOW)
        },
        Visibility::Hidden,
        UiTransform::IDENTITY,
    ));
    corner.spawn((Cards, area(Vec2::ZERO, Vec2::ZERO), Pickable::IGNORE));
}

/// The middle of a card. The row grows to the left, so the newest is always in the corner.
fn slot(order: usize, cards: usize) -> Vec2 {
    let row = order / PER_ROW;
    let in_row = (cards - row * PER_ROW).min(PER_ROW);
    let from_right = in_row - 1 - order % PER_ROW;
    LAST + STEP * Vec2::new(-(from_right as f32), row as f32)
}

fn spawn_card(cards: &mut ChildSpawnerCommands, theme: &Theme, card: Card) {
    let item = card.item;
    cards
        .spawn((
            card,
            Since::NOW,
            area(Vec2::splat(-CARD / 2.0), Vec2::splat(CARD)),
            Pickable::IGNORE,
            UiTransform::IDENTITY,
        ))
        .with_children(|card| parts::card(card, theme, item, CARD));
}

/// Keep a card for every Item held, with a badge from the second copy on.
pub fn deal_cards(
    mut commands: Commands,
    theme: Res<Theme>,
    inventory: Single<&Inventory, With<LocalPlayer>>,
    row: Single<Entity, With<Cards>>,
    mut cards: Query<(Entity, &mut Card, Option<&Children>)>,
    badges: Query<(), With<Badge>>,
) {
    for (entity, mut card, parts) in &mut cards {
        let copies = inventory.count(card.item);
        if copies != card.copies {
            card.copies = copies;
            for &old in parts.into_iter().flatten().filter(|&&p| badges.contains(p)) {
                commands.entity(old).despawn();
            }
            let mut card = commands.entity(entity);
            card.with_children(|card| {
                let mut badge = parts::badge(card, &theme, copies, CARD);
                badge.insert((Badge, Since::NOW, UiTransform::IDENTITY));
            });
        }
    }

    let held = cards.iter().len();
    let new = Item::ALL.into_iter().filter(|&item| {
        inventory.count(item) > 0 && !cards.iter().any(|(_, card, _)| card.item == item)
    });
    commands.entity(*row).with_children(|row| {
        for (index, item) in new.enumerate() {
            let order = held + index;
            let card = Card {
                item,
                order,
                // Leaves the badge to the next frame, if it gets one.
                copies: 1,
                at: slot(order, order + 1),
            };
            spawn_card(row, &theme, card);
        }
    });
}

pub fn move_cards(
    time: Res<Time>,
    mut cards: Query<(&mut Card, &Since, &mut UiTransform), Without<Badge>>,
    mut badges: Query<(&Since, &mut UiTransform), With<Badge>>,
) {
    let count = cards.iter().len();
    let ease = 1.0 - (-14.0 * time.delta_secs()).exp();
    for (mut card, since, mut place) in &mut cards {
        let slot = slot(card.order, count);
        card.at = match card.at.distance(slot) < 0.1 {
            true => slot,
            false => card.at.lerp(slot, ease),
        };
        place.set_if_neq(UiTransform {
            translation: Val2::px(card.at.x, card.at.y),
            scale: Vec2::splat(since.arrive(0.25)),
            ..default()
        });
    }
    for (since, mut place) in &mut badges {
        place.set_if_neq(UiTransform::from_scale(Vec2::splat(since.pop(1.5, 0.25))));
    }
}

/// Only the latest Item gets a message.
pub fn announce(
    mut commands: Commands,
    theme: Res<Theme>,
    mut collected: MessageReader<Collected>,
    you: Single<Entity, With<LocalPlayer>>,
    cards: Single<Entity, With<Cards>>,
    old: Query<Entity, With<Message>>,
) {
    let yours = collected.read().filter(|collected| collected.by == *you);
    let Some(&Collected { item, .. }) = yours.last() else {
        return;
    };
    old.iter().for_each(|old| commands.entity(old).despawn());
    commands.entity(*cards).with_children(|corner| {
        corner
            .spawn((
                Message { item },
                Since::NOW,
                Fade(1.0),
                area((0.0, 116.0), (0.0, 58.0)),
                Pickable::IGNORE,
                // Until it is known how long the text is.
                Visibility::Hidden,
                UiTransform::IDENTITY,
            ))
            .with_children(|message| {
                let corners = [(0.0, 0.0); 4];
                let border = Border::pen(3.0, 4.0, 6.0, 3.0).with_shadow(5.0);
                message.spawn((MessagePanel, Panel::quad(corners, YELLOW, border)));
                // A Rare Item keeps the foil it has on its card, and says what it is.
                let behind = if item.is_rare() {
                    let corners = [(43.0, -15.0), (138.0, -17.0), (136.0, 5.0), (41.0, 6.0)];
                    message.spawn(Panel::quad(corners, INK, Border::NONE));
                    let style = black(15.0).centred().color(YELLOW);
                    message.spawn(theme.words(style, (89.5, 0.0), "RARE ITEM"));
                    Panel::foil((-6.0, 29.0), 41.0)
                } else {
                    Panel {
                        border: Border::pen(3.0, 3.0, 3.0, 3.0),
                        ..Panel::burst((-6.0, 29.0), 41.0, 13, PAPER)
                    }
                };
                message.spawn((MessageBurst, behind, UiTransform::IDENTITY));
                message.spawn(theme.image(item.icon(), (-34.0, 1.0), (56.0, 56.0)));
                message.spawn(theme.words(black(24.0), (46.0, 28.0), item.name()));
                message.spawn(theme.words(bold(17.0), (45.0, 47.0), item.description()));
            });
    });
}

/// Fit the panel around the text once that has been laid out.
pub fn fit_message(
    message: Option<Single<(&Children, &mut Node, &mut Visibility), With<Message>>>,
    lines: Query<&TextLayoutInfo>,
    mut panels: Query<&mut Panel, With<MessagePanel>>,
) {
    let Some(message) = message else { return };
    let (parts, mut node, mut visible) = message.into_inner();
    let longest = lines
        .iter_many(parts)
        .flatten()
        .filter(|line| line.scale_factor > 0.0)
        .map(|line| line.size.x / line.scale_factor)
        .fold(0.0, f32::max);
    let width = longest + 78.0;
    if longest == 0.0 || node.width == px(width) {
        return;
    }
    node.width = px(width);
    node.left = px(MESSAGE_RIGHT - width);
    visible.set_if_neq(Visibility::Inherited);
    for &part in parts {
        if let Ok(mut panel) = panels.get_mut(part) {
            let corners = [(0.0, 3.0), (width, 0.0), (width - 5.0, 56.0), (-8.0, 58.0)];
            panel.shape = Shape::Quad(corners.map(Vec2::from));
        }
    }
}

pub fn move_message(
    mut commands: Commands,
    message: Option<Single<(Entity, &Message, &Since, &mut Fade, &mut UiTransform)>>,
    mut burst: Query<&mut UiTransform, (With<MessageBurst>, Without<Message>)>,
    highlight: Single<
        (&mut Visibility, &mut UiTransform),
        (With<Highlight>, Without<Message>, Without<MessageBurst>),
    >,
    cards: Query<&Card>,
) {
    let (mut visible, mut highlight) = highlight.into_inner();
    let Some(message) = message else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    let (entity, message, since, mut fade, mut place) = message.into_inner();
    let arrived = since.arrive(MESSAGE_IN);
    let gone = ((since.0 - MESSAGE_IN - MESSAGE_STAYS) / MESSAGE_OUT).clamp(0.0, 1.0);
    if gone == 1.0 {
        commands.entity(entity).despawn();
    }
    fade.set_if_neq(Fade(1.0 - gone));
    place.set_if_neq(UiTransform::from_xy(
        px(60.0 * (1.0 - arrived + gone)),
        px(0),
    ));
    for mut burst in &mut burst {
        let turn = Rot2::degrees(-20.0 * (1.0 - arrived));
        burst.set_if_neq(UiTransform::from_rotation(turn));
    }

    let Some(card) = cards.iter().find(|card| card.item == message.item) else {
        return;
    };
    visible.set_if_neq(Visibility::Inherited);
    highlight.set_if_neq(UiTransform {
        translation: Val2::px(card.at.x, card.at.y),
        scale: Vec2::splat(arrived * (1.0 - gone)),
        ..default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_items_join_on_the_right() {
        assert_eq!(slot(0, 1), LAST);
        assert_eq!(slot(0, 3), LAST - Vec2::X * 2.0 * STEP);
        assert_eq!(slot(2, 3), LAST);
    }

    #[test]
    fn the_ninth_item_starts_a_second_row() {
        assert_eq!(slot(7, 8), LAST);
        assert_eq!(slot(7, 9), LAST, "the first row stays where it is");
        assert_eq!(slot(8, 9), LAST + Vec2::Y * STEP);
        assert_eq!(slot(8, 11), LAST + Vec2::new(-2.0 * STEP, STEP));
    }
}
