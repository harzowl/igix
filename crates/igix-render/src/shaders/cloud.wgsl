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

struct CloudUniform {
    camera_forward: vec4<f32>,
    camera_right: vec4<f32>,
    camera_up: vec4<f32>,
    projection: vec4<f32>,
    sky: vec4<f32>,
    layer: vec4<f32>,
    tint: vec4<f32>,
}

@group(3) @binding(0) var<uniform> material: CloudUniform;
@group(3) @binding(1) var cloud_texture: texture_2d<f32>;
@group(3) @binding(2) var cloud_sampler: sampler;

struct CloudVertexInput {
    @location(0) position: vec3<f32>,
}

struct CloudVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(input: CloudVertexInput) -> CloudVertexOutput {
    var out: CloudVertexOutput;
    out.clip_position = vec4<f32>(input.position.xy, 0.0, 1.0);
    out.uv = vec2<f32>(input.position.x * 0.5 + 0.5, 0.5 - input.position.y * 0.5);
    return out;
}

@fragment
fn fragment(input: CloudVertexOutput) -> @location(0) vec4<f32> {
    let ndc = vec2<f32>(input.uv.x * 2.0 - 1.0, 1.0 - input.uv.y * 2.0);
    let tan_half_y = material.projection.x;
    let aspect = material.projection.y;
    let direction = normalize(
        material.camera_forward.xyz +
            material.camera_right.xyz * (ndc.x * tan_half_y * aspect) +
            material.camera_up.xyz * (ndc.y * tan_half_y),
    );
    let raw_z = direction.y;
    let upward = raw_z > 0.0001;
    let safe_z = select(0.0001, raw_z, upward);
    let level_scale = material.sky.x;
    let grid_scale = material.sky.y;
    let near_distance = material.sky.z;
    let depth_scale = level_scale / safe_z;
    let world_x = depth_scale * direction.x;
    let world_y = depth_scale * (-direction.z);
    let uv = vec2<f32>(world_x, world_y) * material.layer.x + material.layer.yz;
    let sampled = textureSample(cloud_texture, cloud_sampler, uv);
    let forward_raw = vec3<f32>(
        material.camera_forward.x,
        -material.camera_forward.z,
        material.camera_forward.y,
    );
    let scaled_depth = world_x * forward_raw.x + world_y * forward_raw.y +
        level_scale * forward_raw.z;
    var near_fade = 1.0;
    let denominator = near_distance - grid_scale;
    if (scaled_depth > 0.0 && near_distance <= scaled_depth && abs(denominator) > 0.0001) {
        near_fade = (near_distance - near_distance * grid_scale / scaled_depth) / denominator;
        near_fade = clamp(near_fade, 0.0, 0.999);
    }
    let visibility = select(0.0, 1.0, upward);
    let alpha = clamp(sampled.a * material.layer.w * near_fade * visibility, 0.0, 1.0);
    return vec4<f32>(srgb_to_linear(sampled.rgb * material.tint.rgb), alpha);
}
