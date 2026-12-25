// The paper frame around the picture, and the speed lines that point at the crosshair.
//
// Everything is in design pixels: the largest 16:9 picture in the window is 1280x720.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Look {
    ink: vec4<f32>,
    paper: vec4<f32>,
    frame: f32,
    lines: f32,
    drawing: f32,
};

@group(1) @binding(0) var<uniform> look: Look;

// How far the frame has to move to be out of the window.
const HIDDEN: f32 = 22.0;

// Lines on the sides start between these heights, seen from the crosshair. That leaves room
// for the corners of the HUD, and the bottom of the picture belongs to the hero.
const SIDE_TOP: f32 = -136.0;
const SIDE_BOTTOM: f32 = 170.0;
const TOP_WIDTH: f32 = 110.0;

var<private> pixel: f32;

fn cover(distance: f32) -> f32 {
    return clamp(0.5 - distance / pixel, 0.0, 1.0);
}

fn over(below: vec4<f32>, color: vec4<f32>, coverage: f32) -> vec4<f32> {
    let top = color.a * coverage;
    let alpha = top + below.a * (1.0 - top);
    let mixed = color.rgb * top + below.rgb * below.a * (1.0 - top);
    return vec4(mixed / max(alpha, 1e-5), alpha);
}

fn random(a: f32, b: f32) -> f32 {
    return fract(sin(a * 127.1 + b * 311.7) * 43758.547);
}

// Thin triangles from one side of the window. `along` is where a ray from the crosshair
// through this pixel meets that side, and `depth` how far the pixel is from it.
fn lines(along: f32, depth: f32, side: f32, spacing: f32, first: f32, last: f32, reach: f32) -> vec4<f32> {
    let index = floor(along / spacing);
    let seed = index + 100.0 * side;
    let middle = (index + 0.5 + 0.5 * (random(seed, 1.0) - 0.5)) * spacing;
    if middle < first || middle > last {
        return vec4(0.0);
    }
    // They slide in with the frame, and grow with speed.
    let growth = look.lines * mix(0.35, 1.0, random(seed, look.drawing + 2.0));
    let length = reach * (0.27 * look.frame + 0.73 * growth);
    let width = mix(0.14, 0.34, random(seed, 3.0)) * spacing;
    let edge = abs(along - middle) - 0.5 * width * (1.0 - depth / length);
    let color = select(look.ink, look.paper, abs(index + side) % 3.0 < 0.5);
    return vec4(color.rgb, cover(edge) * step(depth, length));
}

// How far outside the frame's hole, whose edges are pushed outwards by `grow`: top, right,
// bottom, left. None of them is quite straight, as if ruled by hand.
fn frame(p: vec2<f32>, half: vec2<f32>, grow: vec4<f32>) -> f32 {
    let along = p / half * 0.5 + 0.5;
    let top = mix(12.0, 10.0, along.x) - (p.y + half.y);
    let right = mix(12.0, 14.0, along.y) - (half.x - p.x);
    let bottom = mix(13.0, 11.0, along.x) - (half.y - p.y);
    let left = mix(13.0, 11.0, along.y) - (p.x + half.x);
    let distances = vec4(top, right, bottom, left) - grow;
    return max(max(distances.x, distances.y), max(distances.z, distances.w));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    pixel = max(1280.0 / in.size.x, 720.0 / in.size.y);
    let half = 0.5 * in.size * pixel;
    // From the crosshair.
    let p = (2.0 * in.uv - 1.0) * half;

    var color = vec4(0.0);
    if look.frame > 0.0 {
        let side = select(1.0, 2.0, p.x > 0.0);
        let sideways = p.y * half.x / max(abs(p.x), 1.0);
        color = lines(sideways, half.x - abs(p.x), side, 28.0, SIDE_TOP, SIDE_BOTTOM, 150.0);
        if p.y < 0.0 {
            let upwards = p.x * half.y / max(-p.y, 1.0);
            let above = lines(upwards, half.y + p.y, 3.0, 24.0, -TOP_WIDTH, TOP_WIDTH, 60.0);
            color = over(color, vec4(above.rgb, 1.0), above.a);
        }
    }
    let away = HIDDEN * (1.0 - look.frame);
    color = over(color, look.ink, cover(-frame(p, half, vec4(away))));
    let pen = vec4(3.5, 3.0, 5.0, 3.0);
    return over(color, look.paper, cover(-frame(p, half, pen + away)));
}
