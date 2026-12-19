use crate::shader::{
    CLOUD_SHADER, MODEL_SHADER, SKY_DOME_SHADER, TERRAIN_ADDITIVE_SHADER, TERRAIN_BASE_SHADER,
    TERRAIN_FOG_SHADER, TERRAIN_LIGHTMAP_SHADER,
};

#[test]
fn embedded_shader_paths_point_to_expected_embedded_assets() {
    assert_eq!(MODEL_SHADER, "embedded://igix_render/shaders/model.wesl");
    assert_eq!(
        TERRAIN_BASE_SHADER,
        "embedded://igix_render/shaders/terrain_base.wgsl"
    );
    assert_eq!(
        TERRAIN_ADDITIVE_SHADER,
        "embedded://igix_render/shaders/terrain_additive.wgsl"
    );
    assert_eq!(
        TERRAIN_LIGHTMAP_SHADER,
        "embedded://igix_render/shaders/terrain_lightmap.wgsl"
    );
    assert_eq!(
        TERRAIN_FOG_SHADER,
        "embedded://igix_render/shaders/terrain_fog.wesl"
    );
    assert_eq!(
        SKY_DOME_SHADER,
        "embedded://igix_render/shaders/sky_dome.wgsl"
    );
    assert_eq!(CLOUD_SHADER, "embedded://igix_render/shaders/cloud.wgsl");
}

#[test]
fn shader_sources_declare_material_bindings_and_legacy_features() {
    let model = include_str!("../shaders/model.wesl");
    let base = include_str!("../shaders/terrain_base.wgsl");
    let additive = include_str!("../shaders/terrain_additive.wgsl");
    let lightmap = include_str!("../shaders/terrain_lightmap.wgsl");
    let fog = include_str!("../shaders/terrain_fog.wesl");
    let dome = include_str!("../shaders/sky_dome.wgsl");
    let cloud = include_str!("../shaders/cloud.wgsl");

    assert!(model.contains("@vertex") && model.contains("@fragment"));
    assert!(model.contains("bevy_pbr::render::"));
    assert!(model.contains("mesh_functions"));
    assert!(model.contains("@group(3) @binding(0)"));
    assert!(model.contains("@group(3) @binding(3) var lightmap_texture"));
    assert!(model.contains("material.lightmap.x > 0.5"));
    assert!(model.contains("textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv)"));
    assert!(model.contains("discard"));
    assert!(model.contains("view_from_world"));
    assert!(model.contains("exp(-depth * material.fog.x)"));
    assert!(model.contains("srgb_to_linear(material.fog_colour.rgb)"));
    assert!(model.contains("srgb_to_linear(display)"));
    assert!(model.contains("input.fog_factor"));
    assert!(base.contains("textureSample") && base.contains("input.colour.r"));
    assert!(base.contains("let rgb = srgb_to_linear(sampled.rgb) * input.colour.r;"));
    assert!(additive.contains("let rgb = srgb_to_linear(sampled.rgb) * input.colour.r;"));
    assert!(lightmap.contains("srgb_to_linear(sampled.rgb)"));
    assert!(fog.contains("bevy_pbr::render::mesh_view_bindings"));
    assert!(fog.contains("view_bindings::view.view_from_world"));
    assert!(fog.contains("exp(-depth * material.params.x)"));
    assert!(fog.contains("srgb_to_linear(material.fog_colour.rgb)"));
    assert!(fog.contains("fog_amount"));
    assert!(dome.contains("input.colour.rgb * material.tint.rgb"));
    assert!(dome.contains("srgb_to_linear(input.colour.rgb * material.tint.rgb)"));
    assert!(cloud.contains("@vertex") && cloud.contains("near_distance"));
    assert!(cloud.contains("scaled_depth"));
    assert!(cloud.contains("sampled.a * material.layer.w * near_fade"));
    assert!(cloud.contains("srgb_to_linear(sampled.rgb * material.tint.rgb)"));
}

#[test]
fn model_and_terrain_fog_blend_in_the_same_linear_space() {
    let model = include_str!("../shaders/model.wesl");
    let fog = include_str!("../shaders/terrain_fog.wesl");

    assert!(!model.contains("mix(material.fog_colour.rgb, shaded, input.fog_factor)"));
    assert!(model.contains("let fogged_linear = mix("));
    assert!(model.contains("srgb_to_linear(material.fog_colour.rgb),"));
    assert!(model.contains("srgb_to_linear(display),"));
    assert!(fog.contains("srgb_to_linear(material.fog_colour.rgb)"));
    assert!(fog.contains("fog_amount"));
    assert!(model.contains("let depth = max(-view_position.z, 0.0);"));
    assert!(fog.contains("let depth = max(-view_position.z, 0.0);"));
}
