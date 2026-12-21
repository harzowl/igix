//! Host effect material, geometry, descriptor and weather rendering tests.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::{AlphaMode, Handle, Quat, Transform, Vec2, Vec3};
use igix_gameplay::ColorRgb;
use igix_gameplay::flow::WeatherState;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::SmokeFadeMode;
use igix_render::EffectSpriteFrameScene;

use crate::combat_effects::geometry::{
    alpha_mode_for_fade, billboard_transform, decal_transform, fallback_material, sprite_material,
    tracer_ribbon_mesh,
};
use crate::combat_effects::{ENGINE_DECAL_SURFACE_OFFSET, ENGINE_TRACER_THICKNESS};
use crate::tests::approx;
use crate::weather_effects::geometry::{weather_depth_range, weather_opacity};
use crate::weather_effects::{WeatherCamera, build_weather_batch};

/// Builds one sprite frame rectangle normalized on a two-frame atlas.
fn sample_frame() -> EffectSpriteFrameScene {
    EffectSpriteFrameScene {
        min_u: 0.25,
        min_v: 0.0,
        max_u: 0.5,
        max_v: 0.5,
        width: 32,
        height: 16,
        advance_ticks: 1,
    }
}

/// Builds one authored weather state for host geometry tests.
fn sample_weather(is_rain: bool) -> WeatherState {
    WeatherState {
        task_id: 7,
        is_rain,
        traceline_start: 50.0,
        traceline_end: 20.0,
        rain_alpha: 0.3125,
        fade: 0.5,
        active: true,
    }
}

/// Builds the identity camera used by viewport weather tests.
fn sample_camera() -> WeatherCamera {
    WeatherCamera {
        position: Vec3::new(1.0, 2.0, 3.0),
        forward: Vec3::NEG_Z,
        right: Vec3::X,
        up: Vec3::Y,
        aspect: 16.0 / 9.0,
        tan_half_fov_y: 0.75,
    }
}

#[test]
fn authored_fade_modes_select_blend_additive_and_multiply_states() {
    assert_eq!(alpha_mode_for_fade(SmokeFadeMode::Alpha), AlphaMode::Blend);
    assert_eq!(alpha_mode_for_fade(SmokeFadeMode::Additive), AlphaMode::Add);
    assert_eq!(
        alpha_mode_for_fade(SmokeFadeMode::Darkening),
        AlphaMode::Multiply
    );
}

#[test]
fn sprite_material_uses_authored_colour_alpha_texture_and_frame_uvs() {
    let texture = Handle::default();
    let frame = sample_frame();
    let material = sprite_material(
        texture.clone(),
        Some(&frame),
        ColorRgb {
            red: 0.25,
            green: 0.5,
            blue: 0.75,
        },
        0.4,
        AlphaMode::Add,
    );
    let colour = material.base_color.to_srgba();

    assert_eq!(material.base_color_texture, Some(texture));
    assert_eq!(material.alpha_mode, AlphaMode::Add);
    assert!(material.unlit);
    assert!(material.cull_mode.is_none());
    assert!(approx(colour.red, 0.25));
    assert!(approx(colour.green, 0.5));
    assert!(approx(colour.blue, 0.75));
    assert!(approx(colour.alpha, 0.4));
    assert!(approx(
        material.uv_transform.transform_point2(Vec2::ZERO).x,
        0.25
    ));
    assert!(approx(
        material
            .uv_transform
            .transform_point2(Vec2::new(1.0, 1.0))
            .x,
        0.5
    ));
    assert!(approx(
        material.uv_transform.transform_point2(Vec2::ONE).y,
        0.5
    ));
}

#[test]
fn fallback_material_keeps_authored_tint_and_missing_art_uses_white_image() {
    let image = Handle::default();
    let material = fallback_material(
        image.clone(),
        ColorRgb {
            red: 1.0,
            green: 0.35,
            blue: 0.05,
        },
        0.55,
        AlphaMode::Multiply,
    );
    let colour = material.base_color.to_srgba();

    assert_eq!(material.base_color_texture, Some(image));
    assert_eq!(material.alpha_mode, AlphaMode::Multiply);
    assert!(approx(colour.red, 1.0));
    assert!(approx(colour.green, 0.35));
    assert!(approx(colour.blue, 0.05));
    assert!(approx(colour.alpha, 0.55));
}

#[test]
fn billboard_transform_faces_camera_and_applies_screen_rotation_and_size() {
    let camera_rotation = Quat::from_rotation_y(0.5);
    let position = WorldVector::new(2.0, 3.0, -4.0);
    let transformed = billboard_transform(position, camera_rotation, 0.25, 1.5);
    let facing = transformed.rotation * Vec3::Z;

    assert_eq!(transformed.translation, Vec3::new(2.0, 3.0, -4.0));
    assert_eq!(transformed.scale, Vec3::splat(1.5));
    assert!((facing - camera_rotation * Vec3::Z).length() < 1.0e-5);
    assert!(
        (transformed.rotation * Vec3::X - camera_rotation * Quat::from_rotation_z(0.25) * Vec3::X)
            .length()
            < 1.0e-5
    );
}

#[test]
fn decal_transform_aligns_quad_normal_and_offsets_from_surface() {
    let position = WorldVector::new(4.0, 5.0, 6.0);
    let normal = WorldVector::new(1.0, 0.0, 0.0);
    let transformed = decal_transform(position, normal, 0.2);
    let facing = transformed.rotation * Vec3::Z;

    assert!((facing - Vec3::X).length() < 1.0e-5);
    assert!(approx(
        transformed.translation.x,
        4.0 + ENGINE_DECAL_SURFACE_OFFSET
    ));
    assert!(approx(transformed.translation.y, 5.0));
    assert!(approx(transformed.scale.x, 0.2));
    assert!(approx(transformed.scale.y, 0.2));
}

#[test]
fn tracer_ribbon_mesh_uses_authored_endpoint_colours_and_alpha() {
    let start = WorldVector::new(0.0, 1.0, 0.0);
    let end = WorldVector::new(0.0, 1.0, -3.0);
    let start_colour = ColorRgb {
        red: 1.0,
        green: 0.25,
        blue: 0.0,
    };
    let end_colour = ColorRgb {
        red: 0.0,
        green: 0.5,
        blue: 1.0,
    };
    let mesh = tracer_ribbon_mesh(
        start,
        end,
        start_colour,
        end_colour,
        0.6,
        Quat::IDENTITY,
        ENGINE_TRACER_THICKNESS,
    )
    .expect("tracer mesh");
    let Some(VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("tracer colours expected");
    };

    assert_eq!(colours.len(), 4);
    assert_eq!(colours[0], [1.0, 0.25, 0.0, 0.6]);
    assert_eq!(colours[1], [1.0, 0.25, 0.0, 0.6]);
    assert_eq!(colours[2], [0.0, 0.5, 1.0, 0.6]);
    assert_eq!(colours[3], [0.0, 0.5, 1.0, 0.6]);
}

#[test]
fn weather_geometry_follows_authored_depth_alpha_fade_and_snow_selection() {
    let camera = sample_camera();
    let rain = sample_weather(true);
    let snow = sample_weather(false);

    assert_eq!(weather_depth_range(&rain), (20.0, 50.0));
    assert!(approx(weather_opacity(&rain), 0.15625));

    let rain_batch = build_weather_batch(&rain, &camera, 0.0).expect("rain batch");

    assert!(!rain_batch.uses_snow_texture);
    assert_eq!(rain_batch.positions.len(), 80 * 4);
    assert_eq!(rain_batch.indices.len(), 80 * 6);
    assert!(rain_batch.positions.iter().all(|position| {
        let depth = camera.position.z - position.z;

        (20.0..=50.0).contains(&depth)
    }));
    assert!(approx(rain_batch.colours[0].w, 0.0));
    assert!(approx(rain_batch.colours[2].w, 0.15625));

    let snow_batch = build_weather_batch(&snow, &camera, 0.0).expect("snow batch");

    assert!(snow_batch.uses_snow_texture);
    assert_eq!(snow_batch.positions.len(), 80 * 4);
    assert!(
        snow_batch
            .colours
            .iter()
            .all(|colour| approx(colour.w, 0.15625))
    );
    assert_eq!(snow_batch.uvs[0], Vec2::new(0.0, 0.0));
    assert_eq!(snow_batch.uvs[2], Vec2::new(1.0, 1.0));
}

#[test]
fn weather_geometry_tracks_traceline_depth_and_stops_at_zero_fade() {
    let camera = sample_camera();
    let mut state = sample_weather(true);

    state.traceline_start = 12.0;
    state.traceline_end = 4.0;
    state.rain_alpha = 0.5;
    state.fade = 1.0;

    let batch = build_weather_batch(&state, &camera, 0.0).expect("weather batch");

    assert_eq!(weather_depth_range(&state), (4.0, 12.0));
    assert!(batch.positions.iter().all(|position| {
        let depth = camera.position.z - position.z;

        (4.0..=12.0).contains(&depth)
    }));
    assert!(approx(batch.colours[2].w, 0.5));

    state.fade = 0.0;

    assert!(build_weather_batch(&state, &camera, 0.0).is_none());
}

#[test]
fn weather_camera_world_point_uses_camera_basis_and_frustum_extent() {
    let camera = sample_camera();
    let point = camera.world_point(10.0, 1.0, -1.0);

    assert!(approx(point.x, 1.0 + 10.0 * 0.75 * (16.0 / 9.0)));
    assert!(approx(point.y, 2.0 - 10.0 * 0.75));
    assert!(approx(point.z, 3.0 - 10.0));

    let projection = bevy::prelude::Projection::Perspective(Default::default());
    let built = WeatherCamera::from_transform(&Transform::IDENTITY, Some(&projection));

    assert!(built.aspect > 0.0);
    assert!(built.tan_half_fov_y > 0.0);
}
