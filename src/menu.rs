//! The menus: title, pause, settings and death. Each page has its own file, and the pieces
//! that several of them have are here.

mod choices;
mod death;
mod pages;
mod pause;
mod settings;
mod title;

use bevy::prelude::*;

pub use choices::use_keys;

use crate::{
    demo::is_scripted,
    flow::{GameState, Screen},
    panel::{Border, Panel},
    parts::keycap,
    theme::{BLUE, BLUE_LIGHT, INK, PAPER, Theme, area, black, heading},
};

/// The blue panel that holds the buttons.
fn menu_panel(corners: [(f32, f32); 4], border: Border, rays_from: (f32, f32)) -> Panel {
    Panel::quad(corners, BLUE, border).rays(rays_from, 15.0, BLUE_LIGHT)
}

/// The heading of a page or sheet, turned around its top left corner like the panel below it.
fn plate(
    page: &mut ChildSpawnerCommands,
    theme: &Theme,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    fill: Color,
    degrees: f32,
    (label, size): (&str, f32),
) {
    // Turning goes around the middle, so move the middle to where it ends up.
    let turn = Rot2::degrees(degrees);
    let half = Vec2::new(width, height) / 2.0;
    let at = Vec2::new(x, y) + turn * half - half;
    page.spawn((
        area(at, (width, height)),
        UiTransform::from_rotation(turn),
        Pickable::IGNORE,
    ))
    .with_children(|plate| {
        let corners = [
            (6.0, 3.0),
            (width + 8.0, 0.0),
            (width, height),
            (0.0, height + 3.0),
        ];
        plate.spawn(Panel::quad(corners, fill, Border::HEADING));
        let middle = (width / 2.0 + 2.0, height / 2.0 + 0.35 * size);
        plate.spawn(theme.words(heading(size).centred(), middle, label));
    });
}

/// A key with an arrow, turned clockwise from pointing up.
fn arrow_key(page: &mut ChildSpawnerCommands, theme: &Theme, (x, y): (f32, f32), degrees: f32) {
    keycap(page, theme, (x, y), (26.0, 26.0), "", 16.0);
    page.spawn((
        theme.image("title/arrow.png", (x + 7.5, y + 6.0), (10.0, 12.0)),
        UiTransform::from_rotation(Rot2::degrees(degrees - 90.0)),
    ));
}

/// Which keys to use, for pages with buttons only.
fn key_hints(page: &mut ChildSpawnerCommands, theme: &Theme, (x, y): (f32, f32)) {
    let corners = [
        (x, y),
        (x + 248.0, y - 2.0),
        (x + 244.0, y + 29.0),
        (x - 2.0, y + 30.0),
    ];
    let hint = black(16.0).color(PAPER);
    page.spawn(Panel::quad(corners, INK, Border::NONE));
    arrow_key(page, theme, (x + 8.0, y + 1.0), 0.0);
    arrow_key(page, theme, (x + 38.0, y + 1.0), 180.0);
    page.spawn(theme.words(hint, (x + 72.0, y + 21.0), "Choose"));
    keycap(
        page,
        theme,
        (x + 136.0, y + 1.0),
        (56.0, 26.0),
        "Enter",
        15.0,
    );
    page.spawn(theme.words(hint, (x + 200.0, y + 21.0), "Go!"));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<choices::Selected>()
        .add_systems(Startup, pages::spawn_wash)
        .add_systems(OnEnter(GameState::Title), title::open)
        .add_systems(OnEnter(Screen::Pause), pause::open)
        .add_systems(OnEnter(Screen::Settings), settings::open)
        .add_systems(OnEnter(Screen::Dead), death::open)
        .add_systems(
            Update,
            (
                (choices::select_first, use_keys.run_if(not(is_scripted))).chain(),
                (pages::turn_pages, pages::wash, choices::show_buttons),
                (settings::show_rows, settings::show_controls),
                death::count_up,
                title::move_hero,
                title::drift.run_if(in_state(GameState::Title)),
            )
                .chain(),
        );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{
        camera::NormalizedRenderTarget,
        ecs::system::RunSystemOnce,
        picking::{
            backend::HitData,
            pointer::{Location, PointerId},
        },
        state::app::StatesPlugin,
        text::FontAtlasSet,
        time::TimeUpdateStrategy,
        ui::ComputedUiRenderTargetInfo,
        window::{CursorOptions, PrimaryWindow, WindowFocused, WindowRef},
    };

    use super::{
        choices::{Choice, Selected},
        pages::Page,
        *,
    };
    use crate::{
        demo::Options,
        enemy::Run,
        flow::{self, Flow, Go, HeldFromMenu},
        items::Inventory,
        player::Player,
        rng::Rng,
        settings::{Setting, Settings},
        theme,
    };

    /// The menus as they are in the game, except that nothing is drawn.
    struct Menus {
        app: App,
        window: Entity,
    }

    impl Menus {
        fn start() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    20,
                )))
                .init_asset::<Image>()
                .init_asset::<Font>()
                .init_resource::<UiScale>()
                .init_resource::<FontAtlasSet>()
                .init_resource::<Options>()
                .init_resource::<Settings>()
                .init_resource::<Run>()
                .insert_resource(Rng::new(1))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<ButtonInput<MouseButton>>()
                .add_message::<WindowFocused>();
            let window = app
                .world_mut()
                .spawn((Window::default(), PrimaryWindow, CursorOptions::default()))
                .id();
            app.world_mut().spawn((Player, Inventory::default()));
            app.add_plugins((flow::plugin, theme::plugin, plugin));
            let mut menus = Self { app, window };
            menus.wait(1);
            menus
        }

        /// Start, and go straight to some screen.
        fn at(to: &[Go]) -> Self {
            let mut menus = Self::start();
            to.iter().for_each(|&to| menus.go(to));
            menus
        }

        fn wait(&mut self, frames: usize) {
            (0..frames).for_each(|_| self.app.update());
        }

        fn go(&mut self, to: Go) {
            let world = self.app.world_mut();
            world
                .run_system_once(move |mut flow: Flow| flow.go(to))
                .unwrap();
            self.wait(2);
        }

        fn die(&mut self) {
            let mut game = self.app.world_mut().resource_mut::<NextState<GameState>>();
            game.set(GameState::Dead);
            self.wait(2);
        }

        fn hold(&mut self, key: KeyCode, frames: usize) {
            self.keys().press(key);
            for _ in 0..frames {
                self.app.update();
                self.keys().clear();
            }
        }

        /// Press and let go, and return the screen that leads to.
        fn press(&mut self, key: KeyCode) -> Screen {
            self.hold(key, 1);
            self.keys().release(key);
            self.wait(1);
            self.keys().clear();
            self.screen()
        }

        fn keys(&mut self) -> Mut<'_, ButtonInput<KeyCode>> {
            self.app.world_mut().resource_mut()
        }

        fn screen(&self) -> Screen {
            **self.app.world().resource::<State<Screen>>()
        }

        fn selected(&self) -> usize {
            self.app.world().resource::<Selected>().0[self.screen() as usize]
        }

        fn shown(&self, setting: Setting) -> String {
            self.app.world().resource::<Settings>().shown(setting)
        }

        fn choice(&mut self, screen: Screen, index: usize) -> Entity {
            let world = self.app.world_mut();
            let mut choices = world.query::<(Entity, &Choice)>();
            let found = choices
                .iter(world)
                .find(|(_, choice)| choice.screen == screen && choice.index == index);
            found.expect("no such choice").0
        }

        fn track(&mut self, setting: Setting) -> Entity {
            let world = self.app.world_mut();
            let mut tracks = world.query::<(Entity, &super::settings::Track)>();
            let found = tracks.iter(world).find(|(_, track)| track.is_for(setting));
            found.expect("no such slider").0
        }

        fn pointer(&self, at: Vec2) -> Pointer {
            let window = WindowRef::Entity(self.window).normalize(None).unwrap();
            let target = NormalizedRenderTarget::Window(window);
            let position = at;
            Pointer::new(PointerId::Mouse, Location { target, position })
        }

        fn hover(&mut self, entity: Entity) {
            let pointer = self.pointer(Vec2::ZERO);
            self.app.world_mut().trigger(PointerMove {
                entity,
                pointer,
                hit: HitData::new(entity, 0.0, None, None),
                delta: Vec2::X,
            });
            self.wait(1);
        }

        fn click(&mut self, entity: Entity, button: PointerButton) -> Screen {
            let pointer = self.pointer(Vec2::ZERO);
            self.app.world_mut().trigger(PointerClick {
                entity,
                pointer,
                button,
                hit: HitData::new(entity, 0.0, None, None),
                duration: Duration::from_millis(80),
                count: 1,
            });
            self.wait(2);
            self.screen()
        }
    }

    #[test]
    fn keys_walk_through_every_page_and_around() {
        for (to, count) in [
            (&[][..], 3),
            (&[Go::Settings], 7),
            (&[Go::Play, Go::Pause], 4),
        ] {
            let mut menus = Menus::at(to);
            for (down, up) in [
                (KeyCode::ArrowDown, KeyCode::ArrowUp),
                (KeyCode::KeyS, KeyCode::KeyW),
            ] {
                assert_eq!(menus.selected(), 0);
                for step in 1..=count {
                    menus.press(down);
                    assert_eq!(menus.selected(), step % count);
                }
                menus.press(up);
                assert_eq!(menus.selected(), count - 1, "from the first to the last");
                menus.press(down);
            }
        }
    }

    #[test]
    fn confirming_does_what_the_button_says() {
        let enter_after = |to: &[Go], downs: usize, confirm: KeyCode| {
            let mut menus = Menus::at(to);
            (0..downs).for_each(|_| {
                menus.press(KeyCode::ArrowDown);
            });
            menus.press(confirm)
        };
        assert_eq!(enter_after(&[], 0, KeyCode::Enter), Screen::Playing);
        assert_eq!(enter_after(&[], 0, KeyCode::Space), Screen::Playing);
        assert_eq!(enter_after(&[], 1, KeyCode::NumpadEnter), Screen::Settings);
        let pause = [Go::Play, Go::Pause];
        assert_eq!(enter_after(&pause, 0, KeyCode::Space), Screen::Playing);
        assert_eq!(enter_after(&pause, 1, KeyCode::Enter), Screen::Settings);
        assert_eq!(enter_after(&pause, 2, KeyCode::Enter), Screen::Playing);
        assert_eq!(enter_after(&pause, 3, KeyCode::Enter), Screen::Title);

        let mut menus = Menus::at(&[]);
        menus.press(KeyCode::ArrowUp);
        menus.press(KeyCode::Enter);
        assert!(menus.app.should_exit().is_some(), "Quit");
    }

    #[test]
    fn after_the_settings_you_are_back_where_you_left() {
        for (to, from) in [
            (&[][..], Screen::Title),
            (&[Go::Play, Go::Pause], Screen::Pause),
        ] {
            let mut menus = Menus::at(to);
            menus.press(KeyCode::ArrowDown);
            assert_eq!(menus.press(KeyCode::Enter), Screen::Settings);
            menus.press(KeyCode::ArrowDown);
            assert_eq!(menus.press(KeyCode::Escape), from);
            assert_eq!(menus.selected(), 1, "on Settings");
            // The next time starts at the top again.
            assert_eq!(menus.press(KeyCode::Enter), Screen::Settings);
            assert_eq!(menus.selected(), 0);
        }
        // So does pausing.
        let mut menus = Menus::at(&[Go::Play, Go::Pause]);
        menus.press(KeyCode::ArrowDown);
        assert_eq!(menus.press(KeyCode::Escape), Screen::Playing);
        assert_eq!(menus.press(KeyCode::Escape), Screen::Pause);
        assert_eq!(menus.selected(), 0);
    }

    #[test]
    fn keys_change_the_settings() {
        let mut menus = Menus::at(&[Go::Settings]);
        menus.press(KeyCode::ArrowRight);
        menus.press(KeyCode::KeyD);
        assert_eq!(menus.shown(Setting::MouseSensitivity), "1.2");
        menus.press(KeyCode::ArrowLeft);
        menus.press(KeyCode::KeyA);
        menus.press(KeyCode::KeyA);
        assert_eq!(menus.shown(Setting::MouseSensitivity), "0.9");
        menus.press(KeyCode::Enter);
        assert_eq!(menus.shown(Setting::MouseSensitivity), "0.9");

        // Holding the key gets to the end of the slider.
        menus.hold(KeyCode::ArrowRight, 10);
        assert_eq!(menus.shown(Setting::MouseSensitivity), "1.0", "not yet");
        menus.hold(KeyCode::ArrowRight, 60);
        menus.keys().reset_all();
        assert_eq!(menus.shown(Setting::MouseSensitivity), "2.0");

        // A key that was already down when the page opened does nothing.
        menus.go(Go::Back);
        menus.hold(KeyCode::KeyA, 1);
        menus.go(Go::Settings);
        menus.wait(60);
        menus.keys().reset_all();
        assert_eq!(menus.shown(Setting::MouseSensitivity), "2.0");

        menus.press(KeyCode::ArrowDown);
        for (key, shown) in [
            (KeyCode::Space, "On"),
            (KeyCode::Enter, "Off"),
            (KeyCode::ArrowRight, "On"),
            (KeyCode::ArrowRight, "On"),
            (KeyCode::ArrowLeft, "Off"),
        ] {
            menus.press(key);
            assert_eq!(menus.shown(Setting::InvertLook), shown);
        }
    }

    #[test]
    fn the_mouse_selects_and_confirms() {
        let mut menus = Menus::at(&[]);
        let settings = menus.choice(Screen::Title, 1);
        menus.hover(settings);
        assert_eq!(menus.selected(), 1);
        let click = menus.click(settings, PointerButton::Secondary);
        assert_eq!(click, Screen::Title);
        let click = menus.click(settings, PointerButton::Primary);
        assert_eq!(click, Screen::Settings);

        // The title is still there behind the settings, but only to look at.
        let play = menus.choice(Screen::Title, 0);
        menus.hover(play);
        assert_eq!(menus.click(play, PointerButton::Primary), Screen::Settings);

        let row = menus.choice(Screen::Settings, 3);
        menus.hover(row);
        menus.click(row, PointerButton::Primary);
        assert_eq!(menus.shown(Setting::SpeedLines), "Off");
        assert_eq!(menus.selected(), 3);
        let back = menus.choice(Screen::Settings, 6);
        assert_eq!(menus.click(back, PointerButton::Primary), Screen::Title);
    }

    #[test]
    fn a_slider_follows_the_mouse() {
        let mut menus = Menus::at(&[Go::Settings]);
        let track = menus.track(Setting::FieldOfView);
        // 324 pixels wide, so that the knob's middle can travel 286 from x = 400.
        let node = ComputedNode {
            size: Vec2::new(324.0, 38.0),
            ..default()
        };
        let place = UiGlobalTransform::from_translation(Vec2::new(543.0, 300.0));
        menus
            .app
            .world_mut()
            .entity_mut(track)
            .insert((node, place));

        // However large the page is drawn, and on however fine a display.
        for (ui_scale, display) in [(1.0_f32, 1.0_f32), (1.25, 2.0), (0.5, 1.0)] {
            let mut target = ComputedUiRenderTargetInfo::default();
            // Bevy works this out from the camera, which these tests don't have.
            let scale = target.get_field_mut::<f32>("scale_factor");
            *scale.expect("Bevy's name for it") = ui_scale * display;
            menus.app.world_mut().entity_mut(track).insert(target);
            menus.app.insert_resource(UiScale(ui_scale));

            for (x, shown) in [
                (400.0, "50°"),
                (543.0, "65°"),
                (686.0, "80°"),
                (2000.0, "80°"),
                (-50.0, "50°"),
            ] {
                let pointer = menus.pointer(Vec2::new(x, 900.0) / display);
                menus.app.world_mut().trigger(PointerDrag {
                    entity: track,
                    pointer,
                    button: PointerButton::Primary,
                    distance: Vec2::X,
                    delta: Vec2::X,
                });
                assert_eq!(menus.shown(Setting::FieldOfView), shown);
            }
        }
    }

    #[test]
    fn the_press_that_confirms_does_not_reach_the_run() {
        let mut menus = Menus::at(&[]);
        menus.hold(KeyCode::Space, 3);
        assert_eq!(menus.screen(), Screen::Playing);
        let held = |menus: &Menus| menus.app.world().resource::<HeldFromMenu>().jump;
        // Still held, and repeating.
        for _ in 0..40 {
            menus.hold(KeyCode::Space, 1);
            assert!(held(&menus));
        }
        menus.keys().release(KeyCode::Space);
        menus.wait(1);
        assert!(!held(&menus));
        menus.hold(KeyCode::Space, 2);
        assert!(!held(&menus), "this one is a jump");
    }

    #[test]
    fn a_late_jump_does_not_skip_the_death_screen() {
        let mut menus = Menus::at(&[Go::Play]);
        menus.die();
        assert_eq!(menus.press(KeyCode::Space), Screen::Dead);
        menus.wait(30);
        assert_eq!(menus.press(KeyCode::Space), Screen::Playing);

        // Other keys work at once, and R whatever is selected.
        menus.die();
        assert_eq!(menus.press(KeyCode::Enter), Screen::Playing);
        menus.die();
        menus.press(KeyCode::ArrowDown);
        assert_eq!(menus.press(KeyCode::KeyR), Screen::Playing);
        menus.die();
        menus.press(KeyCode::ArrowDown);
        assert_eq!(menus.press(KeyCode::Enter), Screen::Title);
    }

    #[test]
    fn pages_make_way_for_each_other() {
        let mut menus = Menus::at(&[]);
        let pages = |menus: &mut Menus, frames| {
            menus.wait(frames);
            let world = menus.app.world_mut();
            let mut pages = world.query::<&Page>();
            pages
                .iter(world)
                .map(|page| page.screen)
                .collect::<Vec<_>>()
        };
        menus.go(Go::Settings);
        assert_eq!(pages(&mut menus, 30).len(), 2, "the title stays behind");
        menus.go(Go::Back);
        assert_eq!(pages(&mut menus, 30), [Screen::Title]);
        menus.go(Go::Play);
        assert_eq!(pages(&mut menus, 30), []);
        // However quickly you change your mind.
        for _ in 0..5 {
            menus.go(Go::Pause);
            menus.go(Go::Back);
        }
        menus.go(Go::Pause);
        assert_eq!(pages(&mut menus, 30), [Screen::Pause]);
    }
}
