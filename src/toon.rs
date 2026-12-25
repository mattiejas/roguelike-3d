//! The cel-shaded look: a material extension whose shader lives in `toon.wesl`.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub type ToonMaterial = ExtendedMaterial<StandardMaterial, ToonExtension>;

/// Bindings 0-99 belong to `StandardMaterial`, so ours start at 100.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct ToonExtension {
    #[uniform(100)]
    pub ink: LinearRgba,
    /// x: outline width in pixels at 1080p, y: highlight strength, z: rim strength.
    #[uniform(100)]
    pub style: Vec4,
}

impl Default for ToonExtension {
    fn default() -> Self {
        Self {
            ink: Color::srgb(0.07, 0.05, 0.12).into(),
            style: Vec4::new(1.5, 0.35, 0.35, 0.0),
        }
    }
}

impl MaterialExtension for ToonExtension {
    fn fragment_shader() -> ShaderRef {
        "embedded://roguelike_3d/toon.wesl".into()
    }
}

/// A matte surface: no highlight or rim. Good for floors and walls.
pub fn matte(color: Color) -> ToonMaterial {
    let mut material = toon(color);
    material.extension.style.y = 0.0;
    material.extension.style.z = 0.0;
    material
}

pub fn toon(color: Color) -> ToonMaterial {
    ToonMaterial {
        base: StandardMaterial::from_color(color),
        extension: ToonExtension::default(),
    }
}

/// A surface that stays bright in shadow, for projectiles, pickups and flashes.
pub fn glowing(color: Color, glow: f32) -> ToonMaterial {
    let mut material = toon(color);
    material.base.emissive = color.to_linear() * glow;
    material
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "toon.wesl");
    app.add_plugins(MaterialPlugin::<ToonMaterial>::default());
}
