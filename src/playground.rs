//! A handmade place to get skating right: ramps, quarter-pipes, and walls to ride.

use std::f32::consts::{FRAC_PI_2, PI};

use avian3d::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    light::CascadeShadowConfigBuilder,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::toon::matte;

pub const HALF_SIZE: f32 = 48.0;
pub const START: Vec3 = Vec3::new(0.0, 0.5, 34.0);

/// One solid part of the world.
struct Part {
    mesh: Mesh,
    collider: Collider,
    transform: Transform,
    color: Color,
}

const WALL: Color = Color::srgb(0.80, 0.62, 0.52);
const STONE: Color = Color::srgb(0.70, 0.66, 0.78);
const TRIM: Color = Color::srgb(0.93, 0.80, 0.52);
const PIPE: Color = Color::srgb(0.52, 0.74, 0.80);

fn block(centre: Vec3, size: Vec3, color: Color) -> Part {
    Part {
        mesh: Cuboid::from_size(size).into(),
        collider: Collider::cuboid(size.x, size.y, size.z),
        transform: Transform::from_translation(centre),
        color,
    }
}

/// A solid with the given side view (x and y), `width` deep along z. The profile must be
/// anticlockwise, and every point of it visible from the first one.
fn extrude(profile: &[Vec2], width: f32, transform: Transform, color: Color) -> Part {
    let count = profile.len();
    let edge_normal = |index: usize| {
        let along = profile[(index + 1) % count] - profile[index % count];
        Vec2::new(along.y, -along.x).normalize()
    };
    // Corners stay sharp, but the joints of a curve are smoothed so it shades as one surface.
    let soften = |own: Vec2, other: Vec2| match own.dot(other) > 0.9 {
        true => (own + other).normalize(),
        false => own,
    };

    let mut positions: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let half = width / 2.0;

    for index in 0..count {
        let (from, to) = (profile[index], profile[(index + 1) % count]);
        let own = edge_normal(index);
        let start = soften(own, edge_normal(index + count - 1));
        let end = soften(own, edge_normal(index + 1));
        let first = positions.len() as u32;
        positions.extend([
            from.extend(half),
            from.extend(-half),
            to.extend(-half),
            to.extend(half),
        ]);
        normals.extend([start, start, end, end].map(|normal| normal.extend(0.0)));
        triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    for side in [1.0, -1.0] {
        let first = positions.len() as u32;
        positions.extend(profile.iter().map(|point| point.extend(half * side)));
        normals.extend(profile.iter().map(|_| Vec3::Z * side));
        for index in 1..count as u32 - 1 {
            triangles.push(match side > 0.0 {
                true => [first, first + index, first + index + 1],
                false => [first, first + index + 1, first + index],
            });
        }
    }

    let collider = Collider::trimesh_with_config(
        positions.clone(),
        triangles.clone(),
        TrimeshFlags::FIX_INTERNAL_EDGES,
    );
    let uvs = vec![[0.0, 0.0]; positions.len()];
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(triangles.into_flattened()));
    Part {
        mesh,
        collider,
        transform,
        color,
    }
}

/// Rises towards +x, starting at the origin.
fn ramp(length: f32, height: f32, width: f32, transform: Transform) -> Part {
    let profile = [
        Vec2::ZERO,
        Vec2::new(length, 0.0),
        Vec2::new(length, height),
    ];
    extrude(&profile, width, transform, TRIM)
}

/// Curves up from flat to nearly vertical towards +x, starting at the origin.
fn quarter_pipe(radius: f32, width: f32, transform: Transform) -> Part {
    const STEPS: usize = 20;
    let back = radius + 1.0;
    // Stop just short of vertical, so you land back on the curve.
    let steepest = FRAC_PI_2 * 0.93;
    let mut profile = vec![Vec2::new(back, 0.0)];
    profile.extend((0..=STEPS).rev().map(|step| {
        let angle = steepest * step as f32 / STEPS as f32;
        Vec2::new(angle.sin(), 1.0 - angle.cos()) * radius
    }));
    profile.insert(1, Vec2::new(back, profile[1].y));
    extrude(&profile, width, transform, PIPE)
}

fn parts() -> Vec<Part> {
    let size = HALF_SIZE * 2.0;
    let mut parts = Vec::new();
    let at = |x: f32, z: f32, turn: f32| {
        Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_y(turn))
    };

    // Outer walls, tall enough to ride all the way round.
    let edge = HALF_SIZE + 0.5;
    for side in [-1.0, 1.0] {
        let along_z = Vec3::new(1.0, 10.0, size + 2.0);
        let along_x = Vec3::new(size + 2.0, 10.0, 1.0);
        parts.push(block(Vec3::new(side * edge, 5.0, 0.0), along_z, WALL));
        parts.push(block(Vec3::new(0.0, 5.0, side * edge), along_x, WALL));
    }

    // A halfpipe, open at both ends.
    parts.push(quarter_pipe(5.0, 26.0, at(-20.0, 20.0, 0.0)));
    parts.push(quarter_pipe(5.0, 26.0, at(-28.0, 20.0, PI)));
    // One long quarter-pipe against the east wall.
    parts.push(quarter_pipe(6.0, 50.0, at(41.0, 0.0, 0.0)));

    // A kicker, a gap to jump, a platform, and a ramp back down.
    parts.push(ramp(9.0, 2.8, 7.0, at(0.0, 18.0, FRAC_PI_2)));
    parts.push(block(
        Vec3::new(0.0, 1.2, -4.0),
        Vec3::new(9.0, 2.4, 12.0),
        STONE,
    ));
    parts.push(ramp(8.0, 2.4, 9.0, at(0.0, -18.0, -FRAC_PI_2)));

    // Staggered walls to leap between.
    for (x, z) in [(17.0, 12.0), (24.0, 0.0), (17.0, -12.0), (24.0, -24.0)] {
        parts.push(block(
            Vec3::new(x, 4.0, z),
            Vec3::new(1.0, 8.0, 14.0),
            STONE,
        ));
    }

    // A tower to circle.
    parts.push(Part {
        mesh: Cylinder::new(5.0, 10.0).mesh().resolution(48).into(),
        collider: Collider::cylinder(5.0, 10.0),
        transform: Transform::from_xyz(-28.0, 5.0, -22.0),
        color: TRIM,
    });

    // The inside of a long bend.
    let (radius, segments) = (15.0, 20);
    for segment in 0..segments {
        let angle = PI * (segment as f32 + 0.5) / segments as f32;
        let out = Vec3::new(angle.cos(), 0.0, -angle.sin());
        let length = 2.0 * (radius + 1.0) * (PI / segments as f32 / 2.0).tan();
        let mut part = block(
            Vec3::new(0.0, 3.5, -28.0) + out * (radius + 0.5),
            Vec3::new(1.0, 7.0, length),
            WALL,
        );
        part.transform.rotation = Quat::from_rotation_y(angle);
        parts.push(part);
    }
    parts
}

fn floor() -> (Collider, Transform) {
    let size = HALF_SIZE * 2.0 + 2.0;
    (
        Collider::cuboid(size, 2.0, size),
        Transform::from_xyz(0.0, -1.0, 0.0),
    )
}

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<crate::toon::ToonMaterial>>,
) {
    // Checkered, so that speed is easy to read.
    let light = materials.add(matte(Color::srgb(0.55, 0.72, 0.60)));
    let dark = materials.add(matte(Color::srgb(0.48, 0.65, 0.55)));
    let tiles = 16;
    let tile = HALF_SIZE * 2.0 / tiles as f32;
    let tile_mesh = meshes.add(Plane3d::default().mesh().size(tile, tile));
    for x in 0..tiles {
        for z in 0..tiles {
            let material = if (x + z) % 2 == 0 { &light } else { &dark };
            let centre = |index: i32| (index as f32 + 0.5) * tile - HALF_SIZE;
            commands.spawn((
                Mesh3d(tile_mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(centre(x), 0.0, centre(z)),
            ));
        }
    }
    let (collider, transform) = floor();
    commands.spawn((RigidBody::Static, collider, transform));

    for part in parts() {
        commands.spawn((
            Mesh3d(meshes.add(part.mesh)),
            MeshMaterial3d(materials.add(matte(part.color))),
            RigidBody::Static,
            part.collider,
            part.transform,
        ));
    }

    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            maximum_distance: 110.0,
            first_cascade_far_bound: 16.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(9.0, 16.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(0.98, 0.84, 0.70)))
        .add_systems(Startup, build);
}

#[cfg(test)]
pub fn colliders() -> Vec<(Collider, Transform)> {
    let parts = parts()
        .into_iter()
        .map(|part| (part.collider, part.transform));
    parts.chain([floor()]).collect()
}
