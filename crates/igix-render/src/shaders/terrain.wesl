import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
};
import bevy_pbr::render::mesh_view_bindings as view_bindings;

struct TerrainUniform {
    fog_colour: vec4<f32>,
    params: vec4<f32>,
    morph: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: TerrainUniform;

struct TerrainVertexInput {
    @builtin(instance_index) instance_index: u32,
    @location(0) detail_position: vec3<f32>,
    @location(1) coarse_position: vec3<f32>,
    @location(2) detail_uv: vec2<f32>,
    @location(3) uv_params: vec2<f32>,
    @location(4) weight_origin: vec4<f32>,
    @location(5) morph: vec4<f32>,
};

struct TerrainVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) fog_factor: f32,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
};

fn mask_from_mode(mode: f32, weight: f32) -> f32 {
    let mode_index = i32(round(mode));
    let complement = 1.0 - weight;
    if (mode_index == 1) {
        return complement;
    } else if (mode_index == 2) {
        return complement * complement;
    } else if (mode_index == 3) {
        return weight;
    } else if (mode_index == 4) {
        return weight * weight;
    } else if (mode_index == 5) {
        return weight * complement;
    }
    return 0.0;
}

fn projected_uv(input: TerrainVertexInput, moved: vec3<f32>) -> vec2<f32> {
    let flags = i32(round(input.uv_params.y));
    let u_delta = select(moved.x, -moved.z, (flags & 1) != 0);
    let v_delta = select(-moved.z, moved.y, (flags & 2) != 0);
    return input.detail_uv + input.uv_params.x * vec2<f32>(u_delta, v_delta);
}

@vertex
fn vertex(input: TerrainVertexInput) -> TerrainVertexOutput {
    let camera = view_bindings::view.world_position;
    let dx = abs(input.weight_origin.x - camera.x);
    let dy = abs(input.weight_origin.y - camera.y);
    let dz = abs(input.weight_origin.z - camera.z);
    let max_abs = max(dx, max(dy, dz));
    let weight = clamp(
        (max_abs * input.weight_origin.w - material.morph.x) * material.morph.y,
        0.0,
        1.0,
    );
    var position = mix(input.detail_position, input.coarse_position, weight);
    position.y += weight * (1.0 - weight) * input.morph.y;
    let uv = projected_uv(input, position - input.detail_position);
    let world_from_local = get_world_from_local(input.instance_index);
    let world_position = mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(position, 1.0),
    );
    let mask = mask_from_mode(input.morph.x, weight);
    let view_position = view_bindings::view.view_from_world * world_position;
    let depth = max(-view_position.z, 0.0);
    var out: TerrainVertexOutput;
    out.clip_position = position_world_to_clip(world_position.xyz);
    out.world_position = world_position;
    out.fog_factor = clamp(exp(-depth * material.params.x), 0.0, 1.0);
    out.uv = uv;
    out.colour = vec4<f32>(mask, 0.0, 1.0, 1.0);
    return out;
}
