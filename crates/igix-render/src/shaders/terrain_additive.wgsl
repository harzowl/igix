struct TerrainUniform {
    camera_position: vec4<f32>,
    camera_forward: vec4<f32>,
    fog_colour: vec4<f32>,
    params: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: TerrainUniform;
@group(3) @binding(1) var base_texture: texture_2d<f32>;
@group(3) @binding(2) var base_sampler: sampler;

struct TerrainVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(5) colour: vec4<f32>,
}

@fragment
fn fragment(input: TerrainVertexInput) -> @location(0) vec4<f32> {
    let sampled = textureSample(base_texture, base_sampler, input.uv);
    let depth = max(
        dot(input.world_position.xyz - material.camera_position.xyz, material.camera_forward.xyz),
        0.0,
    );
    let transmittance = exp(-depth * material.params.x);
    let rgb = sampled.rgb * input.colour.r * transmittance;
    return vec4<f32>(rgb, 0.0);
}
