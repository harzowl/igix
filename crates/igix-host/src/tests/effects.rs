//! Host effect policy, material, geometry, ordering and weather rendering tests.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::{
    Handle, OrthographicProjection, PerspectiveProjection, Projection, Quat, Transform, Vec2, Vec3,
};
use igix_gameplay::ColorRgb;
use igix_gameplay::flow::WeatherState;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectDescriptor, EffectSprite, SmokeFadeMode};
use igix_render::{EffectBlendMode, EffectSpriteFrameScene};

use crate::combat_effects::geometry::{
    DECAL_SURFACE_OFFSET_METRES, EffectCameraView, RECOVERED_TRACER_MIN_ALPHA, billboard_transform,
    decal_transform, min_screen_billboard_size, sprite_material,
};
use crate::effect_policy::{
    EffectRenderPolicy, EffectTransparentOrder, camera_view_distance, effect_order_key,
    effect_sort_bias, order_effect_descriptors, weather_order_key, weather_sort_bias,
};
use crate::tests::approx;
use crate::weather_effects::WeatherOpacity;
use crate::weather_effects::{
    WeatherBatch, WeatherCamera, WeatherProbeBand, WeatherTracelineProbeRaw, weather_cell_pitch,
};

mod helpers;

pub(crate) use helpers::{quad_centre, sample_camera, sample_weather, unique_weather_cells};
use helpers::{sample_frame, sprite_descriptor};

#[test]
fn effect_policies_encode_depth_cull_blend_and_emission_order_rules() {
    let alpha = EffectRenderPolicy::card(SmokeFadeMode::Alpha);
    let additive = EffectRenderPolicy::card(SmokeFadeMode::Additive);
    let darkening = EffectRenderPolicy::card(SmokeFadeMode::Darkening);
    let decal = EffectRenderPolicy::decal();
    let tracer = EffectRenderPolicy::tracer();
    let weather = EffectRenderPolicy::weather();

    assert_eq!(alpha.blend_mode, EffectBlendMode::Alpha);
    assert_eq!(additive.blend_mode, EffectBlendMode::Additive);
    assert_eq!(darkening.blend_mode, EffectBlendMode::Darkening);
    assert_eq!(decal.blend_mode, EffectBlendMode::Alpha);
    assert_eq!(tracer.blend_mode, EffectBlendMode::Alpha);
    assert_eq!(weather.blend_mode, EffectBlendMode::Alpha);

    for policy in [alpha, additive, darkening, decal, tracer, weather] {
        assert!(policy.depth_test);
        assert!(!policy.depth_write);
        assert!(!policy.cull_back);
    }

    assert_eq!(
        alpha.transparent_order,
        EffectTransparentOrder::EmissionOrder
    );
    assert_eq!(
        decal.transparent_order,
        EffectTransparentOrder::EmissionOrder
    );
    assert_eq!(
        tracer.transparent_order,
        EffectTransparentOrder::EmissionOrder
    );
    assert_eq!(
        weather.transparent_order,
        EffectTransparentOrder::WeatherSlabOrder
    );
}

#[test]
fn effect_descriptor_order_preserves_emission_order() {
    let ordered = order_effect_descriptors(vec![
        sprite_descriptor(10.0),
        sprite_descriptor(-2.0),
        sprite_descriptor(4.0),
    ]);
    let positions: Vec<f64> = ordered
        .iter()
        .map(|descriptor| match descriptor {
            EffectDescriptor::Sprite { position, .. } => position.x,
            _ => panic!("sprite descriptor expected"),
        })
        .collect();

    assert_eq!(positions, vec![10.0, -2.0, 4.0]);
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
        SmokeFadeMode::Additive,
    );
    let tint = material.tint();
    let uv = material.uv_rect();

    assert_eq!(material.texture(), &texture);
    assert_eq!(material.blend_mode(), EffectBlendMode::Additive);
    assert!(approx(tint.red, 0.25));
    assert!(approx(tint.green, 0.5));
    assert!(approx(tint.blue, 0.75));
    assert!(approx(tint.alpha, 0.4));
    assert!(approx(uv.min_u, 0.25));
    assert!(approx(uv.max_u, 0.5));
    assert!(approx(uv.min_v, 0.0));
    assert!(approx(uv.max_v, 0.5));
}

#[test]
fn authored_sprite_material_keeps_tint_alpha_and_darkening_policy() {
    let image = Handle::default();
    let material = sprite_material(
        image.clone(),
        None,
        ColorRgb {
            red: 1.0,
            green: 0.35,
            blue: 0.05,
        },
        0.55,
        SmokeFadeMode::Darkening,
    );
    let tint = material.tint();

    assert_eq!(material.texture(), &image);
    assert_eq!(material.blend_mode(), EffectBlendMode::Darkening);
    assert!(approx(tint.red, 1.0));
    assert!(approx(tint.green, 0.35));
    assert!(approx(tint.blue, 0.05));
    assert!(approx(tint.alpha, 0.55));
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
fn minimum_screen_size_expands_billboard_using_camera_depth_and_viewport() {
    let camera = EffectCameraView {
        transform: Transform::IDENTITY,
        tan_half_fov_y: Some(0.75),
        viewport_height: Some(480.0),
    };
    let position = WorldVector::new(0.0, 0.0, -10.0);
    let size = min_screen_billboard_size(0.0, Some(0.5), position, &camera);
    let expected = 4.0 * 0.5 * 10.0 * 0.75 / 480.0;

    assert!(approx(size, expected));

    let larger = min_screen_billboard_size(2.0, Some(0.5), position, &camera);

    assert!(approx(larger, 2.0));

    let missing_projection = EffectCameraView {
        transform: Transform::IDENTITY,
        tan_half_fov_y: None,
        viewport_height: None,
    };

    assert!(approx(
        min_screen_billboard_size(0.0, Some(0.5), position, &missing_projection),
        0.0
    ));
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
        4.0 + DECAL_SURFACE_OFFSET_METRES
    ));
    assert!(approx(transformed.translation.y, 5.0));
    assert!(approx(transformed.scale.x, 0.2));
    assert!(approx(transformed.scale.y, 0.2));
}

/// Builds one perspective test camera with a known vertical FOV and viewport.
fn tracer_camera() -> EffectCameraView {
    EffectCameraView {
        transform: Transform::IDENTITY,
        tan_half_fov_y: Some(0.75),
        viewport_height: Some(480.0),
    }
}

/// Extracts tracer mesh positions and RGBA colours for assertions.
fn tracer_attributes(mesh: &bevy::mesh::Mesh) -> (Vec<[f32; 3]>, Vec<[f32; 4]>) {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("tracer positions expected");
    };
    let Some(VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("tracer colours expected");
    };

    (positions.clone(), colours.clone())
}

#[test]
fn tracer_line_mesh_uses_recovered_screen_width_gradient_and_depth_alpha() {
    let mesh = tracer_camera()
        .tracer_line_mesh(
            WorldVector::new(1.0, 0.0, -2.0),
            WorldVector::new(5.0, 1.0, -10.0),
            ColorRgb {
                red: 1.0,
                green: 0.25,
                blue: 0.0,
            },
            ColorRgb {
                red: 0.0,
                green: 0.5,
                blue: 1.0,
            },
            0.25,
            0.75,
            1.0,
        )
        .expect("tracer mesh");
    let (positions, colours) = tracer_attributes(&mesh);

    assert_eq!(positions.len(), 4);
    assert_eq!(colours.len(), 4);

    let start_width = (Vec3::from(positions[1]) - Vec3::from(positions[0])).length();
    let end_width = (Vec3::from(positions[2]) - Vec3::from(positions[3])).length();

    assert!(approx(start_width, 2.0 * 0.75 * 2.0 / 480.0));
    assert!(approx(end_width, 2.0 * 0.75 * 10.0 / 480.0));
    assert!(approx(colours[0][0], 0.75));
    assert!(approx(colours[0][1], 0.3125));
    assert!(approx(colours[0][2], 0.25));
    assert!(approx(colours[0][3], 0.25 * (1.0 - 2.0 * 0.0002)));
    assert!(approx(colours[2][0], 0.25));
    assert!(approx(colours[2][1], 0.4375));
    assert!(approx(colours[2][2], 0.75));
    assert!(approx(colours[2][3], 0.75 * (1.0 - 10.0 * 0.0002)));
    assert_eq!(colours[0], colours[1]);
    assert_eq!(colours[2], colours[3]);
}

#[test]
fn tracer_line_mesh_clips_to_recovered_near_plane_and_alpha_floor() {
    let mesh = tracer_camera()
        .tracer_line_mesh(
            WorldVector::new(-1.0, 0.0, 1.0),
            WorldVector::new(5.0, 1.0, -10.0),
            ColorRgb::WHITE,
            ColorRgb::WHITE,
            0.0,
            0.5,
            1.0,
        )
        .expect("clipped tracer mesh");
    let (positions, colours) = tracer_attributes(&mesh);
    let start_center = (Vec3::from(positions[0]) + Vec3::from(positions[1])) * 0.5;

    assert!(approx(start_center.z, -(409.6 / 4096.0)));
    assert!(approx(start_center.x, -0.4));
    assert!(approx(start_center.y, 0.1));
    assert!(approx(colours[0][3], RECOVERED_TRACER_MIN_ALPHA));
    assert!(colours[2][3] > RECOVERED_TRACER_MIN_ALPHA);
}

#[test]
fn tracer_line_mesh_drops_camera_origin_radial_segment() {
    assert!(
        tracer_camera()
            .tracer_line_mesh(
                WorldVector::ZERO,
                WorldVector::new(5.0, 1.0, -10.0),
                ColorRgb::WHITE,
                ColorRgb::WHITE,
                0.0,
                0.5,
                1.0,
            )
            .is_none()
    );
}

#[test]
fn weather_probe_uses_traceline_raw_scaling_and_not_particle_depth() {
    let rain = sample_weather(true);
    let raw = WeatherTracelineProbeRaw::from_state(&rain);
    let probe = WeatherProbeBand::from_state(&rain);

    assert!(approx(raw.start, 50.0 * 4096.0));
    assert!(approx(raw.end, 20.0 * 4096.0));
    assert!(approx(probe.above_camera, 50.0));
    assert!(approx(probe.below_camera, 20.0));

    let batch = WeatherBatch::flat(&rain, &sample_camera(), 6.0).expect("rain batch");

    assert!(approx(batch.probe.above_camera, 50.0));
    assert!(approx(batch.probe.below_camera, 20.0));

    for cell in &batch.cells {
        assert!(cell.translation.y >= -6.5 && cell.translation.y <= 6.5);
    }

    for position in &batch.positions {
        assert!(position.y >= 0.0 && position.y <= 6.5);
    }
}

#[test]
fn weather_geometry_follows_fade_camera_volume_alpha_and_snow_selection() {
    let camera = sample_camera();
    let rain = sample_weather(true);
    let snow = sample_weather(false);

    assert!(approx(rain.weather_opacity(), 0.15625));

    let rain_batch = WeatherBatch::flat(&rain, &camera, 6.0).expect("rain batch");

    assert_rain_geometry(&rain_batch, &rain);

    let snow_batch = WeatherBatch::flat(&snow, &camera, 6.0).expect("snow batch");

    assert_snow_geometry(&snow_batch, &snow, rain_batch.cells.len());
}

/// Asserts rain cell counts, buffers and line geometry for the sample camera.
fn assert_rain_geometry(rain_batch: &WeatherBatch, rain: &WeatherState) {
    let visible_cells = unique_weather_cells(&rain_batch.cells);

    assert!(!rain_batch.uses_snow_texture);
    assert!(visible_cells > 0 && visible_cells < 12 * 12);
    assert_eq!(rain_batch.slab_counts.high, visible_cells);
    assert_eq!(rain_batch.slab_counts.middle, visible_cells);
    assert_eq!(rain_batch.slab_counts.low, 0);
    assert_eq!(rain_batch.cells.len(), visible_cells * 2);
    assert!(
        rain_batch
            .cells
            .iter()
            .all(|cell| cell.particle_count > 0 && cell.particle_count <= 80)
    );
    assert_eq!(rain_batch.positions.len(), 80 * 2);
    assert!(rain_batch.indices.is_empty());
    assert!(approx(rain_batch.colours[0].w, 0.0));
    assert!(approx(rain_batch.colours[1].w, 0.15625));

    let line_length = (rain_batch.positions[0].y - rain_batch.positions[1].y).abs();
    let pitch = weather_cell_pitch();

    assert!(approx(line_length, 0.5 * rain.overlay.fade));

    for position in &rain_batch.positions {
        assert!(position.x.abs() <= pitch * 0.5 + 1.0e-4);
        assert!(position.z.abs() <= pitch * 0.5 + 1.0e-4);
        assert!(position.y >= 0.0 && position.y <= 6.5);
    }
}

/// Asserts snow cell reuse, buffers and card span for the sample camera.
fn assert_snow_geometry(snow_batch: &WeatherBatch, snow: &WeatherState, rain_cell_count: usize) {
    assert!(snow_batch.uses_snow_texture);
    assert_eq!(snow_batch.cells.len(), rain_cell_count);
    assert_eq!(snow_batch.positions.len(), 80 * 4);
    assert!(
        snow_batch
            .colours
            .iter()
            .all(|colour| approx(colour.w, 0.15625))
    );
    assert_eq!(snow_batch.uvs[0], Vec2::new(0.0, 0.0));
    assert_eq!(snow_batch.uvs[2], Vec2::new(1.0, 1.0));

    let snow_span = (snow_batch.positions[1] - snow_batch.positions[0]).length();

    assert!(approx(snow_span, 0.04 * snow.overlay.fade));
}

#[test]
fn weather_simulation_spawns_recovered_cadence_and_line_buckets() {
    let camera = sample_camera();
    let rain = sample_weather(true);
    let snow = sample_weather(false);
    let first_rain = WeatherBatch::flat(&rain, &camera, 1.0 / 30.0).expect("rain first tick");
    let first_snow = WeatherBatch::flat(&snow, &camera, 1.0 / 30.0);

    assert_eq!(first_rain.positions.len(), 6 * 2);
    assert!(first_snow.is_none());

    let bucket = first_rain
        .buckets
        .iter()
        .position(|range| range.vertex_count > 0)
        .expect("rain bucket");

    for cell in &first_rain.cells {
        assert_eq!(
            cell.bucket,
            ((cell.grid_z.rem_euclid(2) as usize) << 1) | cell.grid_x.rem_euclid(2) as usize
        );
    }

    let mesh = crate::weather_effects::weather_mesh(&first_rain, bucket, 1);

    assert_eq!(
        mesh.primitive_topology(),
        bevy::render::render_resource::PrimitiveTopology::LineList
    );
}

#[test]
fn weather_geometry_moves_with_time_and_stops_at_zero_fade() {
    let camera = sample_camera();
    let mut state = sample_weather(true);

    state.overlay.rain_alpha = 0.5;
    state.overlay.fade = 1.0;

    let start = WeatherBatch::flat(&state, &camera, 6.0).expect("start batch");
    let later = WeatherBatch::flat(&state, &camera, 6.5).expect("later batch");

    assert_ne!(start.positions, later.positions);
    assert_eq!(start.cells, later.cells);
    assert!(approx(start.colours[1].w, 0.5));

    state.overlay.fade = 0.0;

    assert!(WeatherBatch::flat(&state, &camera, 0.0).is_none());
}

#[test]
fn weather_camera_world_point_uses_camera_basis_and_metre_offsets() {
    let camera = sample_camera();
    let point = camera.world_point(10.0, 1.0, -1.0);

    assert!(approx(point.x, 2.0));
    assert!(approx(point.y, 1.0));
    assert!(approx(point.z, -7.0));

    let built = WeatherCamera::from_transform(&Transform::IDENTITY);

    assert_eq!(built.snapshot.position, Vec3::ZERO);
    assert_eq!(built.snapshot.forward, Vec3::NEG_Z);
    assert_eq!(built.snapshot.right, Vec3::X);
    assert_eq!(built.snapshot.up, Vec3::Y);
}

#[test]
fn weather_camera_requires_a_finite_perspective_projection() {
    let transform = Transform::IDENTITY;

    assert!(
        WeatherCamera::from_view(&transform, None).is_none(),
        "missing projection must fail closed"
    );
    assert!(
        WeatherCamera::from_view(
            &transform,
            Some(&Projection::Orthographic(
                OrthographicProjection::default_3d()
            ))
        )
        .is_none(),
        "orthographic projection must fail closed"
    );

    let perspective = Projection::Perspective(PerspectiveProjection {
        fov: 1.2,
        aspect_ratio: 1.5,
        ..Default::default()
    });
    let built = WeatherCamera::from_view(&transform, Some(&perspective)).expect("perspective");

    assert!(approx(built.snapshot.aspect, 1.5));
    assert!(approx(built.snapshot.tan_half_fov_y, (1.2_f32 * 0.5).tan()));
}

#[test]
fn effect_entities_keep_emission_order_across_camera_depths() {
    let camera = Transform::from_xyz(0.0, 0.0, 0.0);
    let far = Vec3::new(0.0, 0.0, -20.0);
    let near = Vec3::new(0.0, 0.0, -2.0);
    let first_bias = effect_sort_bias(&camera, far, 0);
    let second_bias = effect_sort_bias(&camera, near, 1);
    let first_key = camera_view_distance(&camera, far) + first_bias;
    let second_key = camera_view_distance(&camera, near) + second_bias;

    assert!((first_key - effect_order_key(0)).abs() < 0.05);
    assert!((second_key - effect_order_key(1)).abs() < 0.05);
    assert!(first_key < second_key);

    let world_key = camera_view_distance(&camera, far);
    let weather_bias = weather_sort_bias();
    let weather_key = camera_view_distance(&camera, near) + weather_bias;

    assert!(world_key < weather_order_key());
    assert!(weather_order_key() < effect_order_key(0));
    assert!(weather_key > world_key);
    assert!(weather_key < first_key);
}
