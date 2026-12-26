//! Which screen you're on, and how to get from one to another.
//!
//! What a menu or key does goes through [`Flow::go`]. Everything else only asks which
//! [`Screen`] is up.

use bevy::{
    ecs::{
        message::{MessageRegistry, ShouldUpdateMessages},
        system::SystemParam,
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused},
};

use crate::{
    Step,
    demo::is_scripted,
    net::{self, Role},
};

/// Where the Run is. Entering `Playing` always starts a new one.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    #[default]
    Title,
    Playing,
    Dead,
}

/// A menu opened on top of the title or the Run.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Overlay {
    #[default]
    None,
    Pause,
    Settings,
}

/// The screen that is up and takes the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    Title,
    Playing,
    Pause,
    Settings,
    Dead,
}

impl ComputedStates for Screen {
    type SourceStates = (GameState, Overlay);

    fn compute((game, overlay): Self::SourceStates) -> Option<Self> {
        Some(match (game, overlay) {
            (_, Overlay::Settings) => Self::Settings,
            (_, Overlay::Pause) => Self::Pause,
            (GameState::Title, _) => Self::Title,
            (GameState::Playing, _) => Self::Playing,
            (GameState::Dead, _) => Self::Dead,
        })
    }
}

/// For everything that belongs to one Run. It stays visible behind the death screen, and is
/// gone before the next Run spawns or the title shows.
pub fn part_of_run() -> impl Bundle {
    DespawnWhen::<GameState>::new(|change| change.entered != Some(GameState::Dead))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    /// Start a new Run, whatever was going on.
    Play,
    Pause,
    Settings,
    /// Close the menu on top. From the pause menu, that resumes the Run.
    Back,
    Title,
    Quit,
}

#[derive(SystemParam)]
pub struct Flow<'w> {
    screen: Res<'w, State<Screen>>,
    game: Res<'w, State<GameState>>,
    next_game: ResMut<'w, NextState<GameState>>,
    next_overlay: ResMut<'w, NextState<Overlay>>,
    exit: MessageWriter<'w, AppExit>,
    role: Option<Res<'w, Role>>,
}

impl Flow<'_> {
    pub fn go(&mut self, to: Go) {
        let joined = self.role.as_deref() == Some(&Role::Joined);
        match to {
            // A Run that the Host runs is the Host's to start again.
            Go::Play if joined && **self.game == GameState::Playing => {}
            Go::Play => {
                self.next_game.set(GameState::Playing);
                self.next_overlay.set_if_different(Overlay::None);
            }
            Go::Pause if **self.screen == Screen::Playing => {
                self.next_overlay.set_if_different(Overlay::Pause);
            }
            Go::Pause => {}
            Go::Settings => self.next_overlay.set_if_different(Overlay::Settings),
            Go::Back => {
                let from_run =
                    **self.screen == Screen::Settings && **self.game == GameState::Playing;
                self.next_overlay.set_if_different(match from_run {
                    true => Overlay::Pause,
                    false => Overlay::None,
                });
            }
            Go::Title => {
                self.next_game.set_if_different(GameState::Title);
                self.next_overlay.set_if_different(Overlay::None);
            }
            Go::Quit => {
                self.exit.write(AppExit::Success);
            }
        }
    }
}

fn escape(keys: Res<ButtonInput<KeyCode>>, screen: Res<State<Screen>>, mut flow: Flow) {
    if keys.just_pressed(KeyCode::Escape) {
        flow.go(match **screen {
            Screen::Playing => Go::Pause,
            _ => Go::Back,
        });
    }
}

/// Switching to another window shouldn't cost you the Run, or keep hold of the mouse.
fn pause_when_out_of_focus(mut focus: MessageReader<WindowFocused>, mut flow: Flow) {
    if focus.read().any(|change| !change.focused) {
        flow.go(Go::Pause);
    }
}

/// A menu over a Run stops its time, and with it everything that moves or fades. A shared Run
/// can't wait for one player, so it goes on behind the menu.
fn stop_time(
    game: Res<State<GameState>>,
    overlay: Res<State<Overlay>>,
    role: Option<Res<Role>>,
    mut time: ResMut<Time<Virtual>>,
    mut messages: ResMut<MessageRegistry>,
) {
    let stopped =
        **game == GameState::Playing && **overlay != Overlay::None && !net::is_shared(role);
    if stopped {
        // Old messages are normally cleared after a fixed step, and there are none now. Without
        // this, every mouse move in a menu would stay in memory until you resume.
        messages.should_update = ShouldUpdateMessages::Ready;
    }
    if stopped && !time.is_paused() {
        time.pause();
    } else if !stopped && time.is_paused() {
        time.unpause();
    }
}

fn hold_mouse(
    screen: Res<State<Screen>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let held = **screen == Screen::Playing;
    if cursor.visible == held {
        cursor.visible = !held;
        cursor.grab_mode = match held {
            true => CursorGrabMode::Locked,
            false => CursorGrabMode::None,
        };
    }
}

/// What was pressed while a menu was up and is still down. That press was for the menu, so the
/// Run should ignore it until it is let go. Something held since before the menu carries on, so
/// that pausing doesn't throw you off a wall.
#[derive(Resource, Default)]
pub struct HeldFromMenu {
    pub jump: bool,
    pub fire: bool,
}

fn notice_presses(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    screen: Res<State<Screen>>,
    mut held: ResMut<HeldFromMenu>,
) {
    let in_menu = **screen != Screen::Playing;
    held.jump |= in_menu && keys.just_pressed(KeyCode::Space);
    held.jump &= keys.pressed(KeyCode::Space);
    held.fire |= in_menu && buttons.just_pressed(MouseButton::Left);
    held.fire &= buttons.pressed(MouseButton::Left);
}

pub fn plugin(app: &mut App) {
    app.init_state::<GameState>()
        .init_state::<Overlay>()
        .init_resource::<HeldFromMenu>()
        .add_computed_state::<Screen>()
        // A menu blocks the Run completely: no input reaches it and nothing in it acts. In a
        // shared Run only the input is blocked.
        .configure_sets(
            Update,
            (Step::Move, Step::Attack, Step::Damage)
                .run_if(in_state(Screen::Playing).or_else(net::goes_on_behind_menus)),
        )
        .add_systems(
            Update,
            (
                (stop_time, notice_presses),
                (escape, pause_when_out_of_focus, hold_mouse).run_if(not(is_scripted)),
            )
                .before(Step::Input),
        );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{ecs::system::RunSystemOnce, state::app::StatesPlugin, time::TimeUpdateStrategy};

    use super::*;
    use crate::demo::Options;

    /// Counts how often the Run got to act and how much of its time passed.
    #[derive(Resource, Default)]
    struct Played {
        steps: u32,
        seconds: f32,
    }

    #[derive(Component)]
    struct Hero;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .init_resource::<Played>()
            .init_resource::<Options>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<WindowFocused>()
            .add_plugins(plugin)
            .add_systems(OnEnter(GameState::Playing), |mut commands: Commands| {
                commands.spawn((Hero, part_of_run()));
            })
            .add_systems(
                Update,
                (|mut played: ResMut<Played>, time: Res<Time>| {
                    played.steps += 1;
                    played.seconds += time.delta_secs();
                })
                .in_set(Step::Move),
            );
        app.world_mut()
            .spawn((PrimaryWindow, CursorOptions::default()));
        app.update();
        app
    }

    /// Go somewhere, and leave a few frames for it to settle.
    fn go(app: &mut App, to: Go) {
        app.world_mut()
            .run_system_once(move |mut flow: Flow| flow.go(to))
            .unwrap();
        (0..3).for_each(|_| app.update());
    }

    fn screen(app: &App) -> Screen {
        **app.world().resource::<State<Screen>>()
    }

    fn heroes(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<Hero>>()
            .iter(world)
            .collect()
    }

    fn mouse_is_held(app: &mut App) -> bool {
        let world = app.world_mut();
        let cursor = world.query::<&CursorOptions>().single(world).unwrap();
        cursor.grab_mode == CursorGrabMode::Locked && !cursor.visible
    }

    #[test]
    fn pausing_stops_the_run_and_resuming_continues_it() {
        let mut app = app();
        assert_eq!(screen(&app), Screen::Title);
        assert!(!mouse_is_held(&mut app));

        go(&mut app, Go::Play);
        assert!(app.world().resource::<Played>().seconds > 0.0);
        assert!(mouse_is_held(&mut app));
        let hero = heroes(&mut app);

        go(&mut app, Go::Pause);
        assert_eq!(screen(&app), Screen::Pause);
        assert!(!mouse_is_held(&mut app));
        let steps = app.world().resource::<Played>().steps;
        let elapsed = app.world().resource::<Time>().elapsed();
        (0..60).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Played>().steps, steps);
        assert_eq!(app.world().resource::<Time>().elapsed(), elapsed);

        // Through the settings and back, the Run is still waiting.
        go(&mut app, Go::Settings);
        assert_eq!(screen(&app), Screen::Settings);
        go(&mut app, Go::Back);
        assert_eq!(screen(&app), Screen::Pause);
        assert_eq!(app.world().resource::<Time>().elapsed(), elapsed);

        go(&mut app, Go::Back);
        assert_eq!(screen(&app), Screen::Playing);
        assert!(app.world().resource::<Played>().steps > steps);
        assert!(app.world().resource::<Time>().elapsed() > elapsed);
        assert_eq!(heroes(&mut app), hero, "the same Run");
    }

    #[test]
    fn a_new_run_replaces_the_old_one() {
        let mut app = app();
        go(&mut app, Go::Play);
        let first = heroes(&mut app);
        go(&mut app, Go::Pause);
        go(&mut app, Go::Play);
        assert_eq!(screen(&app), Screen::Playing);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        let second = heroes(&mut app);
        assert_eq!(second.len(), 1);
        assert_ne!(first, second);

        // It stays in view behind the death screen, but not behind the title.
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Dead);
        (0..3).for_each(|_| app.update());
        assert_eq!(screen(&app), Screen::Dead);
        assert_eq!(heroes(&mut app), second);
        go(&mut app, Go::Title);
        assert_eq!(screen(&app), Screen::Title);
        assert!(heroes(&mut app).is_empty());
    }

    #[test]
    fn escape_pauses_and_goes_back() {
        let mut app = app();
        let escape = |app: &mut App| {
            let keys = |app: &mut App, change: fn(&mut ButtonInput<KeyCode>)| {
                change(&mut app.world_mut().resource_mut());
                app.update();
            };
            keys(app, |keys| keys.press(KeyCode::Escape));
            keys(app, |keys| keys.reset_all());
            screen(app)
        };
        assert_eq!(escape(&mut app), Screen::Title, "nothing to go back to");
        go(&mut app, Go::Play);
        assert_eq!(escape(&mut app), Screen::Pause);
        assert_eq!(escape(&mut app), Screen::Playing);
    }

    #[test]
    fn a_menu_does_not_collect_messages() {
        let mut app = app();
        go(&mut app, Go::Play);
        go(&mut app, Go::Pause);
        for _ in 0..60 {
            app.world_mut().write_message(WindowFocused {
                window: Entity::PLACEHOLDER,
                focused: true,
            });
            app.update();
        }
        let waiting = app.world().resource::<Messages<WindowFocused>>().len();
        assert!(waiting <= 2, "{waiting} left");
    }

    #[test]
    fn only_a_press_in_a_menu_is_kept_from_the_run() {
        let mut app = app();
        let space = |app: &mut App, change: fn(&mut ButtonInput<KeyCode>)| {
            change(&mut app.world_mut().resource_mut());
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
            app.world().resource::<HeldFromMenu>().jump
        };
        go(&mut app, Go::Play);
        assert!(!space(&mut app, |keys| keys.press(KeyCode::Space)));
        go(&mut app, Go::Pause);
        go(&mut app, Go::Back);
        assert!(!space(&mut app, |_| {}), "held since before the pause");

        go(&mut app, Go::Pause);
        space(&mut app, |keys| keys.release(KeyCode::Space));
        assert!(space(&mut app, |keys| keys.press(KeyCode::Space)));
        go(&mut app, Go::Back);
        assert!(space(&mut app, |_| {}), "still held from the menu");
        assert!(!space(&mut app, |keys| keys.release(KeyCode::Space)));
        assert!(!space(&mut app, |keys| keys.press(KeyCode::Space)));
    }

    #[test]
    fn losing_focus_pauses_the_run_but_not_the_title() {
        let mut app = app();
        let lose_focus = |app: &mut App| {
            app.world_mut().write_message(WindowFocused {
                window: Entity::PLACEHOLDER,
                focused: false,
            });
            (0..3).for_each(|_| app.update());
        };
        lose_focus(&mut app);
        assert_eq!(screen(&app), Screen::Title);
        go(&mut app, Go::Play);
        lose_focus(&mut app);
        assert_eq!(screen(&app), Screen::Pause);
    }
}
