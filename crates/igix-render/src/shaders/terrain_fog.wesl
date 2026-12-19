import bevy_pbr::render::mesh_view_bindings as view_bindings;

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
    fog_colour: vec4<f32>,
    params: vec4<f32>,
    morph: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: TerrainUniform;

struct TerrainVertexInput {
    @builtin(position) frag_position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
}

@fragment
fn fragment(input: TerrainVertexInput) -> @location(0) vec4<f32> {
    let view_position = view_bindings::view.view_from_world * input.world_position;
    let depth = max(-view_position.z, 0.0);
    let fog_amount = clamp(1.0 - exp(-depth * material.params.x), 0.0, 1.0);
    return vec4<f32>(srgb_to_linear(material.fog_colour.rgb), fog_amount);
}
