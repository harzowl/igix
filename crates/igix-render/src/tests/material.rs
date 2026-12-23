use bevy::image::Image;
use bevy::math::Vec3;
use bevy::pbr::Material;
use bevy::prelude::{AlphaMode, Handle};
use bevy::render::render_resource::{BlendFactor, BlendState};
use igix_world::{AlphaTest, BlendMode, CullMode, MaterialDrawState, SceneColor};

use crate::material::{
    CloudMaterial, CloudUniform, EffectBlendMode, EffectMaterial, EffectTint, EffectUvRect,
    ModelLighting, ModelMaterial, ModelUniform, SkyDomeMaterial, TerrainAdditiveMaterial,
    TerrainBaseMaterial, TerrainFog, TerrainLightmapMaterial, TerrainUniform,
};
use crate::tests::approx;
use crate::tests::fixture;

#[test]
fn material_modes_and_depth_bias_order_match_legacy_passes() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let model = ModelMaterial::new(
        Handle::<Image>::default(),
        Handle::<Image>::default(),
        MaterialDrawState::model_section(),
        lighting.model_uniform(&MaterialDrawState::model_section()),
    );
    let terrain_fog = TerrainFog::from_world(&scene);
    let uniform = terrain_fog.uniform();
    let base = TerrainBaseMaterial::new(
        Handle::default(),
        MaterialDrawState::terrain_base(),
        uniform,
    );
    let additive = TerrainAdditiveMaterial::new(
        Handle::default(),
        MaterialDrawState::terrain_additive(),
        uniform,
    );
    let lightmap = TerrainLightmapMaterial::new(
        Handle::default(),
        MaterialDrawState::terrain_lightmap(),
        uniform,
    );
    let dome = SkyDomeMaterial::new(MaterialDrawState::sky_dome());
    let cloud = CloudMaterial::new(
        Handle::default(),
        MaterialDrawState::sky_cloud(),
        cloud_uniform(),
        0.0,
        0.0,
    );

    assert_eq!(model.alpha_mode(), AlphaMode::Opaque);
    assert_eq!(base.alpha_mode(), AlphaMode::Opaque);
    assert_eq!(additive.alpha_mode(), AlphaMode::Add);
    assert_eq!(lightmap.alpha_mode(), AlphaMode::Multiply);
    assert_eq!(dome.alpha_mode(), AlphaMode::Blend);
    assert_eq!(cloud.alpha_mode(), AlphaMode::Blend);
    assert_eq!(base.depth_bias(), 0.0);
    assert!(dome.depth_bias() < cloud.depth_bias());
    assert!(cloud.depth_bias() < additive.depth_bias());
    assert!(additive.depth_bias() < lightmap.depth_bias());
    assert!(lightmap.depth_bias() < 0.0);
    assert!(!ModelMaterial::enable_prepass());
}

#[test]
fn sprite_model_sections_write_depth_and_discard_transparent_texels() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let state = MaterialDrawState::model_sprite();

    assert_eq!(state.blend, BlendMode::AlphaBlend);
    assert_eq!(state.cull, CullMode::Back);
    assert_eq!(state.alpha_test, AlphaTest::Greater { threshold: 0 });
    assert!(state.depth_test);
    assert!(state.depth_write);
    assert!(state.fog_enabled);
    assert!(state.lighting_enabled);

    let material = ModelMaterial::new(
        Handle::<Image>::default(),
        Handle::<Image>::default(),
        state,
        lighting.model_uniform(&state),
    );

    assert_eq!(material.alpha_mode(), AlphaMode::Blend);
    assert!(material.uniform().alpha.y > 0.5);
    assert_eq!(material.uniform().alpha.x, 0.0);
}

#[test]
fn model_uniform_maps_lighting_alpha_test_and_fog_flags() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let mut state = MaterialDrawState::model_section();

    assert_eq!(state.blend, BlendMode::Opaque);
    assert_eq!(state.alpha_test, AlphaTest::Greater { threshold: 127 });
    state.alpha_test = AlphaTest::Greater { threshold: 1 };

    let uniform = lighting.model_uniform(&state);

    assert!(approx(uniform.alpha.x, 1.0 / 255.0));
    assert_eq!(uniform.alpha.y, 1.0);
    assert!(approx(uniform.fog.x, 0.1 * 4.096));
    assert_eq!(uniform.fog.y, 1.0);
    assert_eq!(uniform.light_direction.w, 1.0);
    assert_eq!(uniform.lightmap.x, 0.0);
    assert!(approx(uniform.ambient.x, 0.3));
    state.alpha_test = AlphaTest::Disabled;
    state.lighting_enabled = false;
    state.fog_enabled = false;

    let plain = lighting.model_uniform(&state);

    assert_eq!(plain.alpha.y, 0.0);
    assert_eq!(plain.fog.y, 0.0);
    assert_eq!(plain.ambient.x, 1.0);
    assert_eq!(plain.light_direction.w, 0.0);
}

#[test]
fn model_and_terrain_fog_share_colour_rate_and_depth_curve() {
    let mut scene = fixture::synthetic_scene();
    let shared = igix_world::StaticLightCategory {
        ambient_colour: SceneColor::new(0.25, 0.25, 0.25),
        fog_colour: SceneColor::new(0.576923, 0.538462, 0.480769),
        fog_density: 0.000945,
    };

    scene.presentation.lighting.terrain = shared;
    scene.presentation.lighting.object_category_one = shared;

    let model_lighting = ModelLighting::from_world(&scene);
    let terrain_fog = TerrainFog::from_world(&scene);
    let terrain_uniform = terrain_fog.uniform();
    let model_uniform = model_lighting.model_uniform(&MaterialDrawState::model_section());

    assert_eq!(model_uniform.fog.y, 1.0);
    assert!(approx(model_uniform.fog.x, terrain_uniform.params.x));
    assert!(approx(
        model_uniform.fog_colour.x,
        terrain_uniform.fog_colour.x
    ));
    assert!(approx(
        model_uniform.fog_colour.y,
        terrain_uniform.fog_colour.y
    ));
    assert!(approx(
        model_uniform.fog_colour.z,
        terrain_uniform.fog_colour.z
    ));

    let depth = 180.0_f32;
    let model_factor = (-depth * model_uniform.fog.x).exp();
    let terrain_alpha = 1.0 - (-depth * terrain_uniform.params.x).exp();

    assert!((model_factor + terrain_alpha - 1.0).abs() < 1.0e-5);
}

#[test]
fn terrain_fog_uniform_and_cloud_scroll_wraps() {
    let terrain = TerrainUniform::new(SceneColor::new(0.5, 0.5, 0.5), 0.2048, -0.4);

    assert!(approx(terrain.fog_colour.x, 0.5));
    assert!(approx(terrain.params.x, 0.2048));

    let mut cloud = CloudMaterial::new(
        Handle::default(),
        MaterialDrawState::sky_cloud(),
        cloud_uniform(),
        0.01,
        0.02,
    );

    cloud.advance_scroll(0.5);
    assert!(approx(cloud.uniform().layer.y, 0.15));
    assert!(approx(cloud.uniform().layer.z, 0.3));
    cloud.advance_scroll(4.0);
    assert!(approx(cloud.uniform().layer.y, 0.35));
    assert!(approx(cloud.uniform().layer.z, 0.7));
    assert!(cloud.scrolls());
}

#[test]
fn object_lighting_effect_scales_ambient_and_directional_uniforms() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let effect = igix_world::PlacementLightingEffect {
        ambient: SceneColor::new(0.5, 0.25, 0.75),
        angular: SceneColor::new(0.8, 0.4, 0.2),
    };
    let uniform = lighting
        .with_object_effect(effect)
        .model_uniform(&MaterialDrawState::model_section());

    assert!(approx(uniform.ambient.x, lighting.ambient.x * 0.5));
    assert!(approx(uniform.ambient.y, lighting.ambient.y * 0.25));
    assert!(approx(uniform.ambient.z, lighting.ambient.z * 0.75));
    assert!(approx(uniform.light_front.x, lighting.light_front.x * 0.8));
    assert!(approx(uniform.light_front.y, lighting.light_front.y * 0.4));
    assert!(approx(uniform.light_back.z, lighting.light_back.z * 0.2));
    assert_eq!(
        uniform.light_direction,
        lighting
            .model_uniform(&MaterialDrawState::model_section())
            .light_direction
    );
}

#[test]
fn model_material_keeps_static_fog_constants() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let material = ModelMaterial::new(
        Handle::default(),
        Handle::default(),
        MaterialDrawState::model_section(),
        ModelUniform {
            ambient: lighting.ambient,
            light_direction: lighting.light_direction,
            light_front: lighting.light_front,
            light_back: lighting.light_back,
            fog_colour: lighting.fog_colour,
            fog: bevy::math::Vec4::new(lighting.fog_rate, 1.0, 0.0, 0.0),
            alpha: bevy::math::Vec4::ZERO,
            lightmap: bevy::math::Vec4::ZERO,
        },
    );

    assert_eq!(material.uniform().fog.x, lighting.fog_rate);
    assert_eq!(material.uniform().fog_colour.x, lighting.fog_colour.x);
}

fn effect_tint() -> EffectTint {
    EffectTint {
        red: 0.25,
        green: 0.5,
        blue: 0.75,
        alpha: 0.4,
    }
}

fn cloud_uniform() -> CloudUniform {
    CloudUniform {
        camera_forward: Vec3::Z.extend(0.0),
        camera_right: Vec3::X.extend(0.0),
        camera_up: Vec3::Y.extend(0.0),
        projection: bevy::math::Vec4::new(0.75, 1.0, 0.0, 0.0),
        sky: bevy::math::Vec4::new(1.0, 2.0, 1.5, 0.0),
        layer: bevy::math::Vec4::new(0.01, 0.0, 0.0, 0.8),
        tint: bevy::math::Vec4::new(1.0, 0.9, 0.8, 0.0),
    }
}

#[test]
fn effect_material_maps_exact_retail_blend_depth_and_uv_policy() {
    let texture = Handle::<Image>::default();
    let tint = effect_tint();
    let alpha = EffectMaterial::builder()
        .texture(texture.clone())
        .tint(tint)
        .blend_mode(EffectBlendMode::Alpha)
        .uv_rect(EffectUvRect {
            min_u: 0.25,
            min_v: 0.0,
            max_u: 0.5,
            max_v: 0.5,
        })
        .build();
    let sorted = EffectMaterial::builder()
        .texture(texture.clone())
        .tint(tint)
        .blend_mode(EffectBlendMode::Alpha)
        .sort_bias(-12.5)
        .build();
    assert_eq!(alpha.texture(), &texture);
    assert_eq!(alpha.tint(), tint);
    assert_eq!(alpha.blend_mode(), EffectBlendMode::Alpha);
    assert_eq!(alpha.alpha_mode(), AlphaMode::Blend);
    assert_eq!(alpha.depth_bias(), 0.0);
    assert_eq!(sorted.depth_bias(), -12.5);
    assert_eq!(
        alpha.uv_rect(),
        EffectUvRect {
            min_u: 0.25,
            min_v: 0.0,
            max_u: 0.5,
            max_v: 0.5,
        }
    );
    assert_eq!(alpha.uniform().params.x, 0.0);
}

#[test]
fn effect_material_maps_blend_mode_states_and_capabilities() {
    let texture = Handle::<Image>::default();
    let tint = effect_tint();
    let additive = EffectMaterial::builder()
        .texture(texture.clone())
        .tint(tint)
        .blend_mode(EffectBlendMode::Additive)
        .build();
    let darkening = EffectMaterial::builder()
        .texture(texture)
        .tint(tint)
        .blend_mode(EffectBlendMode::Darkening)
        .build();
    let additive_blend = EffectBlendMode::Additive.blend_state();

    assert_eq!(additive_blend.color.src_factor, BlendFactor::SrcAlpha);
    assert_eq!(additive_blend.color.dst_factor, BlendFactor::One);
    assert_eq!(additive.blend_mode(), EffectBlendMode::Additive);
    assert_eq!(additive.uniform().params.x, 0.0);

    let darkening_blend = EffectBlendMode::Darkening.blend_state();

    assert_eq!(darkening_blend.color.src_factor, BlendFactor::Zero);
    assert_eq!(darkening_blend.color.dst_factor, BlendFactor::OneMinusSrc);
    assert_eq!(darkening.blend_mode(), EffectBlendMode::Darkening);
    assert_eq!(darkening.uniform().params.x, 1.0);
    assert_eq!(
        EffectBlendMode::Alpha.blend_state(),
        BlendState::ALPHA_BLENDING
    );
    assert!(!EffectMaterial::enable_prepass());
    assert!(!EffectMaterial::enable_shadows());
    assert!(!EffectMaterial::enable_oit());
}

#[test]
fn authored_mipmap_bias_reaches_model_terrain_and_cloud_uniforms() {
    let mut scene = fixture::synthetic_scene();

    scene.presentation.mipmap.standard_lod_bias = -0.4;

    let model_lighting = ModelLighting::from_world(&scene);
    let model_uniform = model_lighting.model_uniform(&MaterialDrawState::model_section());
    let terrain_fog = TerrainFog::from_world(&scene);
    let terrain_uniform = terrain_fog.uniform();
    let cloud = crate::material::cloud_sky_params(&scene.presentation.sky, -0.4);

    assert!(approx(model_lighting.mip_bias, -0.4));
    assert!(approx(model_uniform.lightmap.z, -0.4));
    assert!(approx(terrain_uniform.params.y, -0.4));
    assert!(approx(cloud.w, -0.4));
    assert!(approx(crate::vectors::vec4_lightmap(true, -0.4).z, -0.4));
}
