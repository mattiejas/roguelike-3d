//! One fixed room, and the simple collision everything uses. Rooms are made only of
//! axis-aligned boxes, which is enough until real level geometry arrives.

use bevy::{light::CascadeShadowConfigBuilder, prelude::*};

use crate::toon::{ToonMaterial, matte};

pub const HALF_SIZE: f32 = 26.0;
/// Ledges up to this high are stepped onto instead of blocking.
const STEP_HEIGHT: f32 = 0.35;

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub centre: Vec3,
    pub half: Vec3,
}

#[derive(Resource, Default)]
pub struct Blocks(pub Vec<Block>);

impl Blocks {
    /// Height of the floor below `position`, for something with this radius.
    pub fn floor_below(&self, position: Vec3, radius: f32) -> f32 {
        self.0
            .iter()
            .filter(|block| {
                let offset = (position - block.centre).abs();
                let top = block.centre.y + block.half.y;
                offset.x < block.half.x + radius * 0.5
                    && offset.z < block.half.z + radius * 0.5
                    && top <= position.y + STEP_HEIGHT
            })
            .map(|block| block.centre.y + block.half.y)
            .fold(0.0, f32::max)
    }

    /// Slide an upright cylinder standing at `position` out of any walls.
    pub fn push_out(&self, mut position: Vec3, radius: f32, height: f32) -> Vec3 {
        for block in &self.0 {
            let bottom = block.centre.y - block.half.y;
            let top = block.centre.y + block.half.y;
            if position.y + STEP_HEIGHT >= top || position.y + height <= bottom {
                continue;
            }
            let offset = (position - block.centre).xz();
            let half = block.half.xz();
            let nearest = offset.clamp(-half, half);
            let away = offset - nearest;
            let distance = away.length();
            if distance >= radius {
                continue;
            }
            let fixed = if distance > 1e-4 {
                nearest + away / distance * radius
            } else {
                // The centre is inside the box: leave through the closest side.
                let depth = half - offset.abs();
                if depth.x < depth.y {
                    Vec2::new((half.x + radius).copysign(offset.x), offset.y)
                } else {
                    Vec2::new(offset.x, (half.y + radius).copysign(offset.y))
                }
            };
            position.x = block.centre.x + fixed.x;
            position.z = block.centre.z + fixed.y;
        }
        position
    }

    /// Distance along a ray to the first block or the floor, up to `limit`.
    pub fn ray(&self, origin: Vec3, direction: Vec3, limit: f32) -> f32 {
        let mut nearest = limit;
        if direction.y < 0.0 {
            nearest = nearest.min((-origin.y / direction.y).max(0.0));
        }
        let inverse = direction.recip();
        for block in &self.0 {
            let a = (block.centre - block.half - origin) * inverse;
            let b = (block.centre + block.half - origin) * inverse;
            let enter = a.min(b).max_element();
            let exit = a.max(b).min_element();
            if enter <= exit && enter >= 0.0 {
                nearest = nearest.min(enter);
            }
        }
        nearest
    }
}

fn build(
    mut commands: Commands,
    mut blocks: ResMut<Blocks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToonMaterial>>,
) {
    let floor_light = materials.add(matte(Color::srgb(0.55, 0.72, 0.60)));
    let floor_dark = materials.add(matte(Color::srgb(0.48, 0.65, 0.55)));
    let wall = materials.add(matte(Color::srgb(0.80, 0.62, 0.52)));
    let stone = materials.add(matte(Color::srgb(0.70, 0.66, 0.78)));
    let trim = materials.add(matte(Color::srgb(0.93, 0.80, 0.52)));

    // Checkered floor, so that movement is easy to read.
    let tiles = 8;
    let tile = HALF_SIZE * 2.0 / tiles as f32;
    let tile_mesh = meshes.add(Plane3d::default().mesh().size(tile, tile));
    for x in 0..tiles {
        for z in 0..tiles {
            let material = if (x + z) % 2 == 0 {
                &floor_light
            } else {
                &floor_dark
            };
            commands.spawn((
                Mesh3d(tile_mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(
                    (x as f32 + 0.5) * tile - HALF_SIZE,
                    0.0,
                    (z as f32 + 0.5) * tile - HALF_SIZE,
                ),
            ));
        }
    }

    let mut block = |centre: Vec3, size: Vec3, material: &Handle<ToonMaterial>| {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(centre),
        ));
        blocks.0.push(Block {
            centre,
            half: size / 2.0,
        });
    };

    let length = HALF_SIZE * 2.0 + 2.0;
    let edge = HALF_SIZE + 0.5;
    for side in [-1.0, 1.0] {
        block(
            Vec3::new(side * edge, 2.5, 0.0),
            Vec3::new(1.0, 5.0, length),
            &wall,
        );
        block(
            Vec3::new(0.0, 2.5, side * edge),
            Vec3::new(length, 5.0, 1.0),
            &wall,
        );
    }
    for x in [-13.0, 13.0] {
        for z in [-13.0, 13.0] {
            block(Vec3::new(x, 3.0, z), Vec3::new(2.4, 6.0, 2.4), &stone);
            block(Vec3::new(x, 0.3, z), Vec3::new(3.6, 0.6, 3.6), &trim);
        }
    }
    // Low platforms to jump on.
    block(Vec3::new(0.0, 0.6, -15.0), Vec3::new(7.0, 1.2, 4.0), &stone);
    block(Vec3::new(-17.0, 0.6, 0.0), Vec3::new(4.0, 1.2, 6.0), &stone);
    block(Vec3::new(17.0, 0.6, 0.0), Vec3::new(4.0, 1.2, 6.0), &stone);

    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 80.0,
            first_cascade_far_bound: 14.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(9.0, 16.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Blocks>()
        .insert_resource(ClearColor(Color::srgb(0.98, 0.84, 0.70)))
        .add_systems(Startup, build);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_block() -> Blocks {
        Blocks(vec![Block {
            centre: Vec3::new(0.0, 1.0, 0.0),
            half: Vec3::ONE,
        }])
    }

    #[test]
    fn walls_push_things_out_to_their_radius() {
        let position = one_block().push_out(Vec3::new(1.2, 0.0, 0.0), 0.5, 1.8);
        assert!((position.x - 1.5).abs() < 1e-4);
        let from_inside = one_block().push_out(Vec3::new(0.9, 0.0, 0.1), 0.5, 1.8);
        assert!((from_inside.x - 1.5).abs() < 1e-4);
    }

    #[test]
    fn standing_on_top_is_floor_not_wall() {
        let on_top = Vec3::new(0.0, 2.0, 0.0);
        assert_eq!(one_block().floor_below(on_top, 0.5), 2.0);
        assert_eq!(one_block().push_out(on_top, 0.5, 1.8), on_top);
        assert_eq!(one_block().floor_below(Vec3::new(5.0, 2.0, 0.0), 0.5), 0.0);
    }

    #[test]
    fn rays_stop_at_blocks_and_the_floor() {
        let blocks = one_block();
        assert!((blocks.ray(Vec3::new(5.0, 1.0, 0.0), Vec3::NEG_X, 60.0) - 4.0).abs() < 1e-4);
        assert!((blocks.ray(Vec3::new(9.0, 3.0, 0.0), Vec3::NEG_Y, 60.0) - 3.0).abs() < 1e-4);
        assert_eq!(blocks.ray(Vec3::new(5.0, 1.0, 0.0), Vec3::X, 60.0), 60.0);
    }
}
