//! The title: a comic page with the playground alive in its largest panel.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    choices::{button, label, slanted},
    key_hints, menu_panel,
    pages::{MakesWay, Motion, group, page},
};
use crate::{
    flow::{Go, Screen},
    net::EndedLine,
    panel::{Border, Panel},
    settings::{Setting, Settings},
    theme::{BLUE_DARK, INK, PINK, Theme, YELLOW, bold},
};

const PEN: Border = Border::pen(4.0, 5.0, 6.0, 4.5);

/// The Skater, who can't quite stand still.
#[derive(Component)]
pub struct Hero;

pub fn open(mut commands: Commands, theme: Res<Theme>) {
    let theme = &*theme;
    page(&mut commands, Screen::Title, |page| {
        let hole = [
            (486.0, 24.0),
            (1257.0, 21.0),
            (1257.0, 452.0),
            (421.0, 548.0),
        ];
        page.spawn((
            Panel::page(hole, PEN).rays((960.0, 300.0), 9.0, INK),
            Motion::Open(hole.map(Vec2::from)).after(0.0, 0.0),
            UiTransform::IDENTITY,
        ));

        page.spawn((
            Motion::Slide(Vec2::Y * 260.0).after(0.05, 0.25),
            theme.image("title/panel_uh_oh.png", (404.0, 514.0), (238.0, 186.0)),
            UiTransform::IDENTITY,
        ));
        page.spawn((
            Motion::Slide(Vec2::X * 700.0).after(0.1, 0.25),
            theme.image("title/panel_splat.png", (629.0, 458.0), (634.0, 246.0)),
            UiTransform::IDENTITY,
        ));
        let from_left = Motion::Slide(Vec2::X * -520.0).after(0.0, 0.25);
        page.spawn(group(from_left)).with_children(|menu| {
            let corners = [(24.0, 26.0), (471.0, 24.0), (388.0, 697.0), (22.0, 698.0)];
            let panel = menu_panel(corners, PEN, (20.0, 250.0));
            menu.spawn(panel.dots(480.0, 697.0, BLUE_DARK));
        });

        // Skid marks that shoot out over the edge of the page, then the one who made them.
        let from_right = Vec2::X * 560.0;
        page.spawn(group(Motion::Slide(from_right).after(0.15, 0.2)))
            .with_children(|marks| {
                let pink = [
                    (868.0, 494.0),
                    (1272.0, 447.0),
                    (1267.0, 461.0),
                    (868.0, 503.0),
                ];
                marks.spawn(Panel::quad(pink, PINK, Border::NONE.with_ink(PINK)));
                let yellow = [
                    (930.0, 500.0),
                    (1266.0, 463.0),
                    (1264.0, 469.5),
                    (930.0, 504.0),
                ];
                marks.spawn(Panel::quad(yellow, YELLOW, Border::NONE.with_ink(YELLOW)));
            });
        page.spawn((
            Motion::Pop.after(0.35, 0.2),
            theme.image("title/skrrrt.png", (485.0, 375.0), (312.0, 138.0)),
            UiTransform::IDENTITY,
        ));
        // The settings have him looking over their edge, and he can't be in two places.
        page.spawn((MakesWay, group(Motion::Skate(from_right).after(0.1, 0.35))))
            .with_child((
                Hero,
                theme.image("title/hero.png", (808.0, 16.0), (429.0, 524.0)),
                UiTransform::IDENTITY,
            ));
        page.spawn((
            MakesWay,
            Motion::Pop.after(0.4, 0.25),
            theme.image("title/three_d.png", (478.0, 208.0), (225.0, 163.0)),
            UiTransform::IDENTITY,
        ));
        page.spawn((
            MakesWay,
            Motion::Pop.after(0.3, 0.25),
            theme.image("title/logo.png", (25.0, 29.0), (819.0, 210.0)),
            UiTransform::IDENTITY,
        ));

        page.spawn((MakesWay, group(from_left)))
            .with_children(|menu| {
                let mut play = slanted((28.0, 268.0), (450.0, 99.0), 52.0);
                play.corners = [(34.0, 284.0), (478.0, 268.0), (462.0, 362.0), (28.0, 368.0)];
                play.label_at = Vec2::new(106.0, 328.0);
                play.marker_at = Vec2::new(70.0, 323.0);
                play.turn = -2.0;
                button(menu, theme, (Screen::Title, 0, Go::Play), "Play", &play).with_children(
                    |play| {
                        let at = Vec2::new(108.0 - 28.0, 353.0 - 268.0);
                        let text = "Just you, your skates and the Slimes";
                        play.spawn(label(theme, bold(18.0), at, 42.0, -1.5, text));
                    },
                );
                let settings = slanted((44.0, 394.0), (250.0, 54.0), 32.0);
                let to = (Screen::Title, 1, Go::Settings);
                button(menu, theme, to, "Settings", &settings);
                let quit = slanted((44.0, 470.0), (168.0, 54.0), 32.0);
                button(menu, theme, (Screen::Title, 2, Go::Quit), "Quit", &quit);
                key_hints(menu, theme, (42.0, 652.0));
                // Why a shared Run ended, when one did.
                menu.spawn((EndedLine, theme.words(bold(22.0), (44.0, 584.0), "")));
            });
    });
}

pub fn move_hero(time: Res<Time<Real>>, mut heroes: Query<&mut UiTransform, With<Hero>>) {
    let height = 3.0 * (time.elapsed_secs() * TAU / 1.6).sin();
    for mut place in &mut heroes {
        place.translation = Val2::px(0, height);
    }
}

/// The camera looks around the playground.
pub fn drift(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let (mut transform, mut projection) = camera.into_inner();
    let sweep = (time.elapsed_secs() * TAU / 40.0).sin();
    // Level, so that the horizon runs through the middle of the picture. The largest panel is on
    // the right, and what it shows is ahead when the camera itself looks left.
    *transform = Transform::from_xyz(2.0, 2.6, 41.0)
        .with_rotation(Quat::from_rotation_y((28.0 + 10.0 * sweep).to_radians()));
    if let Projection::Perspective(view) = &mut *projection {
        view.fov = settings.get(Setting::FieldOfView).to_radians();
    }
}
