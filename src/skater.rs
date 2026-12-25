//! What the Skater looks like: the one from the title page, built from simple shapes.
//!
//! You nearly always see them from behind, so the helmet, the shirt and the big skates do most
//! of the work. Feet are at the origin, and ahead is -z.

use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    ops::Range,
};

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

use crate::theme::{BLUE, BLUE_DARK, INK, ORANGE, PAPER, PINK, RED, YELLOW};

/// Shorts, and the plates under the skates.
const CLOTH: Color = Color::srgb_u8(0x4A, 0x45, 0x70);

/// One shape in one colour.
pub struct Part {
    pub mesh: Mesh,
    pub color: Color,
    pub transform: Transform,
}

fn part(mesh: impl Into<Mesh>, color: Color, transform: Transform) -> Part {
    Part {
        mesh: mesh.into(),
        color,
        transform,
    }
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

/// A stretched ball, given how far it reaches in each direction.
fn blob(middle: Vec3, reach: Vec3, color: Color) -> Part {
    let place = Transform::from_translation(middle).with_scale(reach);
    part(Sphere::new(1.0), color, place)
}

/// A rounded stick from one point to another.
fn limb(from: Vec3, to: Vec3, radius: f32, color: Color) -> Part {
    let along = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize());
    let place = Transform::from_translation((from + to) / 2.0).with_rotation(turn);
    part(Capsule3d::new(radius, along.length()), color, place)
}

/// Something round, lying on its side.
fn wheel(middle: Vec3, radius: f32, width: f32, color: Color) -> Part {
    let place = Transform::from_translation(middle).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
    part(Cylinder::new(radius, width), color, place)
}

/// The upper half of a ball, closed at the bottom.
fn dome(radius: f32) -> Mesh {
    let mut mesh = Mesh::from(Sphere::new(radius));
    if let Some(VertexAttributeValues::Float32x3(points)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for point in points {
            point[1] = point[1].max(0.0);
        }
    }
    mesh
}

/// A strip of a ball's surface: the part within `across` on the x axis, going around that axis
/// from +z. It hugs what is under it, because the steps of anything thicker get ragged ink.
fn strap(radius: f32, across: Range<f32>, around: f32) -> Mesh {
    const LONG: u32 = 48;
    const WIDE: u32 = 6;
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut corners = Vec::new();
    for i in 0..=LONG {
        let (sin, cos) = (around * i as f32 / LONG as f32).sin_cos();
        for j in 0..=WIDE {
            let x = across.start.lerp(across.end, j as f32 / WIDE as f32);
            let out = (radius * radius - x * x).sqrt();
            let point = Vec3::new(x, out * sin, out * cos);
            points.push(point);
            normals.push(point / radius);
            if i < LONG && j < WIDE {
                let here = i * (WIDE + 1) + j;
                let next = here + WIDE + 1;
                corners.extend([here, here + 1, next + 1, here, next + 1, next]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(corners))
}

/// Everything above the legs, which faces where you aim.
pub fn body() -> Vec<Part> {
    let v = Vec3::new;
    let mut parts = vec![
        // The jersey, with its yellow band.
        blob(v(0.0, 1.05, 0.0), v(0.27, 0.32, 0.21), BLUE),
        part(
            strap(1.02, -0.36..-0.08, TAU),
            YELLOW,
            at(0.0, 1.05, 0.0)
                .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                .with_scale(v(0.32, 0.27, 0.21)),
        ),
        // The arm with the blaster, and the one that keeps the balance.
        limb(v(0.2, 1.2, 0.0), v(0.38, 1.11, 0.03), 0.105, BLUE),
        limb(v(0.38, 1.11, 0.03), v(0.53, 0.99, -0.22), 0.065, ORANGE),
        blob(v(0.54, 0.98, -0.28), Vec3::splat(0.105), YELLOW),
        limb(v(-0.2, 1.2, 0.0), v(-0.38, 1.12, 0.05), 0.105, BLUE),
        limb(v(-0.38, 1.12, 0.05), v(-0.54, 1.2, -0.12), 0.065, ORANGE),
        blob(v(-0.56, 1.22, -0.16), Vec3::splat(0.105), YELLOW),
        part(
            Cuboid::new(0.15, 0.17, 0.42),
            BLUE_DARK,
            at(0.55, 1.05, -0.45),
        ),
        part(
            Cylinder::new(0.1, 0.12),
            YELLOW,
            at(0.55, 1.05, -0.7).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
        ),
    ];

    // The head, in its own place: a face with a lopsided grin, ears, and hair that sticks out.
    let mut head = vec![
        blob(Vec3::ZERO, v(0.29, 0.28, 0.28), ORANGE),
        blob(v(-0.3, -0.04, 0.02), v(0.05, 0.075, 0.06), ORANGE),
        blob(v(0.3, -0.04, 0.02), v(0.05, 0.075, 0.06), ORANGE),
        blob(v(0.0, -0.07, -0.29), v(0.055, 0.05, 0.06), ORANGE),
        limb(v(-0.08, -0.17, -0.215), v(0.12, -0.14, -0.215), 0.042, INK),
        limb(v(-0.05, -0.155, -0.24), v(0.1, -0.13, -0.24), 0.022, PAPER),
    ];
    for side in [-1.0, 1.0] {
        let eye = v(0.1 * side, -0.005, -0.235);
        head.push(blob(eye, v(0.085, 0.1, 0.05), PAPER));
        let pupil = eye + v(-0.01, -0.015, -0.04);
        head.push(blob(pupil, v(0.035, 0.045, 0.02), INK));
    }
    for (degrees, length) in [
        (-75.0, 0.27),
        (-38.0, 0.24),
        (0.0, 0.28),
        (38.0, 0.24),
        (75.0, 0.3),
    ] {
        let (x, z) = f32::to_radians(degrees).sin_cos();
        let out = v(x, 0.05, z).normalize();
        let place = Transform::from_translation(out * (0.2 + length / 2.0) - Vec3::Y * 0.1)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, out));
        head.push(part(Cone::new(0.085, length), PINK, place));
    }

    // The helmet sits a little back on it.
    let tilted = Transform::from_xyz(0.0, 0.02, 0.01).with_rotation(Quat::from_rotation_x(0.2));
    head.extend([
        part(dome(0.33), YELLOW, tilted),
        part(strap(0.334, -0.1..0.1, PI), PAPER, tilted),
        part(strap(0.338, -0.06..0.06, PI), PINK, tilted),
        part(Torus::new(0.295, 0.365), RED, tilted),
    ]);
    let neck = Transform::from_xyz(0.0, 1.46, -0.01);
    parts.extend(head.into_iter().map(|part| Part {
        transform: neck * part.transform,
        ..part
    }));
    parts
}

/// The shorts and everything below, which face where you're going.
pub fn legs() -> Vec<Part> {
    let v = Vec3::new;
    let mut parts = vec![blob(v(0.0, 0.8, 0.0), v(0.25, 0.14, 0.2), CLOTH)];
    // One foot a little ahead, as if mid-stride.
    for (x, z) in [(-0.2, -0.14), (0.2, 0.14)] {
        let knee = v(0.95 * x, 0.62, 0.6 * z - 0.05);
        let ankle = v(x, 0.42, z + 0.08);
        parts.extend([
            limb(v(0.6 * x, 0.78, 0.0), knee, 0.125, CLOTH),
            blob(knee + v(0.0, -0.02, -0.08), v(0.095, 0.1, 0.07), RED),
            limb(knee, ankle, 0.085, PAPER),
        ]);
        // The skate: a high boot with a yellow toe, on a plate with four wheels.
        parts.extend([
            part(Cylinder::new(0.135, 0.24), PAPER, at(x, 0.41, z + 0.09)),
            part(Cylinder::new(0.148, 0.05), PINK, at(x, 0.52, z + 0.09)),
            blob(v(x, 0.28, z), v(0.14, 0.12, 0.27), PAPER),
            blob(v(x, 0.27, z - 0.15), v(0.146, 0.115, 0.16), YELLOW),
            part(Cuboid::new(0.2, 0.05, 0.56), CLOTH, at(x, 0.18, z)),
            blob(v(x, 0.16, z - 0.31), v(0.05, 0.06, 0.05), RED),
        ]);
        for axle in [-0.18, 0.18] {
            for side in [-0.1, 0.1] {
                let middle = v(x + side, 0.105, z + axle);
                parts.push(wheel(middle, 0.105, 0.1, PINK));
                parts.push(wheel(middle, 0.045, 0.115, PAPER));
            }
        }
    }
    parts
}
