import bevy_pbr::render::{
    mesh_functions::{get_world_from_local, mesh_normal_local_to_world, mesh_position_local_to_world},
    view_transformations::position_world_to_clip,
};
import bevy_pbr::render::mesh_view_bindings as view_bindings;

struct ModelUniform {
    ambient: vec4<f32>,
    light_direction: vec4<f32>,
    light_front: vec4<f32>,
    light_back: vec4<f32>,
    fog_colour: vec4<f32>,
    fog: vec4<f32>,
    alpha: vec4<f32>,
    lightmap: vec4<f32>,
    blend: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: ModelUniform;
@group(3) @binding(1) var base_texture: texture_2d<f32>;
@group(3) @binding(2) var base_sampler: sampler;
@group(3) @binding(3) var lightmap_texture: texture_2d<f32>;
@group(3) @binding(4) var lightmap_sampler: sampler;

struct ModelVertexInput {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    @location(4) model_normal: vec4<f32>,
    @location(5) colour: vec4<f32>,
};

struct ModelVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) lit_colour: vec3<f32>,
    @location(3) fog_factor: f32,
    @location(4) lightmap_uv: vec2<f32>,
    @location(5) base_rect: vec4<f32>,
};

@vertex
fn vertex(input: ModelVertexInput) -> ModelVertexOutput {
    let world_from_local = get_world_from_local(input.instance_index);
    let world_position =
        mesh_position_local_to_world(world_from_local, vec4<f32>(input.position, 1.0));
    var lit = material.ambient.rgb;
    if (material.light_direction.w > 0.5) {
        let world_normal =
            normalize(mesh_normal_local_to_world(input.model_normal.xyz, input.instance_index));
        let raw_dot = dot(world_normal, material.light_direction.xyz);
        if (raw_dot >= 0.0) {
            lit += material.light_front.rgb * raw_dot;
        } else {
            lit += material.light_back.rgb * (-raw_dot);
        }
    }
    let view_position = view_bindings::view.view_from_world * world_position;
    let depth = max(-view_position.z, 0.0);
    var fog = 1.0;
    if (material.fog.y > 0.5) {
        fog = exp(-depth * material.fog.x);
    }
    var out: ModelVertexOutput;
    out.clip_position = position_world_to_clip(world_position.xyz);
    out.uv = input.uv;
    if (material.lightmap.y > 0.5) {
        out.colour = vec4<f32>(input.colour.rgb, 1.0);
        out.base_rect = vec4<f32>(input.normal.x, input.normal.y, input.normal.z, input.colour.a);
    } else {
        out.colour = input.colour;
        out.base_rect = vec4<f32>(0.0, 0.0, 1.0, 1.0);
    }
    out.lit_colour = max(lit, vec3<f32>(0.0));
    out.fog_factor = fog;
    out.lightmap_uv = input.uv_b;
    return out;
}

@fragment
fn fragment(input: ModelVertexOutput) -> @location(0) vec4<f32> {
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    var base_uv = input.uv;
    var vertex_alpha = input.colour.a;
    var sampled = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    if (material.lightmap.y > 0.5) {
        base_uv = fract(input.uv) * input.base_rect.zw + input.base_rect.xy;
        let bias_scale = exp2(material.lightmap.z);
        sampled = textureSampleGrad(
            base_texture,
            base_sampler,
            base_uv,
            uv_dx * input.base_rect.zw * bias_scale,
            uv_dy * input.base_rect.zw * bias_scale,
        );
        vertex_alpha = 1.0;
    } else {
        sampled = textureSampleBias(base_texture, base_sampler, base_uv, material.lightmap.z);
    }
    let alpha = sampled.a * vertex_alpha;
    if (material.alpha.y > 0.5 && alpha <= material.alpha.x) {
        discard;
    }
    var shaded = sampled.rgb * input.colour.rgb;
    if (material.lightmap.x > 0.5 && input.lightmap_uv.x >= 0.0) {
        let baked = textureSampleBias(
            lightmap_texture,
            lightmap_sampler,
            input.lightmap_uv,
            material.lightmap.z,
        );
        shaded = shaded * baked.rgb;
    } else {
        shaded = shaded * input.lit_colour;
    }
    let display = clamp(shaded, vec3<f32>(0.0), vec3<f32>(1.0));
    let fogged = mix(material.fog_colour.rgb, display, input.fog_factor);
    if (material.blend.x > 0.5) {
        return vec4<f32>(clamp(fogged * alpha, vec3<f32>(0.0), vec3<f32>(1.0)), 0.0);
    }
    return vec4<f32>(clamp(fogged, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}
