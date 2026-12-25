// Cel shading plus ink outlines, on top of Bevy's StandardMaterial inputs.
//
// Light comes from the directional light only and is snapped into three bands.
// Outlines are found by comparing each pixel with its neighbours in the depth and
// normal prepass, so no extra outline meshes are needed, however many enemies there are.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights},
    pbr_fragment::pbr_input_from_standard_material,
    shadows::fetch_directional_shadow,
    view_transformations::depth_ndc_to_view_z,
};
import bevy_pbr::prepass::utils::{prepass_depth, prepass_normal};

struct ToonParams {
    ink: vec4<f32>,
    // x: outline width in pixels at 1080p, y: highlight strength, z: rim strength
    style: vec4<f32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> toon: ToonParams;

const SHADE: vec3<f32> = vec3<f32>(0.26, 0.24, 0.42);
const MID: vec3<f32> = vec3<f32>(0.68, 0.64, 0.72);
const LIT: vec3<f32> = vec3<f32>(1.06, 1.0, 0.92);

fn at(position: vec4<f32>, offset: vec2<f32>) -> vec4<f32> {
    let limit = view.viewport.xy + view.viewport.zw - vec2(1.0);
    return vec4(clamp(position.xy + offset, view.viewport.xy, limit), position.zw);
}

// Returns 1 where this pixel should be ink.
fn outline(position: vec4<f32>, width: f32) -> f32 {
    let centre = position.z;
    let normal = prepass_normal(position, 0u);
    var axes = array<vec2<f32>, 2>(vec2(width, 0.0), vec2(0.0, width));

    var silhouette = 0.0;
    var crease = 0.0;
    for (var i = 0u; i < 2u; i++) {
        // Creases are inked on both faces but silhouettes only on the nearer surface, so
        // look twice as far for silhouettes to give both lines the same weight.
        let far_a = prepass_depth(at(position, axes[i] * 2.0), 0u);
        let far_b = prepass_depth(at(position, axes[i] * -2.0), 0u);
        let a = at(position, axes[i]);
        let b = at(position, -axes[i]);
        // Projected depth is linear across a flat surface, so this is zero on any plane,
        // even at grazing angles. It is positive when we sit in front of a neighbour.
        let step = (2.0 * centre - far_a - far_b) / centre;
        silhouette = max(silhouette, step);
        // Skip creases just behind a silhouette, or it would get a second line.
        let near = (2.0 * centre - prepass_depth(a, 0u) - prepass_depth(b, 0u)) / centre;
        if near > -0.06 {
            crease = max(crease, 1.0 - dot(normal, prepass_normal(a, 0u)));
            crease = max(crease, 1.0 - dot(normal, prepass_normal(b, 0u)));
        }
    }
    return max(smoothstep(0.03, 0.06, silhouette), smoothstep(0.45, 0.6, crease));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let pbr = pbr_input_from_standard_material(in, is_front);
    let base = pbr.material.base_color.rgb;
    let view_z = depth_ndc_to_view_z(in.position.z);

    var color = base * SHADE;
    if lights.n_directional_lights > 0u {
        let to_light = lights.directional_lights[0].direction_to_light;
        let shadow = fetch_directional_shadow(
            0u, in.world_position, pbr.world_normal, view_z, in.position.xy);
        let light = max(dot(pbr.N, to_light), 0.0) * smoothstep(0.4, 0.6, shadow);

        let mid_band = smoothstep(0.03, 0.06, light);
        let lit_band = smoothstep(0.50, 0.53, light);
        color = base * mix(SHADE, mix(MID, LIT, lit_band), mid_band);

        let half_way = normalize(to_light + pbr.V);
        let highlight = smoothstep(0.970, 0.975, dot(pbr.N, half_way)) * lit_band;
        let rim = smoothstep(0.68, 0.72, 1.0 - max(dot(pbr.N, pbr.V), 0.0)) * mid_band;
        color += vec3(highlight * toon.style.y) + base * rim * toon.style.z;
    }
    color += pbr.material.emissive.rgb;

    let distance = -view_z;
    let width = max(1.0, round(toon.style.x * view.viewport.w / 1080.0));
    // Fade ink in the distance so far-away enemies don't turn into black blobs.
    let ink = outline(in.position, width) * (1.0 - smoothstep(45.0, 110.0, distance));
    color = mix(color, toon.ink.rgb, ink * toon.ink.a);

    var out: FragmentOutput;
    out.color = vec4(color, 1.0);
    return out;
}
