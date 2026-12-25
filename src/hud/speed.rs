//! Your speed, as a number and as a WHOOSH that gets inked in letter by letter.

use bevy::prelude::*;

use super::{Since, approach};
use crate::{
    panel::{Border, Panel},
    player::{LocalPlayer, Velocity},
    settings::{Setting, Settings},
    skate,
    theme::{DESIGN, INK, PAPER, Theme, YELLOW, black},
};

/// The middle of each letter of WHOOOOOOSH.
const LETTERS: [(f32, f32); 10] = [
    (148.0, 599.0),
    (174.0, 598.0),
    (200.0, 597.0),
    (228.0, 596.0),
    (256.0, 595.0),
    (287.0, 595.0),
    (318.0, 594.0),
    (351.0, 593.0),
    (382.0, 592.0),
    (414.0, 591.0),
];
/// One letter in the image. The first row is inked, the second pencilled in.
const CELL: Vec2 = Vec2::new(128.0, 144.0);
/// Speed per letter, in m/s.
const PER_LETTER: f32 = 3.0;
/// The word only shows while you move.
const MOVING: f32 = 1.0;
/// Where the word starts, and where it ends at the normal HUD size.
const WORD_LEFT: Vec2 = Vec2::new(126.0, 598.0);
const WORD_RIGHT: f32 = 440.0;
const WORD_TOP: f32 = 560.0;
/// Roughly how far the Skater reaches to the side, in metres, at heights from feet to helmet.
const SKATER: [(f32, f32); 5] = [
    (0.0, 0.35),
    (0.25, 0.4),
    (0.5, 0.6),
    (0.75, 0.6),
    (1.0, 0.4),
];

/// The number, and what of the word next to it is there.
#[derive(Component, Default)]
pub struct Speed {
    inked: usize,
    pencil: f32,
    /// How visible the word is, given whether there is room for it.
    shown: f32,
}

#[derive(Component)]
pub struct Letter(usize);

pub fn build(corner: &mut ChildSpawnerCommands, theme: &Theme) {
    let corners = [(28.0, 574.0), (122.0, 570.0), (116.0, 616.0), (26.0, 618.0)];
    corner.spawn(Panel::quad(corners, INK, Border::PLATE));
    corner.spawn((
        Speed::default(),
        theme.words(black(39.0).right().color(PAPER), (83.0, 607.0), "0"),
        UiTransform::IDENTITY,
    ));
    let unit = black(14.5).color(YELLOW);
    corner.spawn(theme.words(unit, (87.0, 592.0), "km"));
    corner.spawn(theme.words(unit, (87.0, 607.0), "/h"));

    for (index, centre) in LETTERS.into_iter().enumerate() {
        let size = CELL / 2.0;
        corner.spawn((
            Letter(index),
            Since::LONG_AGO,
            theme.image("hud/whoosh.png", Vec2::from(centre) - size / 2.0, size),
            ZIndex(0),
            UiTransform::IDENTITY,
        ));
    }
}

/// How many letters are inked, given how many there were. They go out a little below the
/// speed where they came on, so that none of them flickers.
fn inked(mut letters: usize, speed: f32) -> usize {
    let comes_on = |letter: usize| (PER_LETTER * letter as f32).max(MOVING);
    while letters < LETTERS.len() && speed > comes_on(letters) {
        letters += 1;
    }
    while letters > 0 && speed < comes_on(letters - 1) - 0.5 {
        letters -= 1;
    }
    letters
}

/// How much to shrink the word on a larger HUD, so that it still ends in the same place.
fn word_size(hud_size: f32) -> f32 {
    let room = WORD_RIGHT / hud_size.max(1.0) - WORD_LEFT.x;
    room / (WORD_RIGHT - WORD_LEFT.x)
}

/// Whether the word stays clear of the Skater, who fills much of the view when a wall pushes the
/// camera in.
fn has_room(eye: &Transform, view: &PerspectiveProjection, feet: Vec3, hud_size: f32) -> bool {
    // Everything in heights of the window, to the right of and up from its middle.
    let fit = (view.aspect_ratio / DESIGN.x).min(1.0 / DESIGN.y);
    let right = WORD_RIGHT * hud_size.min(1.0) * fit - view.aspect_ratio / 2.0;
    let top = (DESIGN.y - WORD_TOP) * hud_size * fit - 0.5;
    SKATER.into_iter().all(|(height, reach)| {
        let part = feet + Vec3::Y * height * skate::HEIGHT;
        let local = eye.rotation.inverse() * (part - eye.translation);
        let picture = 2.0 * (view.fov / 2.0).tan() * -local.z;
        // Next to the camera or behind it, it can be anywhere.
        picture > 0.1 && (local.y / picture > top || (local.x - reach) / picture > right)
    })
}

pub fn update(
    time: Res<Time>,
    settings: Res<Settings>,
    player: Single<(&Transform, &Velocity), With<LocalPlayer>>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    number: Single<(&mut Speed, &mut Text, &mut UiTransform)>,
    mut letters: Query<
        (
            &Letter,
            &mut Since,
            &mut ImageNode,
            &mut ZIndex,
            &mut UiTransform,
        ),
        Without<Speed>,
    >,
) {
    let (player, velocity) = *player;
    let speed = velocity.0.length();
    let shown = (speed * 3.6).round();
    let (mut word, mut text, mut place) = number.into_inner();
    text.set_if_neq(Text(shown.to_string()));
    let size = if shown < 100.0 { 1.0 } else { 0.78 };
    place.set_if_neq(UiTransform::from_scale(Vec2::splat(size)));

    let before = word.inked;
    word.inked = inked(before, speed);
    let there = if word.inked > 0 { 1.0 } else { 0.0 };
    word.pencil = approach(word.pencil, there, 0.3, 0.3, time.delta_secs());
    let hud_size = settings.get(Setting::HudSize) / 100.0;
    let room = match *camera {
        (eye, Projection::Perspective(view)) => has_room(eye, view, player.translation, hud_size),
        _ => true,
    };
    let room = if room { 1.0 } else { 0.0 };
    word.shown = approach(word.shown, room, 0.2, 0.1, time.delta_secs());
    let word_size = word_size(hud_size);

    for (&Letter(index), mut since, mut image, mut layer, mut place) in &mut letters {
        let is_inked = index < word.inked;
        if is_inked && index >= before {
            *since = Since::NOW;
        }
        let (row, opacity) = match is_inked {
            true => (0.0, 1.0),
            false => (1.0, word.pencil),
        };
        let opacity = opacity * word.shown;
        let corner = CELL * Vec2::new(index as f32, row);
        let rect = Some(Rect::from_corners(corner, corner + CELL));
        if image.rect != rect || image.color.alpha() != opacity {
            image.rect = rect;
            image.color.set_alpha(opacity);
        }
        layer.set_if_neq(ZIndex(is_inked as i32));

        let stamp = match is_inked {
            true => 1.5 - 0.5 * since.progress(0.12),
            false => 1.0,
        };
        let mut offset = (Vec2::from(LETTERS[index]) - WORD_LEFT) * (word_size - 1.0);
        if word.inked == LETTERS.len() {
            let wobble = time.elapsed_secs() * 60.0 + 2.0 * index as f32;
            offset += 1.5 * Vec2::new(wobble.sin(), (1.3 * wobble).cos());
        }
        place.set_if_neq(UiTransform {
            translation: Val2::px(offset.x, offset.y),
            scale: Vec2::splat(word_size * stamp),
            ..default()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_ink_in_with_speed() {
        let from_rest = |km_per_hour: f32| inked(0, km_per_hour / 3.6);
        assert_eq!(from_rest(0.0), 0);
        assert_eq!(from_rest(3.0), 0, "no word when nearly still");
        assert_eq!(from_rest(5.0), 1);
        assert_eq!(from_rest(32.0), 3);
        assert_eq!(from_rest(53.9), 5);
        assert_eq!(from_rest(97.0), 9);
        assert_eq!(from_rest(108.0), 10);
        assert_eq!(from_rest(400.0), 10);
    }

    #[test]
    fn the_word_never_grows_towards_the_skater() {
        assert_eq!(word_size(0.8), 1.0);
        assert_eq!(word_size(1.0), 1.0);
        for hud_size in [1.05, 1.2, 1.3] {
            let end = WORD_LEFT.x + word_size(hud_size) * (WORD_RIGHT - WORD_LEFT.x);
            assert!((end * hud_size - WORD_RIGHT).abs() < 0.01);
            assert!(word_size(hud_size) * hud_size > 0.85, "still readable");
        }
    }

    #[test]
    fn the_word_makes_way_when_the_camera_is_close() {
        let room = |distance: f32, aspect_ratio: f32| {
            // As in `follow_player`, over the right shoulder.
            let head = Vec3::Y * 1.7;
            let away = Vec3::new(0.9, 0.5, 5.5).normalize();
            let eye = Transform::from_translation(head + away * distance);
            let view = PerspectiveProjection {
                fov: 60.0_f32.to_radians(),
                aspect_ratio,
                ..default()
            };
            [0.8, 1.0, 1.3].map(|hud_size| has_room(&eye, &view, Vec3::ZERO, hud_size))
        };
        for aspect_ratio in [4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0] {
            assert_eq!(room(5.6, aspect_ratio), [true; 3], "at {aspect_ratio}");
            assert_eq!(room(0.8, aspect_ratio), [false; 3], "at {aspect_ratio}");
        }
        assert_eq!(room(2.0, 16.0 / 9.0), [false; 3]);
    }

    #[test]
    fn letters_do_not_flicker() {
        assert_eq!(inked(4, 11.9), 4);
        assert_eq!(inked(4, 12.1), 5);
        assert_eq!(inked(5, 11.9), 5, "stays on just below where it came on");
        assert_eq!(inked(5, 11.4), 4);
        assert_eq!(inked(1, 0.7), 1);
        assert_eq!(inked(10, 0.0), 0);
    }
}
