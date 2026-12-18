@group(3) @binding(1) var lightmap_texture: texture_2d<f32>;
@group(3) @binding(2) var lightmap_sampler: sampler;

struct TerrainVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
}

@fragment
fn fragment(input: TerrainVertexInput) -> @location(0) vec4<f32> {
    let sampled = textureSample(lightmap_texture, lightmap_sampler, input.uv);
    return vec4<f32>(sampled.rgb, 1.0);
}
