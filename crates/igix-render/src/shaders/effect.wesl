import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
};

struct EffectUniform {
    base_color: vec4<f32>,
    uv_rect: vec4<f32>,
    params: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: EffectUniform;
@group(3) @binding(1) var base_texture: texture_2d<f32>;
@group(3) @binding(2) var base_sampler: sampler;

struct EffectVertexInput {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
}

struct EffectVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

@vertex
fn vertex(input: EffectVertexInput) -> EffectVertexOutput {
    let world_from_local = get_world_from_local(input.instance_index);
    let world_position =
        mesh_position_local_to_world(world_from_local, vec4<f32>(input.position, 1.0));
    var out: EffectVertexOutput;
    out.clip_position = position_world_to_clip(world_position.xyz);
    out.uv = input.uv;
    out.colour = input.colour;
    return out;
}

@fragment
fn fragment(input: EffectVertexOutput) -> @location(0) vec4<f32> {
    let uv = input.uv * material.uv_rect.zw + material.uv_rect.xy;
    let sampled = textureSample(base_texture, base_sampler, uv);
    var colour = sampled * material.base_color * input.colour;
    if (material.params.x > 0.5) {
        colour = vec4<f32>(colour.rgb * colour.a, 1.0);
    }
    return colour;
}
