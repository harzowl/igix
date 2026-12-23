struct TerrainUniform {
    fog_colour: vec4<f32>,
    params: vec4<f32>,
    morph: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: TerrainUniform;
@group(3) @binding(1) var lightmap_texture: texture_2d<f32>;
@group(3) @binding(2) var lightmap_sampler: sampler;

struct TerrainVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) fog_factor: f32,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
}

@fragment
fn fragment(input: TerrainVertexInput) -> @location(0) vec4<f32> {
    let sampled = textureSampleBias(lightmap_texture, lightmap_sampler, input.uv, material.params.y);
    let fogged = mix(vec3<f32>(1.0), sampled.rgb, input.fog_factor);
    return vec4<f32>(fogged, 1.0);
}
