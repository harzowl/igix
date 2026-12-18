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
    let fog_amount = clamp(1.0 - exp(-depth * material.params.x), 0.0, 1.0);
    let transmittance = 1.0 - fog_amount;
    let surface = srgb_to_linear(sampled.rgb) * input.colour.r * transmittance;
    let fog = srgb_to_linear(material.fog_colour.rgb) * fog_amount;
    return vec4<f32>(clamp(surface + fog, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
