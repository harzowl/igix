struct SkyUniform {
    tint: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: SkyUniform;

struct SkyVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(5) colour: vec4<f32>,
}

@fragment
fn fragment(input: SkyVertexInput) -> @location(0) vec4<f32> {
    return vec4<f32>(input.colour.rgb * material.tint.rgb, 1.0);
}
