//! The comic look shared by the HUD and the menus: colours, fonts, images and placement.
//!
//! Everything is placed in the pixels of a 1280x720 picture. A [`stage`] is that picture
//! pinned to a corner of the window, and [`UiScale`] makes it fit.

use std::collections::HashMap;

use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    prelude::*,
    text::FontAtlasSet,
    ui::UiSystems,
    window::PrimaryWindow,
};

use crate::{
    flow::Screen,
    settings::{Setting, Settings},
};

pub const DESIGN: Vec2 = Vec2::new(1280.0, 720.0);

pub const INK: Color = Color::srgb_u8(0x12, 0x0D, 0x1F);
pub const PAPER: Color = Color::srgb_u8(0xFF, 0xF7, 0xE6);
pub const YELLOW: Color = Color::srgb_u8(0xFF, 0xCB, 0x2E);
pub const YELLOW_PALE: Color = Color::srgb_u8(0xFF, 0xE6, 0x8A);
pub const PINK: Color = Color::srgb_u8(0xF2, 0x47, 0x8C);
pub const RED: Color = Color::srgb_u8(0xEE, 0x3B, 0x34);
pub const RED_DARK: Color = Color::srgb_u8(0xC4, 0x1F, 0x2C);
pub const RED_LIGHT: Color = Color::srgb_u8(0xFF, 0x9C, 0x8C);
pub const BLUE: Color = Color::srgb_u8(0x35, 0xA9, 0xDB);
pub const BLUE_DARK: Color = Color::srgb_u8(0x1D, 0x7C, 0xB0);
pub const BLUE_LIGHT: Color = Color::srgb_u8(0x5C, 0xC3, 0xE8);
pub const ORANGE: Color = Color::srgb_u8(0xFA, 0x73, 0x39);
pub const ORANGE_DARK: Color = Color::srgb_u8(0xCB, 0x5B, 0x36);
pub const GREEN: Color = Color::srgb_u8(0x7C, 0xC2, 0x4A);
/// The last difficulty.
pub const HOT: Color = Color::srgb_u8(0xFF, 0x6A, 0x5E);
pub const PENCIL: Color = Color::srgb_u8(0x4F, 0xA3, 0xD1);
pub const PENCIL_PALE: Color = Color::srgb_u8(0xDD, 0xEF, 0xF5);
/// Rule lines and slider tracks on paper.
pub const SHADE: Color = Color::srgb_u8(0xE9, 0xD9, 0xBC);
/// The unchosen half of a switch.
pub const OFF: Color = Color::srgb_u8(0xA9, 0x9B, 0xB8);

/// Fonts and images, compiled into the executable.
#[derive(Resource)]
pub struct Theme {
    knewave: Handle<Font>,
    grandstander: Handle<Font>,
    images: HashMap<&'static str, Handle<Image>>,
}

/// Compile in a file from `assets` and start loading it.
macro_rules! embed {
    ($app:expr, $file:expr) => {{
        embedded_asset!($app, concat!("../assets/", $file));
        let path = embedded_path!(concat!("../assets/", $file));
        let path = AssetPath::from_path_buf(path).with_source("embedded");
        $app.world().resource::<AssetServer>().load(path)
    }};
}

macro_rules! embed_images {
    ($app:expr, $($name:literal)*) => {
        HashMap::from([$(($name, embed!($app, concat!("ui/", $name)))),*])
    };
}

impl Theme {
    fn embed(app: &mut App) -> Self {
        Self {
            knewave: embed!(app, "fonts/Knewave-Regular.ttf"),
            grandstander: embed!(app, "fonts/Grandstander-Italic.ttf"),
            images: embed_images!(app,
                "hud/clock.png"
                "hud/crosshair.png"
                "hud/heart.png"
                "hud/hit_marker.png"
                "hud/kills.png"
                "hud/mouse_left.png"
                "hud/mouse_move.png"
                "hud/warning.png"
                "hud/whoosh.png"
                "items/chain_spark.png"
                "items/quick_trigger.png"
                "items/sticky_bomb.png"
                "items/volatile_heart.png"
                "title/arrow.png"
                "title/crash.png"
                "title/faceplant.png"
                "title/hero.png"
                "title/logo.png"
                "title/panel_splat.png"
                "title/panel_uh_oh.png"
                "title/skrrrt.png"
                "title/three_d.png"
            ),
        }
    }

    /// An image from `assets/ui`, with its top left corner at `at`.
    pub fn image(&self, name: &str, at: impl Into<Vec2>, size: impl Into<Vec2>) -> impl Bundle {
        let image = self.images.get(name);
        let image = image.unwrap_or_else(|| panic!("{name} is missing from Theme::embed"));
        (
            ImageNode::new(image.clone()),
            area(at, size),
            Pickable::IGNORE,
        )
    }

    /// One line of text, placed by its baseline. The node's middle sits on the point where
    /// the text is aligned, so turning or scaling it with a `UiTransform` pivots there.
    pub fn words(&self, style: Style, at: impl Into<Vec2>, text: impl Into<String>) -> impl Bundle {
        // From the top of a line to its baseline, for a line 1.2 times the font size.
        let (font, weight, italic, baseline) = match style.face {
            Face::Black => (&self.grandstander, 900, FontStyle::Italic, 0.834),
            Face::Bold => (&self.grandstander, 700, FontStyle::Italic, 0.834),
            Face::Heading => (&self.knewave, 400, FontStyle::Normal, 0.992),
        };
        let at = at.into();
        let half = DESIGN.x / 2.0;
        let mut node = area(
            (at.x - half, at.y - baseline * style.size),
            (half * 2.0, 1.2 * style.size),
        );
        match style.align {
            Justify::Right => node.padding.right = px(half),
            Justify::Center => {}
            _ => node.padding.left = px(half),
        }
        (
            Text::new(text),
            TextFont {
                font: font.into(),
                font_size: FontSize::Px(style.size),
                weight: FontWeight(weight),
                style: italic,
                ..default()
            },
            TextColor(style.color),
            TextLayout::justify(style.align),
            node,
            Pickable::IGNORE,
        )
    }
}

#[derive(Clone, Copy)]
enum Face {
    /// Grandstander at its heaviest, for nearly everything.
    Black,
    /// A lighter Grandstander, for second lines.
    Bold,
    /// Knewave, for the headings of panels.
    Heading,
}

/// How text looks. Ink and left-aligned, unless told otherwise.
#[derive(Clone, Copy)]
pub struct Style {
    face: Face,
    size: f32,
    color: Color,
    align: Justify,
}

const fn style(face: Face, size: f32) -> Style {
    Style {
        face,
        size,
        color: INK,
        align: Justify::Left,
    }
}

pub const fn black(size: f32) -> Style {
    style(Face::Black, size)
}

pub const fn bold(size: f32) -> Style {
    style(Face::Bold, size)
}

pub const fn heading(size: f32) -> Style {
    style(Face::Heading, size)
}

impl Style {
    pub const fn color(self, color: Color) -> Self {
        Self { color, ..self }
    }

    pub const fn centred(self) -> Self {
        let align = Justify::Center;
        Self { align, ..self }
    }

    pub const fn right(self) -> Self {
        let align = Justify::Right;
        Self { align, ..self }
    }
}

/// A node at a fixed place in its parent.
pub fn area(at: impl Into<Vec2>, size: impl Into<Vec2>) -> Node {
    let (at, size) = (at.into(), size.into());
    Node {
        position_type: PositionType::Absolute,
        left: px(at.x),
        top: px(at.y),
        width: px(size.x),
        height: px(size.y),
        ..default()
    }
}

/// Which part of the window a [`stage`] stays with when the window isn't 16:9.
#[derive(Clone, Copy)]
pub enum Pin {
    Centre,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// The 1280x720 picture that the design is drawn in, for things to be placed on.
pub fn stage(pin: Pin) -> impl Bundle {
    let node = area(Vec2::ZERO, DESIGN);
    let node = match pin {
        Pin::TopLeft => node,
        Pin::TopRight => Node {
            left: auto(),
            right: px(0),
            ..node
        },
        Pin::BottomLeft => Node {
            top: auto(),
            bottom: px(0),
            ..node
        },
        Pin::BottomRight => Node {
            left: auto(),
            top: auto(),
            right: px(0),
            bottom: px(0),
            ..node
        },
        Pin::Centre => Node {
            left: percent(50),
            top: percent(50),
            margin: UiRect {
                left: px(-DESIGN.x / 2.0),
                top: px(-DESIGN.y / 2.0),
                ..default()
            },
            ..node
        },
    };
    (node, Pickable::IGNORE)
}

/// Covers the window, whatever its shape.
pub fn cover(color: Color) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(color),
    )
}

/// How much to scale the design. The HUD size only counts while the HUD shows.
fn scale(window: Vec2, screen: Screen, settings: &Settings) -> f32 {
    let fit = (window / DESIGN).min_element();
    match screen {
        Screen::Playing => fit * settings.get(Setting::HudSize) / 100.0,
        _ => fit,
    }
}

fn fit_window(
    window: Single<&Window, With<PrimaryWindow>>,
    screen: Res<State<Screen>>,
    settings: Res<Settings>,
    mut ui_scale: ResMut<UiScale>,
    mut drawn_letters: ResMut<FontAtlasSet>,
) {
    let wanted = scale(window.size(), **screen, &settings);
    // A minimised window has no size.
    if wanted > 0.0 && ui_scale.0 != wanted {
        ui_scale.0 = wanted;
        // Every size of text gets drawn again for the new scale. Bevy never forgets the old ones
        // by itself, and dragging the window's edge goes through hundreds of scales.
        drawn_letters.clear();
    }
}

pub fn plugin(app: &mut App) {
    let theme = Theme::embed(app);
    app.insert_resource(theme)
        .add_systems(PostUpdate, fit_window.before(UiSystems::Prepare));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_design_fits_any_window() {
        let mut settings = Settings::default();
        let menu = |size: Vec2, settings: &Settings| scale(size, Screen::Title, settings);
        assert_eq!(menu(DESIGN, &settings), 1.0);
        assert_eq!(menu(Vec2::new(2560.0, 1440.0), &settings), 2.0);
        // Limited by the height when wide, and by the width when tall.
        assert_eq!(menu(Vec2::new(3440.0, 1440.0), &settings), 2.0);
        assert_eq!(menu(Vec2::new(640.0, 1000.0), &settings), 0.5);

        settings.set(Setting::HudSize, 130.0);
        assert_eq!(menu(DESIGN, &settings), 1.0);
        assert!((scale(DESIGN, Screen::Playing, &settings) - 1.3).abs() < 1e-6);
    }
}
