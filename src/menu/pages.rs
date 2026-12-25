//! How pages come and go.
//!
//! Everything moves on real time, because the Run's own time stands still in a menu. Nothing
//! waits for a page to arrive: keys and mouse work from the first frame.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::{
    flow::{GameState, Screen},
    hud::{Since, approach},
    panel::{Panel, Shape},
    settings::{Setting, Settings},
    theme::{DESIGN, INK, Pin, area, cover, stage},
};

#[derive(Component)]
pub struct Page {
    pub screen: Screen,
    pub age: f32,
    /// Seconds since it had to make way for another screen.
    leaving: Option<f32>,
    /// From 0 to 1 while it lies behind another page.
    behind: f32,
}

/// A part that leaves, the way it came, while another page lies on top. Half-covered words
/// would only be in the way there.
#[derive(Component)]
pub struct MakesWay;

/// How a part of a page arrives. It leaves the same way.
#[derive(Component, Clone, Copy)]
pub struct Entrance {
    after: f32,
    takes: f32,
    motion: Motion,
}

#[derive(Clone, Copy)]
pub enum Motion {
    /// In from this far away.
    Slide(Vec2),
    /// The same, but too fast to stop in time.
    Skate(Vec2),
    /// Grows from nothing.
    Pop,
    /// Comes down onto the page from above it.
    Slam,
    /// Falls into place and shakes from the impact.
    Drop(f32),
    /// The hole in a page, which only moves when leaving: it opens up into the Run.
    Open([Vec2; 4]),
}

impl Motion {
    pub const fn after(self, after: f32, takes: f32) -> Entrance {
        Entrance {
            after,
            takes,
            motion: self,
        }
    }

    /// How far from its place, and how large.
    fn at(self, since: Since, takes: f32) -> (Vec2, f32) {
        let progress = since.progress(takes);
        let left = 1.0 - progress;
        match self {
            Motion::Slide(from) => (from * left.powi(3), 1.0),
            // Not there at all until it starts, as what it comes from behind may be late too.
            Motion::Skate(from) if progress == 0.0 => (from, 0.0),
            Motion::Skate(from) => (from * (1.0 - since.arrive(takes)), 1.0),
            Motion::Pop => (Vec2::ZERO, since.arrive(takes)),
            Motion::Slam => (Vec2::ZERO, 1.8 - 0.8 * progress * progress),
            Motion::Drop(height) => {
                let falling = takes * 0.4;
                let fallen = since.progress(falling).powi(2);
                let shake = ((since.0 - falling) / (takes - falling)).clamp(0.0, 1.0);
                let jolt = 7.0 * (1.0 - shake) * (shake * 2.5 * TAU).sin();
                (Vec2::new(jolt, -height * (1.0 - fallen) + 0.6 * jolt), 1.0)
            }
            Motion::Open(_) => (Vec2::ZERO, 1.0),
        }
    }

    /// The same for a page that leaves, from 0 to 1.
    fn gone(self, progress: f32) -> (Vec2, f32) {
        let eased = progress * progress;
        match self {
            // In a wide window, its way off the page may end in view.
            Motion::Slide(to) | Motion::Skate(to) if progress == 1.0 => (to, 0.0),
            Motion::Slide(to) | Motion::Skate(to) => (to * eased, 1.0),
            Motion::Pop | Motion::Slam => (Vec2::ZERO, 1.0 - eased),
            Motion::Drop(_) => (Vec2::X * -800.0 * eased, 1.0),
            Motion::Open(_) => (Vec2::ZERO, 1.0),
        }
    }
}

impl Page {
    /// Whether it should be up. The title stays behind the settings.
    fn wanted(&self, screen: Screen, game: GameState) -> bool {
        self.screen == screen || (self.screen == Screen::Title && game == GameState::Title)
    }

    fn time_to_leave(&self) -> f32 {
        match self.screen {
            Screen::Title => 0.22,
            _ => 0.1,
        }
    }
}

/// A frame that took long, such as the first ones, shouldn't swallow an animation.
pub fn frame_time(time: &Time<Real>) -> f32 {
    time.delta_secs().min(0.05)
}

pub fn turn_pages(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    game: Res<State<GameState>>,
    settings: Res<Settings>,
    mut pages: Query<(Entity, &mut Page, &mut UiTransform)>,
    children: Query<&Children>,
    mut parts: Query<
        (
            &Entrance,
            Has<MakesWay>,
            &mut UiTransform,
            Option<&mut Panel>,
        ),
        Without<Page>,
    >,
) {
    for (entity, mut page, mut place) in &mut pages {
        page.age += frame_time(&time);
        if page.leaving.is_some() || !page.wanted(**screen, **game) {
            page.leaving = Some(page.leaving.unwrap_or(0.0) + frame_time(&time));
        }
        let gone = page
            .leaving
            .map(|left| (left / page.time_to_leave()).min(1.0));
        if gone == Some(1.0) {
            commands.entity(entity).despawn();
            continue;
        }
        let behind = if page.screen == **screen { 0.0 } else { 1.0 };
        page.behind = approach(page.behind, behind, 0.15, 0.15, frame_time(&time));
        // The Run is already drawn at the HUD's size, but the page keeps its own.
        let scale = match **screen {
            Screen::Playing => 100.0 / settings.get(Setting::HudSize),
            _ => 1.0,
        };
        place.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));

        for part in children.iter_descendants(entity) {
            let Ok((entrance, makes_way, mut place, panel)) = parts.get_mut(part) else {
                continue;
            };
            let gone = match makes_way && page.behind > 0.0 {
                true => Some(gone.unwrap_or(0.0).max(page.behind)),
                false => gone,
            };
            let since = Since((page.age - entrance.after).max(0.0));
            let (offset, scale) = match gone {
                Some(progress) => entrance.motion.gone(progress),
                None => entrance.motion.at(since, entrance.takes),
            };
            place.set_if_neq(UiTransform {
                translation: Val2::px(offset.x, offset.y),
                scale: Vec2::splat(scale),
                ..*place
            });
            if let (Some(progress), Motion::Open(hole), Some(mut panel)) =
                (gone, entrance.motion, panel)
            {
                let window = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                let mut open = hole;
                for (corner, (x, y)) in open.iter_mut().zip(window) {
                    let outside = Vec2::new(640.0 + 1100.0 * x, 360.0 + 700.0 * y);
                    *corner = corner.lerp(outside, progress);
                }
                panel.shape = Shape::Page(open);
            }
        }
    }
}

/// Darkens whatever is behind a menu. There is only one, so that it doesn't flicker when one
/// menu replaces another.
#[derive(Component)]
pub struct Wash;

pub fn spawn_wash(mut commands: Commands) {
    let clear = cover(INK.with_alpha(0.0));
    commands.spawn((Wash, clear, GlobalZIndex(2), Pickable::IGNORE));
}

pub fn wash(
    time: Res<Time<Real>>,
    screen: Res<State<Screen>>,
    mut wash: Single<&mut BackgroundColor, With<Wash>>,
) {
    // Colours mix in linear light here, where dark ink needs more to look as dark as it does in
    // a drawing program. These look like 62% and 70% there.
    let wanted = match **screen {
        Screen::Title | Screen::Playing => 0.0,
        Screen::Pause | Screen::Settings => 0.84,
        Screen::Dead => 0.89,
    };
    let alpha = approach(wash.0.alpha(), wanted, 0.25, 0.15, frame_time(&time));
    wash.set_if_neq(BackgroundColor(INK.with_alpha(alpha)));
}

/// Spawn a page. Its parts are placed on a [`stage`], from back to front.
pub fn page(
    commands: &mut Commands,
    screen: Screen,
    parts: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let page = Page {
        screen,
        age: 0.0,
        leaving: None,
        behind: 0.0,
    };
    // Around the wash.
    let layer = if screen == Screen::Title { 1 } else { 3 };
    let window = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    commands
        .spawn((page, window, GlobalZIndex(layer), Pickable::IGNORE))
        .with_children(|page| {
            page.spawn(stage(Pin::Centre)).with_children(parts);
        });
}

/// Parts of a page that move together.
pub fn group(entrance: Entrance) -> impl Bundle {
    let everywhere = area(Vec2::ZERO, DESIGN);
    (
        entrance,
        everywhere,
        UiTransform::IDENTITY,
        Pickable::IGNORE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_arrives_at_its_place() {
        let motions = [
            Motion::Slide(Vec2::X * 500.0),
            Motion::Skate(Vec2::Y * 200.0),
            Motion::Pop,
            Motion::Slam,
            Motion::Drop(40.0),
        ];
        for motion in motions {
            let (offset, scale) = motion.at(Since(0.2), 0.2);
            assert!(offset.length() < 0.01 && (scale - 1.0).abs() < 1e-4);
            assert_eq!(motion.gone(0.0), (Vec2::ZERO, 1.0));
        }
    }
}
