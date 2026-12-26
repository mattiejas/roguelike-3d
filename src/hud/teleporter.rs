//! At the top centre: how far the Teleporter is charged, and what you can do about it.

use bevy::prelude::*;

use crate::{
    combat::Downed,
    enemy::Run,
    panel::{Bar, Border, Panel},
    parts::keycap,
    player::LocalPlayer,
    teleporter::{Charge, Teleporter, in_reach, may_group_leave},
    theme::{
        BLUE, BLUE_DARK, BLUE_LIGHT, DESIGN, INK, ORANGE, ORANGE_DARK, PAPER, Theme, YELLOW, area,
        black,
    },
};

/// How far the line moves up when there is no meter above it.
const NO_METER: f32 = -52.0;

#[derive(Component)]
pub struct Meter;

#[derive(Component)]
pub struct Strip;

#[derive(Component)]
pub struct Share;

/// What there is to do or know, under the meter.
#[derive(Component)]
pub struct Line;

#[derive(Component)]
pub struct Words;

/// Shows when the key does something.
#[derive(Component)]
pub struct Key;

/// A group of parts that comes and goes together.
fn group() -> impl Bundle {
    (
        area(Vec2::ZERO, DESIGN),
        Pickable::IGNORE,
        Visibility::Hidden,
        UiTransform::IDENTITY,
    )
}

pub fn build(hud: &mut ChildSpawnerCommands, theme: &Theme) {
    // The design's picture, centred against the top of the window.
    let node = Node {
        left: percent(50),
        margin: UiRect::left(px(-DESIGN.x / 2.0)),
        ..area(Vec2::ZERO, DESIGN)
    };
    hud.spawn((node, Pickable::IGNORE)).with_children(|top| {
        top.spawn((Meter, group())).with_children(|meter| {
            let corners = [(492.0, 24.0), (790.0, 21.0), (784.0, 64.0), (490.0, 66.0)];
            meter.spawn(Panel::quad(corners, INK, Border::HUD));
            let corners = [(497.0, 29.0), (784.0, 26.5), (779.0, 59.0), (495.0, 60.5)];
            let strip = Panel::quad(corners, BLUE, Border::NONE);
            meter.spawn((Strip, strip.bar(0.0, BLUE_DARK, BLUE_LIGHT)));
            let style = black(23.0).centred();
            meter.spawn((Share, theme.words(style, (638.0, 52.5), "")));
        });
        top.spawn((Line, group())).with_children(|line| {
            let corners = [(518.0, 77.0), (764.0, 75.0), (759.0, 104.0), (515.0, 105.0)];
            line.spawn(Panel::quad(corners, INK, Border::PLATE));
            line.spawn((Key, group())).with_children(|key| {
                keycap(key, theme, (525.0, 79.5), (24.0, 20.0), "E", 15.0);
            });
            let style = black(16.0).centred().color(PAPER);
            line.spawn((
                Words,
                theme.words(style, (639.0, 96.0), ""),
                UiTransform::IDENTITY,
            ));
        });
    });
}

/// The line, if there is one, and whether it is about the key.
fn line(
    teleporter: &Teleporter,
    near: bool,
    downed: bool,
    may_leave: bool,
    stage: u32,
) -> Option<(String, bool)> {
    let (inside, living) = (teleporter.inside, teleporter.living);
    let crowd = Some((format!("{inside} of {living} in the Zone"), false));
    match teleporter.charge {
        Charge::Off => near.then(|| ("Switch on the Teleporter".into(), true)),
        // Lying there, all you can do is wait for the others.
        _ if downed => crowd,
        _ if may_leave && near => Some((format!("Go to Stage {}", stage + 1), true)),
        _ if may_leave => Some(("Leave when you like".into(), false)),
        _ if teleporter.inside == 0 => Some(("Get inside the Zone".into(), false)),
        _ => crowd,
    }
}

fn shown(yes: bool) -> Visibility {
    match yes {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    }
}

pub fn update(
    run: Res<Run>,
    you: Single<(&Transform, Has<Downed>), With<LocalPlayer>>,
    teleporters: Query<(&Transform, &Teleporter)>,
    all: Query<&Teleporter>,
    mut groups: ParamSet<(
        Single<&mut Visibility, With<Meter>>,
        Single<(&mut Visibility, &mut UiTransform), With<Line>>,
        Single<&mut Visibility, With<Key>>,
    )>,
    mut strip: Single<&mut Panel, With<Strip>>,
    mut share: Single<&mut Text, With<Share>>,
    words: Single<(&mut Text, &mut UiTransform), (With<Words>, Without<Share>, Without<Line>)>,
) {
    let (you, downed) = *you;
    let teleporter = teleporters.iter().next();
    let on = teleporter.filter(|(_, teleporter)| teleporter.charge != Charge::Off);
    groups.p0().set_if_neq(shown(on.is_some()));
    if let Some((_, teleporter)) = on {
        let (value, text) = match teleporter.charge {
            Charge::Charging(charge) => {
                let percent = (charge * 100.0) as u32;
                (charge, format!("TELEPORTER {percent}%"))
            }
            _ => (1.0, "CHARGED".into()),
        };
        let paused = teleporter.inside == 0 && value < 1.0;
        let (fill, dark, light) = match paused {
            true => (ORANGE, ORANGE_DARK, YELLOW),
            false => (BLUE, BLUE_DARK, BLUE_LIGHT),
        };
        // Every change is painted again, so only touch it when there is one.
        if strip.fill != fill || strip.bar.is_some_and(|bar| bar.value != value) {
            strip.fill = fill;
            if let Some(bar) = &mut strip.bar {
                *bar = Bar { value, dark, light };
            }
        }
        share.set_if_neq(Text(text));
    }

    let line = teleporter.and_then(|(place, teleporter)| {
        let near = !downed && in_reach(you.translation, place.translation);
        line(teleporter, near, downed, may_group_leave(all), run.stage)
    });
    let key = line.as_ref().is_some_and(|(_, key)| *key);
    {
        let mut group = groups.p1();
        let (visibility, place) = &mut *group;
        visibility.set_if_neq(shown(line.is_some()));
        let up = if on.is_some() { 0.0 } else { NO_METER };
        place.set_if_neq(UiTransform::from_translation(Val2::px(0.0, up)));
    }
    groups.p2().set_if_neq(shown(key));
    if let Some((text, _)) = line {
        let (mut words, mut place) = words.into_inner();
        words.set_if_neq(Text(text));
        // Make room for the key.
        let aside = if key { 14.0 } else { 0.0 };
        place.set_if_neq(UiTransform::from_translation(Val2::px(aside, 0.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_you_can_do() {
        let says = |charge: Charge, inside: usize, near: bool| {
            let teleporter = Teleporter {
                charge,
                inside,
                living: 4,
            };
            line(&teleporter, near, false, charge == Charge::Full, 1)
        };
        let key = |text: &str| Some((text.to_string(), true));
        let only = |text: &str| Some((text.to_string(), false));
        assert_eq!(says(Charge::Off, 0, false), None, "still to be found");
        assert_eq!(says(Charge::Off, 1, true), key("Switch on the Teleporter"));
        let charging = Charge::Charging(0.5);
        assert_eq!(says(charging, 2, true), only("2 of 4 in the Zone"));
        assert_eq!(says(charging, 0, false), only("Get inside the Zone"));
        assert_eq!(says(Charge::Full, 0, false), only("Leave when you like"));
        assert_eq!(says(Charge::Full, 1, true), key("Go to Stage 2"));

        // Downed, there is nothing you can do yourself.
        for (charge, inside, words) in [
            (Charge::Off, 0, None),
            (charging, 0, only("0 of 3 in the Zone")),
            (Charge::Full, 2, only("2 of 3 in the Zone")),
        ] {
            let teleporter = Teleporter {
                charge,
                inside,
                living: 3,
            };
            let may_leave = charge == Charge::Full;
            assert_eq!(line(&teleporter, false, true, may_leave, 1), words);
        }
    }
}
