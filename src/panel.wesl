// A comic panel, painted from back to front: halftone shadow, paper halo, ink, fill.
//
// Shapes are signed distances in design pixels, below zero inside. That gives each edge of a
// panel its own pen width, and keeps every line sharp at any size.

import bevy_render::globals::Globals;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Look {
    // Quad and page: the four corners. Burst and foil: centre, radius and number of spikes.
    points: array<vec4<f32>, 2>,
    // Top, right, bottom, left.
    pen: vec4<f32>,
    size: vec2<f32>,
    halo: f32,
    shadow: f32,
    kind: u32,
    opacity: f32,
    value: f32,
    ray_step: f32,
    split: vec4<f32>,
    // The centre of the rays, and the top and bottom of the dots.
    rays_and_dots: vec4<f32>,
    fill: vec4<f32>,
    ink: vec4<f32>,
    paper: vec4<f32>,
    pencil: vec4<f32>,
    pencil_pale: vec4<f32>,
    split_color: vec4<f32>,
    rays_color: vec4<f32>,
    dots_color: vec4<f32>,
    dark: vec4<f32>,
    light: vec4<f32>,
};

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> look: Look;

const PAGE: u32 = 1u;
const BURST: u32 = 2u;
const FOIL: u32 = 3u;

const PI: f32 = 3.14159265;
const FAR: f32 = 1e9;

// Halftone: the shadow's dots, and the ones that grow downwards. Both on a 45 degree grid.
const SHADOW_GRID: f32 = 5.6;
const SHADOW_DOT: f32 = 1.75;
const DOTS_GRID: f32 = 11.0;
const DOTS_LARGEST: f32 = 4.7;

// Design pixels per physical pixel, to soften edges over exactly one.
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

fn corner(index: u32) -> vec2<f32> {
    let pair = look.points[(index / 2u) % 2u];
    return select(pair.xy, pair.zw, index % 2u == 1u);
}

// Each edge pushed outwards by its own amount.
fn quad(p: vec2<f32>, grow: vec4<f32>) -> f32 {
    var distance = -FAR;
    for (var i = 0u; i < 4u; i++) {
        let start = corner(i);
        let along = normalize(corner(i + 1u) - start);
        distance = max(distance, dot(p - start, vec2(along.y, -along.x)) - grow[i]);
    }
    return distance;
}

fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return distance(p, mix(a, b, along));
}

// Tips and dents take turns, and no two tips are quite the same length.
fn burst_corner(index: f32) -> vec2<f32> {
    let count = 2.0 * look.points[0].w;
    let i = index - count * floor(index / count);
    let tip = 1.0 + 0.05 * sin(i * 2.7 + 0.5 * count) + select(0.0, 0.05, i % 4.0 < 0.5);
    let angle = 0.1 + 2.0 * PI * i / count;
    let radius = look.points[0].z * select(tip, 0.8, i % 2.0 > 0.5);
    return radius * vec2(cos(angle), sin(angle));
}

fn burst(q: vec2<f32>) -> f32 {
    let first = floor((atan2(q.y, q.x) - 0.1) * look.points[0].w / PI);
    var nearest = FAR;
    for (var i = -1.0; i < 1.5; i += 1.0) {
        nearest = min(nearest, segment(q, burst_corner(first + i), burst_corner(first + i + 1.0)));
    }
    let a = burst_corner(first);
    let b = burst_corner(first + 1.0);
    let outside = (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x) < 0.0;
    return select(-nearest, nearest, outside);
}

fn foil(q: vec2<f32>) -> f32 {
    let radius = look.points[0].z;
    let step = 2.0 * PI / look.points[0].w;
    let angle = atan2(q.y, q.x);
    let turn = (floor(angle / step) + 0.5) * step - angle;
    let folded = length(q) * vec2(cos(turn), sin(turn));
    return min(distance(folded, vec2(0.832 * radius, 0.0)) - 0.22 * radius, length(q) - 0.9 * radius);
}

fn shape(p: vec2<f32>, grow: vec4<f32>) -> f32 {
    let q = p - look.points[0].xy;
    if look.kind == BURST {
        return burst(q) - grow.x;
    } else if look.kind == FOIL {
        return foil(q) - grow.x;
    }
    return quad(p, grow);
}

// The nearest dot centre on one of the two square grids that make up a halftone.
fn dot_centre(p: vec2<f32>, grid: f32, shift: f32) -> vec2<f32> {
    return (round(p / grid - shift) + shift) * grid;
}

fn shadow_dots(p: vec2<f32>) -> f32 {
    let a = distance(p, dot_centre(p, SHADOW_GRID, 0.0));
    let b = distance(p, dot_centre(p, SHADOW_GRID, 0.5));
    return min(a, b) - SHADOW_DOT;
}

fn growing_dots(p: vec2<f32>) -> f32 {
    let top = look.rays_and_dots.z;
    let height = look.rays_and_dots.w - top;
    var nearest = FAR;
    for (var shift = 0.0; shift < 0.75; shift += 0.5) {
        let centre = dot_centre(p, DOTS_GRID, shift);
        let radius = clamp((centre.y - top) / height, 0.0, 1.0) * DOTS_LARGEST;
        if radius > 0.25 {
            nearest = min(nearest, distance(p, centre) - radius);
        }
    }
    return nearest;
}

// The filled part ends in a tear, and pencil hatching shows what is missing.
fn bar(p: vec2<f32>, fill: vec4<f32>) -> vec4<f32> {
    let top = min(corner(0u).y, corner(1u).y);
    let bottom = max(corner(2u).y, corner(3u).y);
    let start = corner(0u).x;
    let width = corner(1u).x - start;
    let end = start + width * look.value;
    let height = bottom - top + 12.0;
    let down = (p.y - top + 6.0) / height;

    let lean = (p.x - start + 0.36 * p.y) / 9.0;
    let line = abs(lean - round(lean)) * 9.0 * 0.94 - 0.9;
    var empty = over(look.pencil_pale, look.pencil, cover(line));

    var tear = array<vec2<f32>, 5>(
        vec2(7.0, 0.0), vec2(-3.0, 0.3), vec2(7.0, 0.48), vec2(-5.0, 0.68), vec2(3.0, 1.0));
    var edge = FAR;
    var past = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let a = tear[i];
        let b = tear[i + 1u];
        let upper = vec2(end + a.x, a.y * height);
        let lower = vec2(end + b.x, b.y * height);
        edge = min(edge, segment(vec2(p.x, down * height), upper, lower));
        if down >= a.y && down < b.y {
            past = p.x - end - mix(a.x, b.x, (down - a.y) / (b.y - a.y));
        }
    }
    var inside = -edge;
    if past > 0.0 {
        inside = edge;
    }
    if look.value >= 1.0 {
        inside = -FAR;
        edge = FAR;
    } else if look.value <= 0.0 {
        return empty;
    }

    let slope = (p.x - start) / width;
    var full = over(fill, look.dark, cover((0.62 - 0.04 * slope - down) * height));
    let streak = max(abs(p.y - top - 6.0 + 1.5 * slope) - 2.0, max(start + 5.0 - p.x, p.x - end + 14.0));
    full = over(full, look.light, cover(streak));
    return over(over(empty, full, cover(inside)), look.ink, cover(edge - 2.0));
}

fn band_color(band: f32) -> vec3<f32> {
    var colors = array<vec3<f32>, 6>(
        vec3(1.0, 0.333, 0.597), vec3(1.0, 0.761, 0.195), vec3(0.271, 0.871, 0.578),
        vec3(1.0, 1.0, 1.0), vec3(0.275, 0.631, 1.0), vec3(0.584, 0.361, 1.0));
    return colors[u32(band - 6.0 * floor(band / 6.0)) % 6u];
}

fn foil_fill(p: vec2<f32>) -> vec4<f32> {
    let q = p - look.points[0].xy;
    let radius = look.points[0].z;
    let along = (q.x + q.y / 3.0) / (0.26 * radius) + globals.time;
    let band = floor(along);
    let soft = clamp((along - band) * 0.26 * radius / pixel, 0.0, 1.0);
    let foil = vec4(mix(band_color(band - 1.0), band_color(band), soft), 1.0);
    let ring = over(foil, look.ink, cover(length(q) - 0.828 * radius));
    return over(ring, look.fill, cover(length(q) - 0.752 * radius));
}

fn fill(p: vec2<f32>) -> vec4<f32> {
    if look.kind == FOIL {
        return foil_fill(p);
    }
    var color = look.fill;

    let ray = p - look.rays_and_dots.xy;
    let turn = atan2(ray.y, ray.x) / look.ray_step;
    let off_ray = (abs(turn - round(turn)) - 0.25) * look.ray_step * length(ray);
    color = over(color, look.rays_color, cover(off_ray));

    if look.split_color.a > 0.0 {
        let along = normalize(look.split.zw - look.split.xy);
        let away = dot(p - look.split.xy, vec2(along.y, -along.x));
        color = over(color, look.split_color, cover(away));
    }
    if look.dots_color.a > 0.0 {
        color = over(color, look.dots_color, cover(growing_dots(p)));
    }
    if look.value >= 0.0 {
        color = bar(p, color);
    }
    return color;
}

// Speed lines around the hole of a page. They start at different distances from the point they
// all aim for, so mostly the far corners get some.
fn page_lines(p: vec2<f32>) -> vec4<f32> {
    let q = p - look.rays_and_dots.xy;
    let index = round(atan2(q.y, q.x) / look.ray_step);
    let angle = index * look.ray_step + 0.035 * sin(index * 9.0);
    let start = 330.0 + 110.0 * abs(sin(index * 27.0));
    let along = dot(q, vec2(cos(angle), sin(angle))) - start;
    let across = abs(dot(q, vec2(-sin(angle), cos(angle))));
    let width = (9.0 + 16.0 * abs(sin(index * 63.0))) * along / (1000.0 - start);
    let color = select(look.rays_color, look.paper, abs(index) % 4.0 == 1.0);
    return vec4(color.rgb, color.a * cover(max(across - 0.5 * width, -along)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * look.size;
    pixel = max(length(vec2(dpdx(p.x), dpdy(p.x))), 1e-4);

    var color = vec4(0.0);
    let inked = cover(shape(p, look.pen));
    let inside = cover(shape(p, vec4(0.0)));
    if look.kind == PAGE {
        color = over(look.paper, look.ink, inked);
        color.a *= 1.0 - inside;
        if look.rays_color.a > 0.0 {
            color = over(page_lines(p), color, 1.0);
        }
    } else {
        if look.shadow > 0.0 {
            let behind = p - look.shadow;
            let edge = max(shape(behind, look.pen), shadow_dots(p));
            color = over(color, look.ink, cover(edge));
        }
        if look.halo > 0.0 {
            color = over(color, look.paper, cover(shape(p, look.pen + look.halo)));
        }
        color = over(color, look.ink, inked);
        color = over(color, fill(p), inside);
    }
    return vec4(color.rgb, color.a * look.opacity);
}
