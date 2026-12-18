use bevy::image::Image;
use bevy::math::Vec3;
use bevy::pbr::Material;
use bevy::prelude::{AlphaMode, Handle};
use igix_world::{AlphaTest, MaterialDrawState, SceneColor};

use crate::fog::FogRange;
use crate::material::{
    CloudMaterial, CloudUniform, ModelLighting, ModelMaterial, ModelUniform, SkyDomeMaterial,
    TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainFog, TerrainLightmapMaterial,
    TerrainUniform,
};
use crate::tests::approx;
use crate::tests::fixture;

#[test]
fn material_modes_and_depth_bias_order_match_legacy_passes() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let model = ModelMaterial::new(
        Handle::<Image>::default(),
        MaterialDrawState::model_section(),
        lighting.model_uniform(&MaterialDrawState::model_section(), FogRange::disabled()),
    );
    let terrain_fog = TerrainFog::from_world(&scene);
    let camera = crate::camera::CameraSnapshot::from_transform(
        &crate::camera::spawn_camera_transform(&scene.spawn),
        1.0,
    );
    let uniform = terrain_fog.uniform(&camera);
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
    let lightmap =
        TerrainLightmapMaterial::new(Handle::default(), MaterialDrawState::terrain_lightmap());
    let dome = SkyDomeMaterial::new(MaterialDrawState::sky_dome());
    let cloud = CloudMaterial::new(
        Handle::default(),
        MaterialDrawState::sky_cloud(),
        cloud_uniform(),
        0.0,
        0.0,
    );

    assert_eq!(model.alpha_mode(), AlphaMode::Blend);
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
fn model_uniform_maps_lighting_alpha_test_and_fog_flags() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let mut state = MaterialDrawState::model_section();

    state.alpha_test = AlphaTest::Greater { threshold: 1 };

    let enabled_fog = FogRange {
        start: 5.0,
        end: 15.0,
        enabled: true,
    };
    let uniform = lighting.model_uniform(&state, enabled_fog);

    assert!(approx(uniform.alpha.x, 1.0 / 255.0));
    assert_eq!(uniform.alpha.y, 1.0);
    assert_eq!(uniform.fog_range.x, 5.0);
    assert_eq!(uniform.fog_range.y, 15.0);
    assert_eq!(uniform.fog_range.z, 1.0);
    assert_eq!(uniform.light_direction.w, 1.0);
    assert!(approx(uniform.ambient.x, 0.3));
    state.alpha_test = AlphaTest::Disabled;
    state.lighting_enabled = false;
    state.fog_enabled = false;

    let plain = lighting.model_uniform(&state, enabled_fog);

    assert_eq!(plain.alpha.y, 0.0);
    assert_eq!(plain.fog_range.z, 0.0);
    assert_eq!(plain.ambient.x, 1.0);
    assert_eq!(plain.light_direction.w, 0.0);
}

#[test]
fn terrain_uniform_tracks_camera_changes_and_cloud_scroll_wraps() {
    let camera = crate::camera::CameraSnapshot {
        position: Vec3::ZERO,
        forward: Vec3::Z,
        right: Vec3::X,
        up: Vec3::Y,
        aspect: 1.0,
        tan_half_fov_y: 0.75,
    };
    let mut terrain = TerrainUniform::new(
        camera.position,
        camera.forward,
        SceneColor::new(0.5, 0.5, 0.5),
        0.2048,
    );

    assert!(!terrain.set_camera(Vec3::ZERO, Vec3::Z));
    assert!(terrain.set_camera(Vec3::X, Vec3::Z));
    assert_eq!(terrain.camera_position.x, 1.0);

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
fn model_material_fog_range_updates_only_on_change() {
    let scene = fixture::synthetic_scene();
    let lighting = ModelLighting::from_world(&scene);
    let mut material = ModelMaterial::new(
        Handle::default(),
        MaterialDrawState::model_section(),
        ModelUniform {
            ambient: lighting.ambient,
            light_direction: lighting.light_direction,
            light_front: lighting.light_front,
            light_back: lighting.light_back,
            fog_colour: lighting.fog_colour,
            fog_range: bevy::math::Vec4::ZERO,
            alpha: bevy::math::Vec4::ZERO,
        },
    );
    let target = bevy::math::Vec4::new(1.0, 9.0, 1.0, 0.0);

    material.set_fog_range(target);
    assert_eq!(material.fog_range(), target);
    assert_eq!(material.uniform().fog_colour.x, lighting.fog_colour.x);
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
