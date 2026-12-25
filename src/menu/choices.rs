//! Buttons and other things to choose from, with keys or mouse.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::pages::{Page, frame_time};
use crate::{
    flow::{Flow, Go, Screen},
    hud::approach,
    panel::{Border, Panel, Shape},
    settings::{Control, Setting, Settings},
    theme::{PAPER, Style, Theme, YELLOW, area, black},
};

/// Something you can select and confirm: a button, or a row of the settings.
#[derive(Component, Clone, Copy)]
pub struct Choice {
    pub screen: Screen,
    /// Counted from the top of its page.
    pub index: usize,
    pub does: Does,
}

#[derive(Clone, Copy)]
pub enum Does {
    Go(Go),
    Change(Setting),
}

/// The choice that is selected on each screen.
#[derive(Resource, Default)]
pub struct Selected(pub [usize; 5]);

impl Selected {
    pub fn is(&self, choice: &Choice) -> bool {
        self.0[choice.screen as usize] == choice.index
    }

    fn set(&mut self, screen: Screen, index: usize) {
        self.0[screen as usize] = index;
    }
}

/// A page starts at the top, except that after the settings you're back where you left.
pub fn select_first(
    mut changes: MessageReader<StateTransitionEvent<Screen>>,
    mut selected: ResMut<Selected>,
) {
    for change in changes.read() {
        if let Some(screen) = change.entered
            && change.exited != Some(Screen::Settings)
        {
            selected.set(screen, 0);
        }
    }
}

#[derive(Component, Default)]
pub struct Button {
    /// From 0 at rest to 1 when selected.
    lit: f32,
    held: bool,
    /// From 0 to 1 while the mouse presses it down.
    down: f32,
}

/// The panel that a button is drawn on.
#[derive(Component)]
pub struct Face;

/// Text on a button, which moves this far to the right to make room for the arrow.
#[derive(Component)]
pub struct Label(f32);

/// The arrow that says which button is selected.
#[derive(Component)]
pub struct Marker;

/// How a button looks, with points on the page.
pub struct ButtonLook {
    pub corners: [(f32, f32); 4],
    size: f32,
    /// Where the label starts while the button is selected, and by how many degrees it turns.
    pub label_at: Vec2,
    pub turn: f32,
    pub marker_at: Vec2,
}

/// An ordinary button from its top left corner, its size, and that of its label.
pub fn slanted((x, y): (f32, f32), (width, height): (f32, f32), size: f32) -> ButtonLook {
    let middle = y + height / 2.0;
    ButtonLook {
        corners: [
            (x + 4.0, y + 2.0),
            (x + width, y),
            (x + width - 8.0, y + height),
            (x, y + height + 1.0),
        ],
        size,
        label_at: Vec2::new(x + 34.0 + 0.62 * size, middle + 0.35 * size),
        turn: 0.0,
        marker_at: Vec2::new(x + 22.0 + 0.31 * size, middle),
    }
}

/// A line of text on a button that starts at `at` while it is selected.
pub fn label(
    theme: &Theme,
    style: Style,
    at: Vec2,
    shift: f32,
    turn: f32,
    text: &str,
) -> impl Bundle {
    let turned = UiTransform::from_rotation(Rot2::degrees(turn));
    (Label(shift), theme.words(style, at, text), turned)
}

pub fn button<'a>(
    page: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    (screen, index, go): (Screen, usize, Go),
    text: &str,
    look: &ButtonLook,
) -> EntityCommands<'a> {
    let corners = look.corners.map(Vec2::from);
    let bounds = Rect::from_corners(corners[0], corners[2])
        .union(Rect::from_corners(corners[1], corners[3]));
    let choice = Choice {
        screen,
        index,
        does: Does::Go(go),
    };
    let mut button = page.spawn((
        choice,
        Button::default(),
        area(bounds.min, bounds.size()),
        UiTransform::IDENTITY,
    ));
    button
        .with_children(|button| {
            let shape = Shape::Quad(corners.map(|corner| corner - bounds.min));
            button.spawn((Face, Panel::new(shape, PAPER, Border::BUTTON)));
            let size = look.size * Vec2::new(0.62, 0.72);
            let at = look.marker_at - bounds.min - size / 2.0;
            button.spawn((
                Marker,
                theme.image("title/arrow.png", at, size),
                UiTransform::from_scale(Vec2::ZERO),
            ));
            let at = look.label_at - bounds.min;
            let shift = 10.0 + 0.62 * look.size;
            let style = black(look.size);
            button.spawn(label(theme, style, at, shift, look.turn, text));
        })
        .observe(select_hovered)
        .observe(select_pressed)
        .observe(confirm_clicked);
    button
}

pub fn show_buttons(
    time: Res<Time<Real>>,
    selected: Res<Selected>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<(&Choice, &mut Button, &mut UiTransform, &Children)>,
    mut faces: Query<&mut Panel, With<Face>>,
    mut labels: Query<(&Label, &mut UiTransform), Without<Button>>,
    mut markers: Query<&mut UiTransform, (With<Marker>, Without<Label>, Without<Button>)>,
) {
    let passed = frame_time(&time);
    for (choice, mut button, mut place, parts) in &mut buttons {
        let is_selected = selected.is(choice);
        button.held &= mouse.pressed(MouseButton::Left) && is_selected;
        let target = |on: bool| if on { 1.0 } else { 0.0 };
        button.lit = approach(button.lit, target(is_selected), 0.08, 0.08, passed);
        button.down = approach(button.down, target(button.held), 0.05, 0.05, passed);
        place.set_if_neq(UiTransform {
            translation: Val2::px(6.0 * button.lit, 3.0 * button.down),
            scale: Vec2::splat(1.0 + 0.03 * button.lit),
            ..default()
        });

        let (fill, border) = match (is_selected, button.held) {
            (true, true) => (YELLOW, Border::SELECTED.with_halo(0.0)),
            (true, false) => (YELLOW, Border::SELECTED),
            (false, _) => (PAPER, Border::BUTTON),
        };
        for &part in parts {
            if let Ok(mut face) = faces.get_mut(part)
                && (face.fill, face.border) != (fill, border)
            {
                face.fill = fill;
                face.border = border;
            } else if let Ok((label, mut place)) = labels.get_mut(part) {
                let translation = Val2::px(-label.0 * (1.0 - button.lit), 0);
                place.set_if_neq(UiTransform {
                    translation,
                    ..*place
                });
            } else if let Ok(mut place) = markers.get_mut(part) {
                place.set_if_neq(UiTransform::from_scale(Vec2::splat(button.lit)));
            }
        }
    }
}

/// What choices do to the game.
#[derive(SystemParam)]
pub struct Act<'w> {
    flow: Flow<'w>,
    settings: ResMut<'w, Settings>,
}

impl Act<'_> {
    fn confirm(&mut self, choice: &Choice) {
        match choice.does {
            Does::Go(to) => self.flow.go(to),
            // There is nothing to confirm about a slider.
            Does::Change(setting) => {
                if matches!(setting.control(), Control::Switch) {
                    let on = self.settings.is_on(setting);
                    self.settings.nudge(setting, if on { -1.0 } else { 1.0 });
                }
            }
        }
    }
}

/// Only when the mouse moves. If it merely lies where a page opens, the keys stay in charge.
pub fn select_hovered(
    moved: On<PointerMove>,
    screen: Res<State<Screen>>,
    mouse: Res<ButtonInput<MouseButton>>,
    choices: Query<&Choice>,
    mut selected: ResMut<Selected>,
) {
    // While dragging a slider, its row stays selected wherever the mouse goes.
    if let Ok(choice) = choices.get(moved.entity)
        && choice.screen == **screen
        && !mouse.pressed(MouseButton::Left)
    {
        selected.set(choice.screen, choice.index);
    }
}

pub fn select_pressed(
    press: On<PointerPress>,
    screen: Res<State<Screen>>,
    mut choices: Query<(&Choice, Option<&mut Button>)>,
    mut selected: ResMut<Selected>,
) {
    if let Ok((choice, button)) = choices.get_mut(press.entity)
        && choice.screen == **screen
        && press.button == PointerButton::Primary
    {
        selected.set(choice.screen, choice.index);
        if let Some(mut button) = button {
            button.held = true;
        }
    }
}

pub fn confirm_clicked(
    click: On<PointerClick>,
    screen: Res<State<Screen>>,
    choices: Query<&Choice>,
    mut act: Act,
) {
    if let Ok(choice) = choices.get(click.entity)
        && choice.screen == **screen
        && click.button == PointerButton::Primary
    {
        act.confirm(choice);
    }
}

/// Holding left or right keeps moving a slider, after a moment.
const REPEAT_AFTER: f32 = 0.35;
const REPEAT_EVERY: f32 = 0.05;

/// On the death screen, a jump that came too late shouldn't start the next Run.
const TOO_LATE_TO_JUMP: f32 = 0.5;

pub fn use_keys(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    choices: Query<&Choice>,
    pages: Query<&Page>,
    mut selected: ResMut<Selected>,
    mut held: Local<Option<f32>>,
    mut act: Act,
) {
    let before = held.take();
    let screen = **screen;
    let here = || choices.iter().filter(|choice| choice.screen == screen);
    let Some(last) = here().map(|choice| choice.index).max() else {
        return;
    };
    let count = last + 1;
    let index = selected.0[screen as usize];
    if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) {
        selected.set(screen, (index + 1) % count);
    }
    if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) {
        selected.set(screen, (index + count - 1) % count);
    }
    let Some(choice) = here().find(|choice| selected.is(choice)) else {
        return;
    };

    let just_died = screen == Screen::Dead
        && pages
            .iter()
            .any(|page| page.screen == screen && page.age < TOO_LATE_TO_JUMP);
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        || (keys.just_pressed(KeyCode::Space) && !just_died)
    {
        act.confirm(choice);
    }
    if screen == Screen::Dead && keys.just_pressed(KeyCode::KeyR) {
        act.flow.go(Go::Play);
    }

    if let Does::Change(setting) = choice.does {
        let (left, right) = (
            [KeyCode::ArrowLeft, KeyCode::KeyA],
            [KeyCode::ArrowRight, KeyCode::KeyD],
        );
        let direction = keys.any_pressed(right) as i8 as f32 - keys.any_pressed(left) as i8 as f32;
        let just_pressed = keys.any_just_pressed(left) || keys.any_just_pressed(right);
        // Only a press that began here counts, not a key still held from skating.
        *held = match before {
            _ if direction == 0.0 => None,
            _ if just_pressed => Some(0.0),
            _ => before.map(|held| held + frame_time(&time)),
        };
        let repeats = |held: Option<f32>| {
            let since = held.unwrap_or(0.0) - REPEAT_AFTER;
            (since / REPEAT_EVERY).max(-1.0).floor()
        };
        if direction != 0.0 && (just_pressed || repeats(*held) > repeats(before)) {
            let mut changed = act.settings.clone();
            changed.nudge(setting, direction);
            act.settings.set_if_neq(changed);
        }
    }
}
