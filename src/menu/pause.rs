//! The pause menu, with the controls next to it.

use bevy::prelude::*;

use super::{
    choices::{button, slanted},
    key_hints, menu_panel,
    pages::{Motion, group, page},
    plate,
};
use crate::{
    flow::{Go, Screen},
    panel::{Border, Panel},
    parts::keycap,
    theme::{PAPER, PINK, SHADE, Theme, YELLOW, black, bold},
};

pub fn open(mut commands: Commands, theme: Res<Theme>) {
    let theme = &*theme;
    page(&mut commands, Screen::Pause, |page| {
        let from_left = Motion::Slide(Vec2::X * -560.0).after(0.0, 0.18);
        page.spawn(group(from_left)).with_children(|menu| {
            let corners = [(62.0, 58.0), (520.0, 40.0), (454.0, 672.0), (50.0, 680.0)];
            menu.spawn(menu_panel(corners, Border::PAGE, (40.0, 200.0)));
            let (at, size) = ((34.0, 76.0), (400.0, 112.0));
            plate(menu, theme, at, size, YELLOW, -3.0, ("PAUSED", 88.0));
            let buttons = [
                ("Resume", Go::Back, (86.0, 232.0), (344.0, 78.0), 42.0),
                ("Settings", Go::Settings, (92.0, 338.0), (274.0, 56.0), 32.0),
                ("Restart Run", Go::Play, (90.0, 420.0), (274.0, 56.0), 32.0),
                (
                    "Quit to title",
                    Go::Title,
                    (88.0, 502.0),
                    (284.0, 56.0),
                    32.0,
                ),
            ];
            for (index, (label, go, at, size, text)) in buttons.into_iter().enumerate() {
                let look = slanted(at, size, text);
                button(menu, theme, (Screen::Pause, index, go), label, &look);
            }
            key_hints(menu, theme, (88.0, 612.0));
        });

        // He looks over the edge of the sheet.
        page.spawn(group(Motion::Skate(Vec2::Y * 230.0).after(0.14, 0.2)))
            .with_child((
                theme.image("title/hero.png", (744.0, 14.0), (336.0, 411.0)),
                UiTransform::from_rotation(Rot2::degrees(4.0)),
            ));
        let from_right = Motion::Slide(Vec2::X * 760.0).after(0.0, 0.18);
        page.spawn(group(from_right))
            .with_children(|sheet| controls(sheet, theme));
    });
}

fn controls(sheet: &mut ChildSpawnerCommands, theme: &Theme) {
    let corners = [
        (574.0, 226.0),
        (1226.0, 214.0),
        (1204.0, 664.0),
        (540.0, 672.0),
    ];
    sheet.spawn(Panel::quad(corners, PAPER, Border::SHEET));
    let title = ("How to skate", 28.0);
    plate(
        sheet,
        theme,
        (600.0, 200.0),
        (212.0, 48.0),
        PINK,
        -1.0,
        title,
    );

    for (index, key) in ["W", "A", "S", "D"].into_iter().enumerate() {
        let x = 604.0 + 40.0 * index as f32;
        keycap(sheet, theme, (x, 276.0), (32.0, 30.0), key, 17.0);
    }
    keycap(sheet, theme, (603.0, 344.0), (154.0, 30.0), "Space", 17.0);
    sheet.spawn(theme.image("hud/mouse_move.png", (644.0, 404.0), (72.0, 48.0)));
    sheet.spawn(theme.image("hud/mouse_left.png", (643.0, 459.0), (53.0, 55.0)));
    keycap(sheet, theme, (660.0, 540.0), (36.0, 30.0), "T", 17.0);
    keycap(sheet, theme, (650.0, 606.0), (56.0, 30.0), "Esc", 17.0);

    let rows = [
        (276.0, "Skate", ""),
        (338.0, "Jump", "Hold it at a wall to ride, let go to leap"),
        (412.0, "Aim", ""),
        (474.0, "Shoot", ""),
        (534.0, "Slimes on or off", "Only here in the playground"),
        (600.0, "Pause", "And back again"),
    ];
    for (y, label, more) in rows {
        let baseline = y + if more.is_empty() { 24.0 } else { 17.0 };
        sheet.spawn(theme.words(black(24.0), (812.0, baseline), label));
        sheet.spawn(theme.words(bold(18.0), (812.0, y + 38.0), more));
    }
    for y in [328.0, 398.0, 460.0, 524.0, 590.0] {
        sheet.spawn(Panel::rule((600.0, y), (1180.0, y - 3.0), 2.0, SHADE));
    }
}
