//! The settings, the same page from the title and from a paused Run.

use bevy::{ecs::system::SystemParam, prelude::*, ui::ComputedUiRenderTargetInfo};

use super::{
    arrow_key,
    choices::{
        Choice, Does, Selected, button, confirm_clicked, select_hovered, select_pressed, slanted,
    },
    pages::{Motion, frame_time, group, page},
    plate,
};
use crate::{
    flow::{Go, Screen},
    panel::{Border, Panel},
    parts::keycap,
    settings::{Control, Setting, Settings},
    theme::{INK, OFF, PAPER, PINK, SHADE, Theme, YELLOW, YELLOW_PALE, area, black},
};

const OFF_TEXT: Color = Color::srgb_u8(0x7D, 0x71, 0x91);

/// From one row to the next.
const STEP: f32 = 62.0;
/// How far the knob of a slider can travel, and its size.
const TRAVEL: f32 = 286.0;
const KNOB: f32 = 38.0;

/// Behind the selected row.
#[derive(Component)]
pub struct Strip;

/// What to press and drag to move a slider.
#[derive(Component)]
pub struct Track {
    setting: Setting,
    /// Where the knob is. It follows the setting, which moves in steps.
    at: f32,
}

#[cfg(test)]
impl Track {
    pub fn is_for(&self, setting: Setting) -> bool {
        self.setting == setting
    }
}

#[derive(Component)]
pub struct Fill;

/// A skate wheel, which rolls along its track.
#[derive(Component)]
pub struct Knob;

#[derive(Component)]
pub struct Value(Setting);

/// The Off or On side of a switch.
#[derive(Component)]
pub struct Side {
    setting: Setting,
    on: bool,
}

pub fn open(mut commands: Commands, theme: Res<Theme>, settings: Res<Settings>) {
    let theme = &*theme;
    page(&mut commands, Screen::Settings, |page| {
        page.spawn(group(Motion::Skate(Vec2::Y * 200.0).after(0.14, 0.2)))
            .with_child((
                theme.image("title/hero.png", (771.0, 8.0), (300.0, 366.0)),
                UiTransform::from_rotation(Rot2::degrees(5.0)),
            ));
        let from_right = Motion::Slide(Vec2::X * 1100.0).after(0.0, 0.18);
        page.spawn(group(from_right)).with_children(|sheet| {
            let corners = [
                (232.0, 176.0),
                (1066.0, 160.0),
                (1048.0, 664.0),
                (216.0, 672.0),
            ];
            sheet.spawn(Panel::quad(corners, PAPER, Border::SHEET));
            let title = ("SETTINGS", 66.0);
            plate(
                sheet,
                theme,
                (196.0, 110.0),
                (360.0, 86.0),
                YELLOW,
                -2.0,
                title,
            );
            for (index, setting) in Setting::ALL.into_iter().enumerate() {
                row(sheet, theme, &settings, index, setting);
            }
            let back = slanted((262.0, 600.0), (150.0, 46.0), 28.0);
            let go = (Screen::Settings, Setting::ALL.len(), Go::Back);
            button(sheet, theme, go, "Back", &back);

            let hint = black(17.0);
            arrow_key(sheet, theme, (622.0, 609.0), 0.0);
            arrow_key(sheet, theme, (652.0, 609.0), 180.0);
            sheet.spawn(theme.words(hint, (688.0, 628.0), "Choose"));
            arrow_key(sheet, theme, (766.0, 609.0), -90.0);
            arrow_key(sheet, theme, (796.0, 609.0), 90.0);
            sheet.spawn(theme.words(hint, (832.0, 628.0), "Change"));
            keycap(sheet, theme, (914.0, 609.0), (44.0, 26.0), "Esc", 15.0);
            sheet.spawn(theme.words(hint, (968.0, 628.0), "Back"));
        });
    });
}

/// Points inside a row are measured from its label's top left corner.
fn row(
    sheet: &mut ChildSpawnerCommands,
    theme: &Theme,
    settings: &Settings,
    index: usize,
    setting: Setting,
) {
    let choice = Choice {
        screen: Screen::Settings,
        index,
        does: Does::Change(setting),
    };
    let top = 215.0 + STEP * index as f32;
    sheet
        .spawn((choice, area((250.0, top), (782.0, 55.0))))
        .observe(select_hovered)
        .observe(select_pressed)
        .observe(confirm_clicked)
        .with_children(|row| {
            let corners = [(2.0, 3.0), (782.0, 0.0), (778.0, 54.0), (0.0, 55.0)];
            row.spawn((
                Strip,
                Panel::quad(corners, YELLOW_PALE, Border::pen(2.5, 3.0, 4.5, 2.5)),
                Visibility::Hidden,
            ));
            row.spawn(theme.words(black(26.0), (22.0, 38.0), setting.label()));
            match setting.control() {
                Control::Slider { .. } => slider(row, theme, settings, setting),
                Control::Switch => {
                    side(row, theme, setting, false, 390.0);
                    side(row, theme, setting, true, 474.0);
                }
            }
        });
}

fn slider(row: &mut ChildSpawnerCommands, theme: &Theme, settings: &Settings, setting: Setting) {
    let track = Track {
        setting,
        at: settings.position(setting),
    };
    // As wide as the knob can reach.
    row.spawn((
        track,
        area((390.0 - KNOB / 2.0, 9.0), (TRAVEL + KNOB, KNOB)),
    ))
    .observe(|press: On<PointerPress>, slide: Slide| {
        slide.to(press.entity, press.button, press.pointer.position);
    })
    .observe(|drag: On<PointerDrag>, slide: Slide| {
        slide.to(drag.entity, drag.button, drag.pointer.position);
    })
    .with_children(|track| {
        let corners = [(19.0, 11.0), (309.0, 8.0), (305.0, 27.0), (17.0, 29.0)];
        let pen = Border::pen(2.5, 3.0, 5.0, 2.5);
        track.spawn((Fill, Panel::quad(corners, SHADE, pen)));
        track
            .spawn((Knob, disc(KNOB, INK), UiTransform::IDENTITY))
            .with_children(|knob| {
                knob.spawn(centred(30.0, KNOB, PINK));
                knob.spawn(centred(17.0, KNOB, INK));
                knob.spawn(centred(11.0, KNOB, PAPER));
                // Bolts, to see it roll.
                for bolt in 0..3 {
                    let turn = Rot2::turn_fraction(bolt as f32 / 3.0);
                    let at = Vec2::splat(KNOB / 2.0 - 1.5) + turn * Vec2::Y * 11.5;
                    let mut node = disc(3.0, PAPER);
                    node.0.left = px(at.x);
                    node.0.top = px(at.y);
                    knob.spawn(node);
                }
            });
    });
    let style = black(25.0).right();
    row.spawn((Value(setting), theme.words(style, (760.0, 37.0), "")));
}

fn disc(size: f32, color: Color) -> (Node, BackgroundColor, Pickable) {
    let node = Node {
        border_radius: BorderRadius::MAX,
        ..area(Vec2::ZERO, Vec2::splat(size))
    };
    (node, BackgroundColor(color), Pickable::IGNORE)
}

fn centred(size: f32, parent: f32, color: Color) -> impl Bundle {
    let mut disc = disc(size, color);
    disc.0.left = px((parent - size) / 2.0);
    disc.0.top = px((parent - size) / 2.0);
    disc
}

fn side(row: &mut ChildSpawnerCommands, theme: &Theme, setting: Setting, on: bool, x: f32) {
    row.spawn((Side { setting, on }, area((x, 9.0), (72.0, 37.0))))
        .observe(
            |mut click: On<PointerClick>, sides: Query<&Side>, mut settings: ResMut<Settings>| {
                if let Ok(side) = sides.get(click.entity)
                    && click.button == PointerButton::Primary
                {
                    settings.nudge(side.setting, if side.on { 1.0 } else { -1.0 });
                    // The rest of the row would flip it again.
                    click.propagate(false);
                }
            },
        )
        .with_children(|side| {
            let corners = [(3.0, 1.0), (72.0, 0.0), (69.0, 36.0), (0.0, 37.0)];
            side.spawn(Panel::quad(corners, PAPER, Border::BUTTON));
            let text = if on { "On" } else { "Off" };
            side.spawn(theme.words(black(22.0).centred(), (36.0, 27.0), text));
        });
}

/// Moves a slider to where the mouse is.
#[derive(SystemParam)]
struct Slide<'w, 's> {
    settings: ResMut<'w, Settings>,
    ui_scale: Res<'w, UiScale>,
    tracks: Query<
        'w,
        's,
        (
            &'static Track,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static ComputedUiRenderTargetInfo,
        ),
    >,
}

impl Slide<'_, '_> {
    fn to(mut self, track: Entity, button: PointerButton, mouse: Vec2) {
        let Ok((track, node, place, target)) = self.tracks.get(track) else {
            return;
        };
        // Nodes are placed in the window's real pixels. The target's scale also counts how much
        // the page is enlarged to fit the window, but the mouse isn't.
        let mouse = mouse * target.scale_factor() / self.ui_scale.0;
        if let Some(from_middle) = node.normalize_point(*place, mouse)
            && button == PointerButton::Primary
        {
            let position = 0.5 + from_middle.x * (TRAVEL + KNOB) / TRAVEL;
            let mut changed = self.settings.clone();
            changed.move_to(track.setting, position);
            // Every change is saved, so only count real ones.
            self.settings.set_if_neq(changed);
        }
    }
}

pub fn show_rows(
    selected: Res<Selected>,
    rows: Query<(&Choice, &Children)>,
    mut strips: Query<&mut Visibility, With<Strip>>,
) {
    for (choice, parts) in &rows {
        for &part in parts {
            if let Ok(mut strip) = strips.get_mut(part) {
                strip.set_if_neq(match selected.is(choice) {
                    true => Visibility::Inherited,
                    false => Visibility::Hidden,
                });
            }
        }
    }
}

pub fn show_controls(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut tracks: Query<(&mut Track, &Children)>,
    mut fills: Query<&mut Panel, With<Fill>>,
    mut knobs: Query<&mut UiTransform, With<Knob>>,
    mut values: Query<(&Value, &mut Text)>,
    sides: Query<(&Side, &Children)>,
    mut panels: Query<&mut Panel, Without<Fill>>,
    mut texts: Query<&mut TextColor>,
) {
    for (value, mut text) in &mut values {
        text.set_if_neq(Text(settings.shown(value.0)));
    }

    let ease = 1.0 - (-30.0 * frame_time(&time)).exp();
    for (mut track, parts) in &mut tracks {
        let wanted = settings.position(track.setting);
        track.at = match (track.at - wanted).abs() < 0.001 {
            true => wanted,
            false => track.at.lerp(wanted, ease),
        };
        let x = TRAVEL * track.at;
        for &part in parts {
            if let Ok(mut knob) = knobs.get_mut(part) {
                knob.set_if_neq(UiTransform {
                    translation: Val2::px(x, 0),
                    rotation: Rot2::radians(x / (KNOB / 2.0)),
                    ..default()
                });
            } else if let Ok(mut fill) = fills.get_mut(part) {
                let x = x + KNOB / 2.0;
                if fill.split.is_none_or(|split| split.from.x != x) {
                    *fill = fill.clone().split((x, 0.0), (x, KNOB), PINK);
                }
            }
        }
    }

    for (side, parts) in &sides {
        let (fill, border, text) = match settings.is_on(side.setting) == side.on {
            true => (YELLOW, Border::pen(3.0, 3.5, 6.0, 3.0), INK),
            false => (
                PAPER,
                Border::pen(2.0, 2.0, 3.5, 2.0).with_ink(OFF),
                OFF_TEXT,
            ),
        };
        for &part in parts {
            if let Ok(mut panel) = panels.get_mut(part)
                && (panel.fill, panel.border) != (fill, border)
            {
                panel.fill = fill;
                panel.border = border;
            } else if let Ok(mut color) = texts.get_mut(part) {
                color.set_if_neq(TextColor(text));
            }
        }
    }
}
