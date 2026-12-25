//! The death screen: what happened, how far you got, and straight back in.

use bevy::prelude::*;

use super::{
    choices::{button, slanted},
    pages::{Motion, Page, group, page},
};
use crate::{
    combat::KillCount,
    enemy::Run,
    flow::{Go, Screen},
    hud::clock,
    items::{Inventory, Item},
    panel::{Border, Panel},
    parts::{badge, card, keycap},
    player::LocalPlayer,
    rng::Rng,
    theme::{INK, ORANGE, ORANGE_DARK, PAPER, PENCIL, SHADE, Theme, YELLOW, area, black, bold},
};

const LAST_WORDS: [&str; 5] = [
    "The floor won this one.",
    "Gravity 1, you 0.",
    "The Slimes send their regards.",
    "Nice helmet. It's theirs now.",
    "That's what knee pads are for.",
];

/// How long Run time and Kills take to count up.
const COUNT_TIME: f32 = 0.5;

#[derive(Component)]
pub enum Count {
    Time(f32),
    Kills(u32),
}

impl Count {
    fn shown(&self, progress: f32) -> String {
        match self {
            Count::Time(seconds) => clock(seconds * progress),
            Count::Kills(kills) => format!("{:.0}", *kills as f32 * progress),
        }
    }
}

pub fn count_up(pages: Query<&Page>, mut counts: Query<(&Count, &mut Text)>) {
    let Some(page) = pages.iter().find(|page| page.screen == Screen::Dead) else {
        return;
    };
    for (count, mut text) in &mut counts {
        text.set_if_neq(Text(count.shown((page.age / COUNT_TIME).min(1.0))));
    }
}

pub fn open(
    mut commands: Commands,
    theme: Res<Theme>,
    run: Res<Run>,
    mut rng: ResMut<Rng>,
    player: Single<(&Inventory, &KillCount), With<LocalPlayer>>,
) {
    let (inventory, kills) = *player;
    let theme = &*theme;
    let words = LAST_WORDS[(rng.unit() * LAST_WORDS.len() as f32) as usize];
    page(&mut commands, Screen::Dead, |page| {
        page.spawn(group(Motion::Drop(40.0).after(0.0, 0.25)))
            .with_children(|picture| {
                let corners = [(40.0, 92.0), (700.0, 66.0), (648.0, 664.0), (30.0, 672.0)];
                picture.spawn(
                    Panel::quad(corners, YELLOW, Border::PAGE)
                        .rays((350.0, 420.0), 12.0, Color::srgb_u8(0xFF, 0xDB, 0x66))
                        .split((20.0, 600.0), (720.0, 580.0), ORANGE)
                        .dots(590.0, 680.0, ORANGE_DARK),
                );
                picture.spawn(theme.image("title/crash.png", (56.0, 281.0), (617.0, 363.0)));
            });
        page.spawn((
            Motion::Slam.after(0.08, 0.15),
            theme.image("title/faceplant.png", (41.0, 4.0), (655.0, 184.0)),
            UiTransform::IDENTITY,
        ));

        let from_right = Vec2::X * 620.0;
        page.spawn(group(Motion::Slide(from_right).after(0.0, 0.2)))
            .with_children(|sheet| {
                let corners = [
                    (738.0, 112.0),
                    (1240.0, 94.0),
                    (1228.0, 436.0),
                    (702.0, 446.0),
                ];
                sheet.spawn(Panel::quad(corners, PAPER, Border::SHEET));
                let corners = [
                    (756.0, 84.0),
                    (1112.0, 74.0),
                    (1104.0, 118.0),
                    (752.0, 124.0),
                ];
                sheet.spawn(Panel::quad(corners, INK, Border::PLATE.with_halo(4.0)));
                // The longest one has to stay on the plate.
                let size = (640.0 / words.len() as f32).min(25.0);
                let style = black(size).centred().color(PAPER);
                sheet.spawn((
                    theme.words(style, (932.0, 109.0), words),
                    UiTransform::from_rotation(Rot2::degrees(-1.0)),
                ));
                score(sheet, theme, &run, kills.0);
                items(sheet, theme, inventory);
            });

        page.spawn(group(Motion::Slide(from_right).after(0.05, 0.2)))
            .with_children(|buttons| {
                let again = slanted((702.0, 480.0), (494.0, 86.0), 46.0);
                let go = (Screen::Dead, 0, Go::Play);
                button(buttons, theme, go, "Skate again", &again)
                    .with_children(|b| keycap(b, theme, (422.0, 26.0), (34.0, 32.0), "R", 20.0));
                let quit = slanted((700.0, 598.0), (274.0, 56.0), 32.0);
                let go = (Screen::Dead, 1, Go::Title);
                button(buttons, theme, go, "Quit to title", &quit);
            });
    });
}

fn score(sheet: &mut ChildSpawnerCommands, theme: &Theme, run: &Run, kills: u32) {
    // Long numbers get smaller, so they stay between their icon and the next line.
    let fitted = |count: &Count, room: f32| {
        let length = count.shown(1.0).len() as f32;
        black((room / length).min(44.0))
    };
    let time = Count::Time(run.seconds);
    let kills = Count::Kills(kills);
    sheet.spawn(theme.image("hud/clock.png", (756.5, 156.0), (47.0, 48.0)));
    let style = fitted(&time, 220.0);
    sheet.spawn((time, theme.words(style, (808.0, 196.0), "")));
    sheet.spawn(theme.words(bold(18.0), (810.0, 222.0), "Run time"));
    sheet.spawn(theme.image("hud/kills.png", (944.0, 161.0), (52.0, 43.0)));
    let style = fitted(&kills, 105.0);
    sheet.spawn((kills, theme.words(style, (999.0, 196.0), "")));
    sheet.spawn(theme.words(bold(18.0), (1001.0, 222.0), "Kills"));
    let difficulty = run.difficulty();
    let plate = [
        (1080.0, 163.0),
        (1213.0, 160.0),
        (1210.0, 200.0),
        (1078.0, 202.0),
    ];
    sheet.spawn(Panel::quad(plate, INK, Border::NONE));
    let style = black(18.0).centred().color(difficulty.color());
    let name = difficulty.name().to_uppercase();
    sheet.spawn(theme.words(style, (1145.0, 187.5), name));
    sheet.spawn(theme.words(bold(18.0), (1082.0, 222.0), "Difficulty"));

    let mut rule = |from, to, width| {
        sheet.spawn(Panel::rule(from, to, width, SHADE));
    };
    rule((930.0, 152.0), (925.0, 230.0), 2.5);
    rule((1069.0, 148.0), (1064.0, 226.0), 2.5);
    rule((738.0, 252.0), (1210.0, 244.0), 3.0);
}

fn items(sheet: &mut ChildSpawnerCommands, theme: &Theme, inventory: &Inventory) {
    let held = Item::ALL.map(|item| (item, inventory.count(item)));
    let summary = match held.iter().map(|(_, copies)| copies).sum() {
        0 => "No Items. Bold.".into(),
        1 => "1 Item collected".into(),
        all => format!("{all} Items collected"),
    };
    sheet.spawn(theme.words(black(23.0), (744.0, 288.0), summary));

    if held.iter().all(|&(_, copies)| copies == 0) {
        // Where they would have been.
        for index in 0..3 {
            let (x, y) = (746.0 + 106.0 * index as f32, 312.0 - 2.0 * index as f32);
            let corners = [
                (x + 1.0, y + 1.0),
                (x + 82.0, y),
                (x + 80.0, y + 82.0),
                (x, y + 81.0),
            ];
            let pencil = Border::pen(2.0, 2.0, 2.5, 2.0).with_ink(PENCIL);
            sheet.spawn(Panel::quad(corners, PAPER, pencil).bar(0.0, PENCIL, PENCIL));
        }
    }

    let held = held.into_iter().filter(|&(_, copies)| copies > 0);
    let (size, step) = match held.clone().count() {
        0..=4 => (82.0, 106.0),
        _ => (56.0, 70.0),
    };
    for (index, (item, copies)) in held.enumerate() {
        let index = index as f32;
        let at = Vec2::new(746.0 + step * index, 312.0 - 2.0 * index);
        sheet
            .spawn((area(at, Vec2::splat(size)), Pickable::IGNORE))
            .with_children(|slot| {
                card(slot, theme, item, size);
                if copies > 1 {
                    badge(slot, theme, copies, size);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_ends_at_the_real_score() {
        let (time, kills) = (Count::Time(372.9), Count::Kills(1048));
        assert_eq!(
            (time.shown(0.0), kills.shown(0.0)),
            ("00:00".into(), "0".into())
        );
        assert_eq!(
            (time.shown(1.0), kills.shown(1.0)),
            ("06:12".into(), "1048".into())
        );
    }
}
