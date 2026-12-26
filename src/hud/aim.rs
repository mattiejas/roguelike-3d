//! Around the crosshair: the marker for a hit, and the warning for a Slime about to strike
//! you from where you aren't looking.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;

use super::{Fade, Since, approach};
use crate::{
    combat::Hit,
    enemy::Enemy,
    player::{LocalPlayer, Look},
    theme::{DESIGN, Theme, area, heading},
};

const HIT_TIME: f32 = 0.12;
/// How far from the crosshair the warning sits.
const WARNING_AWAY: f32 = 150.0;
/// How far from straight up it goes. Lower, it would cover the hero, who reaches almost up to
/// the crosshair when a wall pushes the camera in. That is just when Slimes are out of view.
const WARNING_LIMIT: f32 = 65.0 * PI / 180.0;
/// The burst's middle, seen from the corner of its image.
const BURST_CENTRE: f32 = 46.0;

#[derive(Component)]
pub struct HitMarker;

/// There is never more than one warning, however many Slimes there are.
#[derive(Component)]
pub struct Warning {
    about: Option<Entity>,
}

/// The burst itself, which turns while its exclamation mark stays upright.
#[derive(Component)]
pub struct Arrow;

pub fn build(centre: &mut ChildSpawnerCommands, theme: &Theme) {
    let image = |name, size: Vec2| theme.image(name, (DESIGN - size) / 2.0, size);
    centre.spawn((
        HitMarker,
        Since::LONG_AGO,
        image("hud/hit_marker.png", Vec2::splat(72.0)),
        Visibility::Hidden,
        UiTransform::IDENTITY,
    ));
    centre.spawn(image("hud/crosshair.png", Vec2::splat(52.0)));

    // A square around the middle of the burst, so that turning doesn't move it.
    let around = Vec2::splat(2.0 * BURST_CENTRE);
    centre
        .spawn((
            Warning { about: None },
            Since::LONG_AGO,
            Fade(0.0),
            area((DESIGN - around) / 2.0, around),
            Pickable::IGNORE,
            UiTransform::IDENTITY,
        ))
        .with_children(|warning| {
            warning
                .spawn((
                    Arrow,
                    area(Vec2::ZERO, around),
                    Pickable::IGNORE,
                    UiTransform::IDENTITY,
                ))
                .with_child(theme.image("hud/warning.png", Vec2::ZERO, (104.0, 92.0)));
            let mark = (BURST_CENTRE - 1.0, BURST_CENTRE + 12.0);
            warning.spawn(theme.words(heading(33.0).centred(), mark, "!"));
        });
}

/// Where something is around the player: 0 is straight ahead, a quarter turn is on the right.
pub(super) fn direction(player: Vec3, yaw: f32, to: Vec3) -> f32 {
    let local = Quat::from_rotation_y(-yaw) * (to - player);
    local.x.atan2(-local.z)
}

/// Where the warning goes, from the crosshair.
pub(super) fn beside_crosshair(direction: f32) -> Vec2 {
    let angle = direction.clamp(-WARNING_LIMIT, WARNING_LIMIT);
    WARNING_AWAY * Vec2::new(angle.sin(), -angle.cos())
}

/// Whether any part of a ball is inside the picture.
pub(super) fn sees(
    eye: &Transform,
    view: &PerspectiveProjection,
    middle: Vec3,
    radius: f32,
) -> bool {
    let local = eye.rotation.inverse() * (middle - eye.translation);
    let ahead = -local.z;
    // How far the middle is past an edge of the picture, measured square to that edge.
    let past =
        |sideways: f32, slope: f32| (sideways.abs() - ahead * slope) / (1.0 + slope * slope).sqrt();
    let slope = (view.fov / 2.0).tan();
    ahead > -radius
        && past(local.y, slope) < radius
        && past(local.x, slope * view.aspect_ratio) < radius
}

pub fn update(
    time: Res<Time>,
    mut hits: MessageReader<Hit>,
    player: Single<(Entity, &Transform, &Look), With<LocalPlayer>>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    marker: Single<(&mut Since, &mut Visibility, &mut UiTransform), With<HitMarker>>,
    warning: Single<
        (&mut Warning, &mut Since, &mut Fade, &mut UiTransform),
        (Without<HitMarker>, Without<Arrow>),
    >,
    mut arrow: Single<&mut UiTransform, (With<Arrow>, Without<HitMarker>)>,
) {
    let (you, player, look) = *player;
    let (mut since, mut visible, mut place) = marker.into_inner();
    // Sparks and explosions hit by themselves; this is about your aim.
    if hits
        .read()
        .filter(|hit| hit.is_shot() && hit.by == you)
        .count()
        > 0
    {
        *since = Since::NOW;
    }
    visible.set_if_neq(match since.0 < HIT_TIME {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    });
    let size = 1.3 - 0.3 * since.progress(HIT_TIME);
    place.set_if_neq(UiTransform::from_scale(Vec2::splat(size)));

    let (eye, projection) = *camera;
    let unseen = |at: &Transform, enemy: &Enemy| match projection {
        Projection::Perspective(view) => !sees(eye, view, enemy.centre(at), enemy.radius),
        _ => false,
    };
    let soonest = enemies
        .iter()
        .filter_map(|(slime, at, enemy)| Some((slime, at, enemy, enemy.strikes_in(you)?)))
        .filter(|(_, at, enemy, _)| unseen(at, enemy))
        .min_by(|a, b| a.3.total_cmp(&b.3));

    let (mut warning, mut since, mut fade, mut place) = warning.into_inner();
    let Some((slime, at, ..)) = soonest else {
        warning.about = None;
        let left = approach(fade.0, 0.0, 0.1, 0.1, time.delta_secs());
        fade.set_if_neq(Fade(left));
        return;
    };
    if warning.about != Some(slime) {
        warning.about = Some(slime);
        *since = Since::NOW;
    }
    fade.set_if_neq(Fade(1.0));
    let direction = direction(player.translation, look.yaw, at.translation);
    let offset = beside_crosshair(direction);
    let pulse = ((since.0 - 0.1).max(0.0) / 0.15 * PI).sin().powi(2);
    *place = UiTransform {
        translation: Val2::px(offset.x, offset.y),
        scale: Vec2::splat(1.6 - 0.6 * since.progress(0.1) + 0.1 * pulse),
        ..default()
    };
    // The image points to the right.
    arrow.rotation = Rot2::radians(direction - FRAC_PI_2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::RADIUS;

    #[test]
    fn a_warning_points_at_the_slime() {
        let player = Vec3::new(3.0, 0.0, -5.0);
        for yaw in [0.0, 1.0, -2.5] {
            let turn = Quat::from_rotation_y(yaw);
            let from = |local: Vec3| direction(player, yaw, player + turn * local);
            assert!(from(Vec3::NEG_Z).abs() < 1e-4, "ahead");
            assert!((from(Vec3::X) - FRAC_PI_2).abs() < 1e-4, "right");
            assert!((from(Vec3::NEG_X) + FRAC_PI_2).abs() < 1e-4, "left");
            assert!((from(Vec3::Z).abs() - PI).abs() < 1e-4, "behind");
        }
    }

    #[test]
    fn a_warning_stays_near_the_crosshair_and_off_the_hero() {
        for degrees in -180_i32..=180 {
            let direction = (degrees as f32).to_radians();
            let place = beside_crosshair(direction);
            assert!((place.length() - WARNING_AWAY).abs() < 0.01);
            // Even with its arrow pointing down, it ends above the crosshair.
            let arrow = 104.0 - BURST_CENTRE;
            assert!(place.y + arrow < 0.0, "too low at {degrees}");
            assert!(
                degrees == 0 || degrees.abs() == 180 || place.x.signum() == direction.signum(),
                "wrong side at {degrees}"
            );
        }
    }

    #[test]
    fn only_what_is_in_the_picture_is_seen() {
        let view = PerspectiveProjection {
            fov: 60.0_f32.to_radians(),
            aspect_ratio: 16.0 / 9.0,
            ..default()
        };
        let eye = Transform::from_xyz(1.0, 2.0, 3.0).looking_to(Vec3::X, Vec3::Y);
        let sees = |radius: f32, ahead: f32, up: f32, right: f32| {
            let middle = eye.translation + Vec3::new(ahead, up, right);
            sees(&eye, &view, middle, radius)
        };
        assert!(sees(0.0, 5.0, 0.0, 0.0));
        assert!(!sees(0.0, -5.0, 0.0, 0.0));
        // Half the height of the picture is 0.58 of the distance, half the width 1.03.
        assert!(sees(0.0, 10.0, 5.6, 0.0) && !sees(0.0, 10.0, 5.9, 0.0));
        assert!(sees(0.0, 10.0, 0.0, 10.0) && !sees(0.0, 10.0, 0.0, 10.5));
        // A Slime that sticks into the picture is seen, even with its middle outside.
        assert!(sees(RADIUS, 10.0, 0.0, 10.5) && !sees(RADIUS, 10.0, 0.0, 11.5));
        assert!(sees(RADIUS, 10.0, 6.4, 0.0) && !sees(RADIUS, 10.0, 6.8, 0.0));
        assert!(!sees(RADIUS, -1.0, 0.0, 0.0), "behind the camera");
    }
}
