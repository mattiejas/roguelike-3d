//! Inked comic panels: slanted, with an uneven pen line, halftone shadows, and torn meters.
//!
//! Spawn a [`Panel`] as a child of a `Node` and give its corners in that node's pixels. Its
//! own node and material follow from it, also when it changes later on. The drawing itself
//! happens in `panel.wesl`.

use bevy::{
    asset::embedded_asset,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    ui::UiSystems,
};

use crate::theme::{INK, PAPER, PENCIL, PENCIL_PALE};

#[derive(Component, Clone, Debug)]
#[require(Node, Pickable = Pickable::IGNORE)]
pub struct Panel {
    pub shape: Shape,
    pub border: Border,
    pub fill: Color,
    pub split: Option<Split>,
    pub rays: Option<Rays>,
    pub dots: Option<Dots>,
    pub bar: Option<Bar>,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Four corners, clockwise from the top left.
    Quad([Vec2; 4]),
    /// Paper everywhere but inside these corners, where the world shows through.
    Page([Vec2; 4]),
    Burst {
        centre: Vec2,
        radius: f32,
        spikes: u32,
    },
    /// The scalloped, shimmering frame of a Rare Item.
    Foil { centre: Vec2, radius: f32 },
}

/// The line around a panel, and what lies between it and whatever is behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Widths of the top, right, bottom and left edge. A heavier bottom is what makes it look
    /// drawn by hand.
    pub pen: [f32; 4],
    pub ink: Color,
    /// Width of the paper rim outside the ink.
    pub halo: f32,
    /// How far down and to the right the halftone shadow falls.
    pub shadow: f32,
}

impl Border {
    pub const PAGE: Self = Self::pen(5.0, 6.0, 9.0, 5.0).with_halo(4.0);
    pub const SHEET: Self = Self::pen(4.0, 6.0, 9.0, 4.0).with_shadow(6.0);
    pub const HEADING: Self = Self::pen(5.0, 6.0, 10.0, 5.0).with_halo(4.0);
    pub const BUTTON: Self = Self::pen(3.0, 4.0, 6.5, 3.5).with_shadow(5.0);
    pub const SELECTED: Self = Self::pen(4.0, 5.0, 8.0, 4.0).with_halo(4.0);
    pub const HUD: Self = Self::pen(3.0, 4.5, 6.5, 3.5).with_shadow(5.0);
    pub const PLATE: Self = Self::NONE.with_halo(3.0);
    pub const NONE: Self = Self::pen(0.0, 0.0, 0.0, 0.0);
    pub const KEYCAP: Self = Self::pen(2.2, 2.5, 5.5, 2.2);

    pub const fn pen(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            pen: [top, right, bottom, left],
            ink: INK,
            halo: 0.0,
            shadow: 0.0,
        }
    }

    pub const fn with_halo(self, halo: f32) -> Self {
        Self { halo, ..self }
    }

    pub const fn with_shadow(self, shadow: f32) -> Self {
        Self { shadow, ..self }
    }

    pub const fn with_ink(self, ink: Color) -> Self {
        Self { ink, ..self }
    }

    /// How far everything around the fill can reach, with some room for sharp corners.
    fn reach(&self) -> f32 {
        let pen = self.pen.into_iter().fold(0.0, f32::max);
        1.5 * (pen + self.halo) + self.shadow + 2.0
    }
}

/// A second colour on the right-hand side when going from one point to the other.
#[derive(Clone, Copy, Debug)]
pub struct Split {
    pub from: Vec2,
    pub to: Vec2,
    pub color: Color,
}

/// Wedges around a point. A page has thin ones instead, that reach into its hole from the edge.
#[derive(Clone, Copy, Debug)]
pub struct Rays {
    pub centre: Vec2,
    /// Degrees from one ray to the next.
    pub every: f32,
    pub color: Color,
}

/// Halftone that grows from nothing at `top` to full size at `bottom`.
#[derive(Clone, Copy, Debug)]
pub struct Dots {
    pub top: f32,
    pub bottom: f32,
    pub color: Color,
}

/// Fills the panel up to `value`, from 0 to 1, with pencil hatching past the torn edge.
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub value: f32,
    pub dark: Color,
    pub light: Color,
}

impl Panel {
    pub fn new(shape: Shape, fill: Color, border: Border) -> Self {
        Self {
            shape,
            border,
            fill,
            split: None,
            rays: None,
            dots: None,
            bar: None,
            opacity: 1.0,
        }
    }

    pub fn quad(corners: [(f32, f32); 4], fill: Color, border: Border) -> Self {
        Self::new(Shape::Quad(corners.map(Vec2::from)), fill, border)
    }

    pub fn page(hole: [(f32, f32); 4], border: Border) -> Self {
        Self::new(Shape::Page(hole.map(Vec2::from)), PAPER, border)
    }

    /// A line, ruled from one point to another.
    pub fn rule(from: impl Into<Vec2>, to: impl Into<Vec2>, width: f32, color: Color) -> Self {
        let (from, to) = (from.into(), to.into());
        let side = (to - from).normalize_or_zero().perp() * width / 2.0;
        let corners = [from - side, to - side, to + side, from + side];
        Self::new(Shape::Quad(corners), color, Border::NONE.with_ink(color))
    }

    pub fn burst(centre: impl Into<Vec2>, radius: f32, spikes: u32, fill: Color) -> Self {
        let shape = Shape::Burst {
            centre: centre.into(),
            radius,
            spikes,
        };
        Self::new(shape, fill, Border::pen(2.0, 2.0, 2.0, 2.0))
    }

    pub fn foil(centre: impl Into<Vec2>, radius: f32) -> Self {
        let line = 0.085 * radius;
        let shape = Shape::Foil {
            centre: centre.into(),
            radius,
        };
        let middle = Color::srgb_u8(0xFF, 0xE3, 0xEC);
        Self::new(shape, middle, Border::pen(line, line, line, line))
    }

    pub fn split(mut self, from: impl Into<Vec2>, to: impl Into<Vec2>, color: Color) -> Self {
        let (from, to) = (from.into(), to.into());
        self.split = Some(Split { from, to, color });
        self
    }

    pub fn rays(mut self, centre: impl Into<Vec2>, every: f32, color: Color) -> Self {
        let centre = centre.into();
        self.rays = Some(Rays {
            centre,
            every,
            color,
        });
        self
    }

    pub fn dots(mut self, top: f32, bottom: f32, color: Color) -> Self {
        self.dots = Some(Dots { top, bottom, color });
        self
    }

    pub fn bar(mut self, value: f32, dark: Color, light: Color) -> Self {
        self.bar = Some(Bar { value, dark, light });
        self
    }

    /// Everything it can paint, in its parent's pixels.
    fn bounds(&self) -> Rect {
        let reach = self.border.reach();
        match self.shape {
            Shape::Quad(corners) => {
                let first = Rect::from_corners(corners[0], corners[1]);
                first
                    .union_point(corners[2])
                    .union_point(corners[3])
                    .inflate(reach)
            }
            // Far enough to cover the window next to a stage of a different shape.
            Shape::Page(corners) => Rect::from_center_size(corners[0], Vec2::splat(8000.0)),
            Shape::Burst { centre, radius, .. } | Shape::Foil { centre, radius } => {
                Rect::from_center_half_size(centre, Vec2::splat(1.1 * radius + reach))
            }
        }
    }

    fn material(&self) -> PanelMaterial {
        let bounds = self.bounds();
        let local = |point: Vec2| point - bounds.min;
        let pair = |a: Vec2, b: Vec2| Vec4::new(a.x, a.y, b.x, b.y);
        let quad = |[a, b, c, d]: [Vec2; 4]| {
            let ([a, b], [c, d]) = ([a, b].map(local), [c, d].map(local));
            [pair(a, b), pair(c, d)]
        };
        let round = |centre: Vec2, radius: f32, spikes: u32| {
            let centre = local(centre);
            [
                Vec4::new(centre.x, centre.y, radius, spikes as f32),
                Vec4::ZERO,
            ]
        };
        let (kind, points) = match self.shape {
            Shape::Quad(corners) => (0, quad(corners)),
            Shape::Page(corners) => (1, quad(corners)),
            Shape::Burst {
                centre,
                radius,
                spikes,
            } => (2, round(centre, radius, spikes)),
            Shape::Foil { centre, radius } => (3, round(centre, radius, 14)),
        };
        // What isn't there is painted in a transparent colour.
        let color = |color: Option<Color>| color.unwrap_or(Color::NONE).to_linear();
        let (split, rays, dots, bar) = (self.split, self.rays, self.dots, self.bar);
        PanelMaterial {
            look: Look {
                points,
                pen: self.border.pen.into(),
                size: bounds.size(),
                halo: self.border.halo,
                shadow: self.border.shadow,
                kind,
                opacity: self.opacity,
                // Below zero without a bar.
                value: bar.map_or(-1.0, |bar| bar.value.clamp(0.0, 1.0)),
                ray_step: rays.map_or(1.0, |rays| rays.every.to_radians()),
                split: split.map_or(Vec4::ZERO, |split| pair(local(split.from), local(split.to))),
                rays_and_dots: pair(
                    rays.map_or(Vec2::ZERO, |rays| local(rays.centre)),
                    dots.map_or(Vec2::ZERO, |dots| {
                        Vec2::new(dots.top, dots.bottom) - bounds.min.y
                    }),
                ),
                fill: self.fill.to_linear(),
                ink: self.border.ink.to_linear(),
                paper: PAPER.to_linear(),
                pencil: PENCIL.to_linear(),
                pencil_pale: PENCIL_PALE.to_linear(),
                split_color: color(split.map(|split| split.color)),
                rays_color: color(rays.map(|rays| rays.color)),
                dots_color: color(dots.map(|dots| dots.color)),
                dark: color(bar.map(|bar| bar.dark)),
                light: color(bar.map(|bar| bar.light)),
            },
        }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct PanelMaterial {
    #[uniform(0)]
    look: Look,
}

/// Matches the struct in `panel.wesl`. Points are in design pixels from the node's corner.
#[derive(ShaderType, Clone, Debug)]
struct Look {
    points: [Vec4; 2],
    pen: Vec4,
    size: Vec2,
    halo: f32,
    shadow: f32,
    kind: u32,
    opacity: f32,
    value: f32,
    ray_step: f32,
    split: Vec4,
    rays_and_dots: Vec4,
    fill: LinearRgba,
    ink: LinearRgba,
    paper: LinearRgba,
    pencil: LinearRgba,
    pencil_pale: LinearRgba,
    split_color: LinearRgba,
    rays_color: LinearRgba,
    dots_color: LinearRgba,
    dark: LinearRgba,
    light: LinearRgba,
}

impl UiMaterial for PanelMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://roguelike_3d/panel.wesl".into()
    }
}

/// Give changed panels their place and material.
fn draw(
    mut commands: Commands,
    mut materials: ResMut<Assets<PanelMaterial>>,
    mut panels: Query<
        (
            Entity,
            &Panel,
            &mut Node,
            Option<&MaterialNode<PanelMaterial>>,
        ),
        Changed<Panel>,
    >,
) {
    for (entity, panel, mut node, material) in &mut panels {
        let bounds = panel.bounds();
        let mut placed = node.clone();
        placed.position_type = PositionType::Absolute;
        placed.left = px(bounds.min.x);
        placed.top = px(bounds.min.y);
        placed.width = px(bounds.width());
        placed.height = px(bounds.height());
        // Only a panel that moved or grew needs a new layout.
        node.set_if_neq(placed);

        if let Some(material) = material {
            // A missing asset can't happen: the node holds the only handle.
            let _ = materials.insert(material, panel.material());
        } else {
            let material = materials.add(panel.material());
            commands.entity(entity).insert(MaterialNode(material));
        }
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "panel.wesl");
    app.add_plugins(UiMaterialPlugin::<PanelMaterial>::default())
        .add_systems(PostUpdate, draw.before(UiSystems::Prepare));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_keeps_its_shape_wherever_it_is() {
        let corners = [(10.0, 12.0), (110.0, 10.0), (100.0, 60.0), (12.0, 62.0)];
        let here = Panel::quad(corners, PAPER, Border::BUTTON);
        let moved = corners.map(|(x, y)| (x + 500.0, y + 300.0));
        let there = Panel::quad(moved, PAPER, Border::BUTTON);
        assert_eq!(here.material().look.points, there.material().look.points);
        assert_eq!(
            there.bounds().min - here.bounds().min,
            Vec2::new(500.0, 300.0)
        );
    }

    #[test]
    fn changing_a_bar_does_not_need_a_new_layout() {
        let mut app = App::new();
        app.init_resource::<Assets<PanelMaterial>>()
            .add_systems(Update, draw);
        let corners = [(0.0, 0.0), (180.0, 0.0), (175.0, 40.0), (0.0, 40.0)];
        let panel = Panel::quad(corners, PAPER, Border::HUD).bar(1.0, INK, PAPER);
        let entity = app.world_mut().spawn(panel).id();
        app.update();
        app.world_mut().clear_trackers();

        let mut panel = app.world_mut().get_mut::<Panel>(entity).unwrap();
        panel.bar.as_mut().unwrap().value = 0.4;
        app.update();
        let node = app.world().entity(entity).get_ref::<Node>().unwrap();
        assert!(!node.is_changed());
        let materials = app.world().resource::<Assets<PanelMaterial>>();
        assert_eq!(materials.len(), 1, "reuses its material");
        assert_eq!(materials.iter().next().unwrap().1.look.value, 0.4);
    }
}
