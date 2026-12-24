use crate::material::TerrainUniform;
use crate::shader::{
    CLOUD_SHADER, EFFECT_SHADER, MODEL_SHADER, SKY_DOME_SHADER, TERRAIN_ADDITIVE_SHADER,
    TERRAIN_BASE_SHADER, TERRAIN_LIGHTMAP_SHADER, TERRAIN_VERTEX_SHADER,
};
use igix_world::SceneColor;

fn shader_sources() -> [&'static str; 8] {
    [
        include_str!("../shaders/model.wesl"),
        include_str!("../shaders/terrain.wesl"),
        include_str!("../shaders/terrain_base.wgsl"),
        include_str!("../shaders/terrain_additive.wgsl"),
        include_str!("../shaders/terrain_lightmap.wgsl"),
        include_str!("../shaders/sky_dome.wgsl"),
        include_str!("../shaders/cloud.wgsl"),
        include_str!("../shaders/effect.wesl"),
    ]
}

#[test]
fn embedded_shader_paths_point_to_expected_embedded_assets() {
    assert_eq!(MODEL_SHADER, "embedded://igix_render/shaders/model.wesl");
    assert_eq!(
        TERRAIN_VERTEX_SHADER,
        "embedded://igix_render/shaders/terrain.wesl"
    );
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
        SKY_DOME_SHADER,
        "embedded://igix_render/shaders/sky_dome.wgsl"
    );
    assert_eq!(CLOUD_SHADER, "embedded://igix_render/shaders/cloud.wgsl");
    assert_eq!(EFFECT_SHADER, "embedded://igix_render/shaders/effect.wesl");
}

#[test]
fn shader_sources_declare_material_bindings_and_legacy_features() {
    let [
        model,
        terrain_vertex,
        base,
        additive,
        lightmap,
        dome,
        cloud,
        effect,
    ] = shader_sources();

    assert_model_shader_features(model);
    assert!(base.contains("textureSample") && base.contains("input.colour.r"));
    assert!(base.contains("let rgb = sampled.rgb * input.colour.r;"));
    assert!(additive.contains("let rgb = sampled.rgb * input.colour.r;"));
    assert!(lightmap.contains(
        "textureSampleBias(lightmap_texture, lightmap_sampler, input.uv, material.params.y)"
    ));
    assert!(dome.contains("input.colour.rgb * material.tint.rgb"));
    assert!(cloud.contains("@vertex") && cloud.contains("near_distance"));
    assert!(cloud.contains("scaled_depth"));
    assert!(cloud.contains("sampled.a * material.layer.w * near_fade"));
    assert!(cloud.contains("sampled.rgb * material.tint.rgb"));
    assert!(effect.contains("@vertex") && effect.contains("@fragment"));
    assert!(effect.contains("@group(3) @binding(0) var<uniform> material"));
    assert!(effect.contains("material.uv_rect.zw + material.uv_rect.xy"));
    assert!(effect.contains("sampled * material.base_color * input.colour"));
    assert!(effect.contains("material.params.x > 0.5"));
    assert!(terrain_vertex.contains("view_bindings::view.world_position"));
    assert!(terrain_vertex.contains("view_bindings::view.view_from_world"));
    assert!(terrain_vertex.contains("mix(input.detail_position, input.coarse_position, weight)"));
    assert!(terrain_vertex.contains("weight * (1.0 - weight) * input.morph.y"));
    assert!(terrain_vertex.contains("mask_from_mode(input.morph.x, weight)"));
    assert!(terrain_vertex.contains("projected_uv(input, position - input.detail_position)"));
    assert!(terrain_vertex.contains("out.uv = uv;"));
    assert!(terrain_vertex.contains("input.weight_origin.w"));
    assert!(terrain_vertex.contains("let dy = abs(input.weight_origin.y - camera.y);"));
    assert!(terrain_vertex.contains("let max_abs = max(dx, max(dy, dz));"));
    assert!(terrain_vertex.contains("material.morph.x"));
    assert!(
        terrain_vertex
            .contains("out.fog_factor = clamp(exp(-depth * material.params.x), 0.0, 1.0);")
    );
}

/// Asserts the model shader declares its material bindings and legacy features.
fn assert_model_shader_features(model: &str) {
    assert!(model.contains("@vertex") && model.contains("@fragment"));
    assert!(model.contains("bevy_pbr::render::"));
    assert!(model.contains("mesh_functions"));
    assert!(model.contains("@group(3) @binding(0)"));
    assert!(model.contains("@group(3) @binding(3) var lightmap_texture"));
    assert!(model.contains("material.lightmap.x > 0.5"));
    assert!(model.contains("material.light_direction.w > 0.5"));
    assert!(model.contains("@location(4) model_normal: vec4<f32>"));
    assert!(model.contains("mesh_normal_local_to_world(input.model_normal.xyz"));
    assert!(model.contains("input.lightmap_uv.x >= 0.0"));
    assert!(model.contains("textureSampleBias("));
    assert!(model.contains("material.lightmap.z"));
    assert!(model.contains("discard"));
    assert!(model.contains("view_from_world"));
    assert!(model.contains("exp(-depth * material.fog.x)"));
    assert!(model.contains("input.fog_factor"));
    assert!(model.contains("material.blend.x > 0.5"));
    assert!(
        model.contains(
            "return vec4<f32>(clamp(fogged * alpha, vec3<f32>(0.0), vec3<f32>(1.0)), 0.0);"
        )
    );
}

#[test]
fn terrain_vertex_shader_morph_constants_match_world_grid() {
    let vertex_shader = include_str!("../shaders/terrain.wesl");
    let uniform = TerrainUniform::new(SceneColor::new(0.5, 0.5, 0.5), 0.1, -0.4);
    let expected_offset = ((igix_world::TERRAIN_LOD_GRID_SIZE + 64) as f32 * 0.375 + 0.5).floor();
    let expected_factor = 2.666_666_7_f32 / (igix_world::TERRAIN_LOD_GRID_SIZE - 64) as f32;

    assert!((uniform.morph.x - expected_offset).abs() < 1.0e-6);
    assert!((uniform.morph.y - expected_factor).abs() < 1.0e-6);
    assert!(vertex_shader.contains("- material.morph.x) * material.morph.y"));
}

#[test]
fn model_and_terrain_shaders_blend_in_display_space() {
    let [model, _, base, additive, lightmap, dome, cloud, effect] = shader_sources();

    assert!(
        model.contains("let fogged = mix(material.fog_colour.rgb, display, input.fog_factor);")
    );
    assert!(model.contains("} else {\n        shaded = shaded * input.lit_colour;\n    }"));
    assert!(base.contains("mix(material.fog_colour.rgb, rgb, input.fog_factor)"));
    assert!(additive.contains("let fogged = rgb * input.fog_factor;"));
    assert!(lightmap.contains("mix(vec3<f32>(1.0), sampled.rgb, input.fog_factor)"));
    assert!(dome.contains("input.colour.rgb * material.tint.rgb"));
    assert!(cloud.contains("sampled.rgb * material.tint.rgb"));

    assert!(effect.contains("colour = vec4<f32>(colour.rgb * colour.a, 1.0);"));

    for source in [model, base, additive, lightmap, dome, cloud, effect] {
        assert!(!source.contains("srgb_to_linear"));
    }
}
