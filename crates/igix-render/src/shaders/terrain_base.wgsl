struct TerrainUniform {
    fog_colour: vec4<f32>,
    params: vec4<f32>,
    morph: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: TerrainUniform;
@group(3) @binding(1) var base_texture: texture_2d<f32>;
@group(3) @binding(2) var base_sampler: sampler;

struct TerrainVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) fog_factor: f32,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
}

@fragment
fn fragment(input: TerrainVertexInput) -> @location(0) vec4<f32> {
    let sampled = textureSampleBias(base_texture, base_sampler, input.uv, material.params.y);
    let rgb = sampled.rgb * input.colour.r;
    let fogged = mix(material.fog_colour.rgb, rgb, input.fog_factor);
    return vec4<f32>(clamp(fogged, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
