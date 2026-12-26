//! Downed friends and how to get them up: a marker that finds them wherever they are, the
//! time a revive takes, and a notice for when it's you who is Downed.
//!
//! Everything here follows from the players themselves, so nothing about a revive is kept here.

use std::f32::consts::FRAC_PI_2;

use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    Fade, Since,
    aim::{beside_crosshair, direction, sees},
    approach,
};
use crate::{
    combat::{Revival, in_revive_range},
    panel::{Border, Panel},
    player::{LocalPlayer, Look, Player},
    theme::{DESIGN, INK, ORANGE, PAPER, Theme, YELLOW, YELLOW_PALE, area, black, heading},
};

/// Half the size of a marker.
const MARKER: f32 = 34.0;
/// How much further from the crosshair a marker sits than the warning for a Slime, so that
/// neither hides the other.
const FURTHER_OUT: f32 = 1.6;
/// How far above the ground a marker points at, for a friend in view.
const ABOVE: Vec3 = Vec3::new(0.0, 0.9, 0.0);
/// The room a marker keeps to the edges of the window.
const MARGIN: f32 = MARKER + 26.0;

/// Holds the markers, one for each Downed friend.
#[derive(Component)]
pub struct Markers;

#[derive(Component)]
pub struct Marker {
    friend: Entity,
}

/// Turns around the marker to point at the friend.
#[derive(Component)]
pub struct Pointer;

/// How far away the friend is. It keeps to the side where the pointer isn't.
#[derive(Component)]
pub struct Distance;

/// Tells you that you are Downed.
#[derive(Component)]
pub struct Notice;

/// How far a revive is, both for who is Downed and for who is helping.
#[derive(Component)]
pub struct Timer;

#[derive(Component)]
pub struct Strip;

#[derive(Component)]
pub struct Label;

pub fn build(centre: &mut ChildSpawnerCommands, theme: &Theme) {
    let whole = || (area(Vec2::ZERO, DESIGN), Pickable::IGNORE);
    centre.spawn((Markers, whole()));

    centre
        .spawn((Notice, Fade(0.0), whole()))
        .with_children(|notice| {
            let corners = [
                (548.0, 402.0),
                (736.0, 397.0),
                (730.0, 445.0),
                (544.0, 448.0),
            ];
            notice.spawn(Panel::quad(corners, YELLOW, Border::HUD));
            notice.spawn(theme.words(heading(33.0).centred(), (640.0, 434.0), "Downed!"));
        });

    centre
        .spawn((Timer, Fade(0.0), whole()))
        .with_children(|timer| {
            let corners = [
                (530.0, 460.0),
                (752.0, 457.0),
                (747.0, 483.0),
                (528.0, 485.0),
            ];
            let border = Border::pen(3.0, 4.0, 5.0, 3.0).with_halo(3.0);
            timer.spawn(Panel::quad(corners, INK, border));
            let strip = Panel::quad(corners, YELLOW, Border::NONE);
            timer.spawn((Strip, strip.bar(0.0, ORANGE, YELLOW_PALE)));
            let corners = [
                (520.0, 499.0),
                (762.0, 497.0),
                (758.0, 526.0),
                (517.0, 527.0),
            ];
            timer.spawn(Panel::quad(corners, INK, Border::PLATE));
            let style = black(17.0).centred().color(PAPER);
            timer.spawn((Label, theme.words(style, (640.0, 518.0), "")));
        });
}

/// One marker for every other player who is Downed, and none for you.
pub fn mark(
    mut commands: Commands,
    theme: Res<Theme>,
    holder: Single<Entity, With<Markers>>,
    downed: Query<Entity, (With<Player>, With<Revival>, Without<LocalPlayer>)>,
    markers: Query<(Entity, &Marker)>,
) {
    for (entity, marker) in &markers {
        if !downed.contains(marker.friend) {
            commands.entity(entity).despawn();
        }
    }
    for friend in &downed {
        if markers.iter().any(|(_, marker)| marker.friend == friend) {
            continue;
        }
        let square = Vec2::splat(2.0 * MARKER);
        let whole = || {
            let node = area(Vec2::ZERO, square);
            (node, Pickable::IGNORE, UiTransform::IDENTITY)
        };
        let marker = (
            Marker { friend },
            Since::NOW,
            area((DESIGN - square) / 2.0, square),
            Pickable::IGNORE,
            UiTransform::IDENTITY,
            ChildOf(*holder),
        );
        commands.spawn(marker).with_children(|marker| {
            // The image points to the right.
            let tip = theme.image("title/arrow.png", (62.0, MARKER - 12.0), (21.0, 24.0));
            marker.spawn((Pointer, whole())).with_child(tip);
            marker.spawn(Panel::burst(Vec2::splat(MARKER), 32.0, 12, YELLOW));
            marker.spawn(theme.image("hud/heart.png", (12.0, 15.0), (44.0, 38.5)));
            marker.spawn((Distance, whole())).with_children(|distance| {
                let corners = [(8.0, 23.0), (61.0, 22.0), (59.0, 45.0), (7.0, 46.0)];
                distance.spawn(Panel::quad(corners, INK, Border::PLATE));
                let style = black(16.0).centred().color(PAPER);
                distance.spawn(theme.words(style, (MARKER, 39.5), ""));
            });
        });
    }
}

/// Where a point in view is in the picture, from its middle, in a picture of this half size.
fn project(eye: &Transform, view: &PerspectiveProjection, point: Vec3, half: Vec2) -> Vec2 {
    let local = eye.rotation.inverse() * (point - eye.translation);
    let ahead = (-local.z).max(view.near);
    let slope = (view.fov / 2.0).tan();
    half * Vec2::new(local.x / view.aspect_ratio, -local.y) / (ahead * slope)
}

/// Above a friend in view, and otherwise next to the crosshair, on the side where they are.
pub fn move_markers(
    window: Single<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    camera: Single<(&Transform, &Projection), With<Camera3d>>,
    you: Single<(&Transform, &Look), With<LocalPlayer>>,
    friends: Query<&Transform, With<Player>>,
    mut markers: Query<(&Marker, &Since, &Children, &mut UiTransform)>,
    mut pointers: Query<&mut UiTransform, (With<Pointer>, Without<Marker>)>,
    mut distances: Query<
        (&Children, &mut UiTransform),
        (With<Distance>, Without<Marker>, Without<Pointer>),
    >,
    mut texts: Query<&mut Text>,
) {
    let (eye, projection) = *camera;
    let Projection::Perspective(view) = projection else {
        return;
    };
    let (you, look) = *you;
    let half = window.size() / scale.0 / 2.0;
    for (marker, since, parts, mut place) in &mut markers {
        let Ok(friend) = friends.get(marker.friend) else {
            continue;
        };
        let at = friend.translation;
        let (offset, points) = if sees(eye, view, at, 0.0) {
            let above = project(eye, view, at + ABOVE, half) - Vec2::Y * (MARKER + 18.0);
            let room = (half - MARGIN).max(Vec2::ZERO);
            (above.clamp(-room, room), FRAC_PI_2)
        } else {
            let direction = direction(you.translation, look.yaw, at);
            let beside = FURTHER_OUT * beside_crosshair(direction);
            (beside, direction - FRAC_PI_2)
        };
        place.set_if_neq(UiTransform {
            translation: Val2::px(offset.x, offset.y),
            scale: Vec2::splat(since.arrive(0.25)),
            ..default()
        });

        let metres = format!("{:.0} m", you.translation.distance(at));
        for part in parts {
            if let Ok(mut pointer) = pointers.get_mut(*part) {
                pointer.set_if_neq(UiTransform::from_rotation(Rot2::radians(points)));
            }
            if let Ok((words, mut distance)) = distances.get_mut(*part) {
                let side = if points.sin() > 0.0 { -1.0 } else { 1.0 };
                let below = Val2::px(0.0, side * (MARKER + 10.0));
                distance.set_if_neq(UiTransform::from_translation(below));
                for word in words {
                    if let Ok(mut text) = texts.get_mut(*word) {
                        text.set_if_neq(Text(metres.clone()));
                    }
                }
            }
        }
    }
}

pub fn show_revive(
    time: Res<Time>,
    you: Single<(&Transform, Option<&Revival>), With<LocalPlayer>>,
    friends: Query<(&Transform, Option<&Revival>), (With<Player>, Without<LocalPlayer>)>,
    mut notice: Single<&mut Fade, (With<Notice>, Without<Timer>)>,
    mut timer: Single<&mut Fade, With<Timer>>,
    mut strip: Single<&mut Panel, With<Strip>>,
    mut label: Single<&mut Text, With<Label>>,
) {
    let (you, yours) = *you;
    // With nobody left to help, the Run is over and the death screen says so.
    let hope = friends.iter().any(|(_, revival)| revival.is_none());
    let downed = yours.filter(|_| hope);
    let shown = match (downed, yours) {
        (Some(revival), _) => Some((
            revival.progress(),
            match revival.helped {
                true => "A friend is reviving you",
                false => "A friend can revive you",
            },
        )),
        (None, Some(_)) => None,
        // They all get up in their own time, so show who is the furthest.
        (None, None) => friends
            .iter()
            .filter(|(at, _)| in_revive_range(you.translation, at.translation))
            .filter_map(|(_, revival)| Some(revival?.progress()))
            .max_by(f32::total_cmp)
            .map(|progress| (progress, "Reviving your friend")),
    };

    let towards = |fade: &Fade, visible: bool| {
        let target = if visible { 1.0 } else { 0.0 };
        Fade(approach(fade.0, target, 0.15, 0.2, time.delta_secs()))
    };
    let faded = towards(&notice, downed.is_some());
    notice.set_if_neq(faded);
    let faded = towards(&timer, shown.is_some());
    timer.set_if_neq(faded);
    // While it fades out, it keeps what it showed last.
    let Some((progress, words)) = shown else {
        return;
    };
    if label.0 != words {
        label.0 = words.into();
    }
    if strip.bar.is_some_and(|bar| bar.value != progress)
        && let Some(bar) = &mut strip.bar
    {
        bar.value = progress;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{text::FontAtlasSet, time::TimeUpdateStrategy};

    use super::*;
    use crate::{
        combat::{Downed, get_up},
        flow::Screen,
        settings::Settings,
        theme,
    };

    /// You at the origin looking along -z, and a friend further on.
    struct Scene {
        app: App,
        you: Entity,
        friend: Entity,
    }

    impl Scene {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    50,
                )))
                .init_asset::<Image>()
                .init_asset::<Font>()
                .init_resource::<UiScale>()
                .init_resource::<FontAtlasSet>()
                .init_resource::<Settings>()
                .insert_resource(State::new(Screen::Playing))
                .add_plugins(theme::plugin)
                .add_systems(Startup, |mut commands: Commands, theme: Res<Theme>| {
                    commands
                        .spawn_empty()
                        .with_children(|centre| build(centre, &theme));
                })
                .add_systems(Update, ((mark, move_markers).chain(), show_revive));
            let world = app.world_mut();
            world.spawn((Window::default(), PrimaryWindow));
            let view = Projection::from(PerspectiveProjection::default());
            world.spawn((
                Camera3d::default(),
                view,
                Transform::from_xyz(0.0, 2.0, 5.0),
            ));
            let you = world.spawn(LocalPlayer).id();
            let place = Transform::from_xyz(0.0, 0.0, -30.0);
            let friend = world.spawn((Player, place)).id();
            app.update();
            Self { app, you, friend }
        }

        fn down(&mut self, player: Entity) {
            self.app.world_mut().entity_mut(player).insert(Downed);
            self.wait();
        }

        fn up(&mut self, player: Entity) {
            get_up(&mut self.app.world_mut().commands().entity(player), 40.0);
            self.wait();
        }

        fn put_friend(&mut self, at: Vec3) {
            let mut place = self.app.world_mut().get_mut::<Transform>(self.friend);
            place.as_mut().unwrap().translation = at;
            self.wait();
        }

        /// Long enough for everything to fade.
        fn wait(&mut self) {
            (0..10).for_each(|_| self.app.update());
        }

        fn marked(&mut self) -> Vec<Entity> {
            let world = self.app.world_mut();
            let mut markers = world.query::<&Marker>();
            markers.iter(world).map(|marker| marker.friend).collect()
        }

        /// Where the only marker is, from the crosshair.
        fn marker(&mut self) -> Vec2 {
            let world = self.app.world_mut();
            let mut markers = world.query_filtered::<&UiTransform, With<Marker>>();
            let place = markers.single(world).unwrap().translation;
            let (Val::Px(x), Val::Px(y)) = (place.x, place.y) else {
                panic!("not in pixels");
            };
            Vec2::new(x, y)
        }

        fn visible<C: Component>(&mut self) -> bool {
            let world = self.app.world_mut();
            let mut fades = world.query_filtered::<&Fade, With<C>>();
            fades.single(world).unwrap().0 > 0.5
        }

        fn label(&mut self) -> String {
            let world = self.app.world_mut();
            let mut labels = world.query_filtered::<&Text, With<Label>>();
            labels.single(world).unwrap().0.clone()
        }
    }

    #[test]
    fn only_other_players_who_are_downed_get_a_marker() {
        let mut scene = Scene::new();
        let (you, friend) = (scene.you, scene.friend);
        assert_eq!(scene.marked(), []);
        scene.down(friend);
        assert_eq!(scene.marked(), [friend]);
        scene.up(friend);
        assert_eq!(scene.marked(), []);
        scene.down(you);
        assert_eq!(scene.marked(), []);
    }

    #[test]
    fn a_marker_floats_above_a_friend_in_view_and_shows_the_way_to_others() {
        let mut scene = Scene::new();
        let friend = scene.friend;
        scene.down(friend);
        let ahead = scene.marker();
        assert!(ahead.x.abs() < 0.1 && ahead.y.abs() < 100.0, "{ahead}");

        for (at, side) in [(Vec3::X, 1.0), (Vec3::NEG_X, -1.0)] {
            // Far to the side, and behind you.
            for at in [at * 80.0, at * 5.0 + Vec3::Z * 40.0] {
                scene.put_friend(at);
                let place = scene.marker();
                assert!(place.x * side > 100.0 && place.y < 0.0, "{at}: {place}");
            }
        }

        // Even right at the top of the picture, all of it stays inside.
        scene.put_friend(Vec3::new(0.0, 5.2, -3.0));
        let high = scene.marker();
        assert!(high.y >= MARGIN - 360.0 && high.y < -250.0, "{high}");
    }

    #[test]
    fn both_the_helper_and_the_downed_player_see_the_revive() {
        let mut scene = Scene::new();
        let (you, friend) = (scene.you, scene.friend);
        assert!(!scene.visible::<Timer>());
        scene.down(friend);
        assert!(!scene.visible::<Timer>(), "too far away to help");
        scene.put_friend(Vec3::X * 2.0);
        assert!(scene.visible::<Timer>() && !scene.visible::<Notice>());
        assert_eq!(scene.label(), "Reviving your friend");
        scene.up(friend);
        assert!(!scene.visible::<Timer>());

        scene.down(you);
        assert!(scene.visible::<Timer>() && scene.visible::<Notice>());
        assert_eq!(scene.label(), "A friend can revive you");
        let mut revival = scene.app.world_mut().get_mut::<Revival>(you).unwrap();
        revival.helped = true;
        scene.wait();
        assert_eq!(scene.label(), "A friend is reviving you");

        // With everyone Downed there is nothing left to hope for.
        scene.down(friend);
        assert!(!scene.visible::<Timer>() && !scene.visible::<Notice>());
    }
}
