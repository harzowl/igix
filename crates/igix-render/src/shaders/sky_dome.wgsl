fn srgb_channel_to_linear(value: f32) -> f32 {
    if (value <= 0.04045) {
        return value / 12.92;
    }
    return pow((value + 0.055) / 1.055, 2.4);
}

fn srgb_to_linear(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_channel_to_linear(color.r),
        srgb_channel_to_linear(color.g),
        srgb_channel_to_linear(color.b),
    );
}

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
    return vec4<f32>(srgb_to_linear(input.colour.rgb * material.tint.rgb), 1.0);
}
