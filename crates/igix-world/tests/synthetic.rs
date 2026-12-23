//! Synthetic static world assembly tests over temporary data roots.

mod support;

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_world::{
    AlphaTest, BlendMode, CullMode, MaterialDrawState, PlacementKind, Rgba8, TextureAddressMode,
    TextureFilterMode, TextureSampler, WorldScene,
};

use support::{approx, approx_position};

fn load_synthetic() -> (tempfile::TempDir, WorldScene) {
    let (temp, root, mission) = support::write_default_case();
    let scene = support::scene(&root, &mission).expect("synthetic world assembles");

    (temp, scene)
}

#[test]
fn synthetic_world_assembles_transforms_meshes_textures_and_stats() {
    let (_temp, scene) = load_synthetic();

    assert_anchor_and_stats(&scene);
    assert_placements(&scene);
    assert_model_sections(&scene);
    assert_model_texture(&scene);
}

#[test]
fn synthetic_world_is_deterministic_and_exposes_provisional_markers() {
    let (_temp, first) = load_synthetic();
    let (_second_temp, root, mission) = support::write_default_case();
    let second = support::scene(&root, &mission).expect("second synthetic build");

    assert_eq!(first, second);
    assert_provisional_markers(&first);
    assert_terrain_pass_states(&first);
    assert_model_sampler_defaults();
}

/// Asserts deterministic provisional markers cover transform and terrain render capabilities.
fn assert_provisional_markers(scene: &WorldScene) {
    let markers = scene.provisional_markers();

    assert!(!markers.is_empty());
    assert!(
        markers
            .iter()
            .any(|marker| marker.capability == "render.transforms")
    );
    assert!(
        markers
            .iter()
            .any(|marker| marker.capability == "terrain.multi_pass_render")
    );
}

/// Asserts authored base, additive and lightmap terrain pass states.
fn assert_terrain_pass_states(scene: &WorldScene) {
    let states = &scene.geometry.terrain.lighting.pass_states;

    assert_eq!(states.base.blend, BlendMode::Opaque);
    assert_eq!(states.base.cull, CullMode::Back);
    assert!(states.base.depth_write);
    assert_eq!(states.additive.blend, BlendMode::Additive);
    assert_eq!(states.additive.cull, CullMode::Back);
    assert!(!states.additive.depth_write);
    assert_eq!(states.lightmap.blend, BlendMode::Multiply);
    assert_eq!(states.lightmap.cull, CullMode::Back);
    assert!(!states.lightmap.depth_write);
    assert_eq!(states.base.alpha_test, AlphaTest::Disabled);
}

/// Asserts the default opaque model sampler settings.
fn assert_model_sampler_defaults() {
    let sampler = MaterialDrawState::model_section().sampler;

    assert_eq!(sampler, TextureSampler::model());
    assert_eq!(sampler.address_u, TextureAddressMode::Repeat);
    assert_eq!(sampler.mip_filter, TextureFilterMode::Linear);
}

fn assert_anchor_and_stats(scene: &WorldScene) {
    let stats = scene.presentation.stats;

    assert_origin_and_spawn(scene);
    assert_eq!(stats.world_core.building_count, 2);
    assert_eq!(stats.world_core.rigid_object_count, 1);
    assert_eq!(stats.world_core.door_count, 1);
    assert_eq!(stats.world_static.static_placement_count, 4);
    assert_eq!(stats.world_core.human_player_count, 1);
    assert_eq!(stats.world_loaded.loaded_model_count, 1);
    assert_eq!(stats.world_loaded.loaded_texture_count, 1);
    assert_eq!(stats.world_loaded.loaded_mesh_section_count, 2);
    assert_eq!(stats.world_core.raw_task_count, 0);
    assert_eq!(stats.world_core.warning_count, 0);
    assert_eq!(stats.world_core.error_count, 0);
    assert_eq!(scene.geometry.models.len(), 1);
    assert_eq!(scene.geometry.placements.len(), 4);
    assert_eq!(scene.geometry.model_textures.len(), 1);
}

/// Asserts scene raw/engine origins and spawn transform fields.
fn assert_origin_and_spawn(scene: &WorldScene) {
    assert_eq!(
        scene.geometry.origin_raw,
        RawPosition {
            x: 4096.0,
            y: -8192.0,
            z: 12288.0,
        }
    );
    assert_eq!(
        scene.geometry.origin_engine,
        EnginePosition {
            x: 1.0,
            y: 3.0,
            z: 2.0,
        }
    );
    assert_eq!(scene.geometry.spawn.model, "prop");
    assert_eq!(scene.geometry.spawn.team, 1);
    assert_eq!(
        scene.geometry.spawn.render_position,
        RenderPosition {
            x: 0.0,
            y: igix_core::HUMAN_STANDING_TARGET_HEIGHT as f32,
            z: 0.0,
        }
    );
    assert!(
        (scene.geometry.spawn.feet_position().y + igix_core::HUMAN_BODY_ORIGIN_HEIGHT as f32).abs()
            < 1.0e-6
    );
    assert!(approx(
        scene.geometry.spawn.camera_yaw,
        0.5 + std::f32::consts::PI
    ));
    assert_eq!(scene.geometry.spawn.camera_pitch, 0.0);
    assert_eq!(
        scene.spawn_transform().translation,
        scene.geometry.spawn.render_position
    );
}

fn assert_placements(scene: &WorldScene) {
    let order: Vec<usize> = scene
        .geometry
        .placements
        .iter()
        .map(|p| p.raw_task_index)
        .collect();

    assert_eq!(order, vec![0, 1, 2, 3]);
    assert_eq!(scene.geometry.placements[0].kind, PlacementKind::Building);
    assert_eq!(
        scene.geometry.placements[1].kind,
        PlacementKind::RigidObject
    );
    assert_eq!(scene.geometry.placements[2].kind, PlacementKind::Door);
    assert_eq!(scene.geometry.placements[3].kind, PlacementKind::Building);
    assert!(approx_position(
        scene.geometry.placements[0].transform.translation,
        (2.0, 0.5, -1.0)
    ));
    assert!(approx_position(
        scene.geometry.placements[1].transform.translation,
        (-1.0, 0.0, 0.0)
    ));
    assert!(approx_position(
        scene.geometry.placements[2].transform.translation,
        (0.0, 0.0, -2.0)
    ));
    assert!(approx_position(
        scene.geometry.placements[3].transform.translation,
        (1.0, 1.0, 0.0)
    ));
    assert_eq!(scene.geometry.placements[0].mesh_index, 0);
    assert_eq!(scene.geometry.placements[1].mesh_index, 0);
    assert_placement_transform_and_bounds(scene);
}

/// Asserts source position, transformed point, local radius and bounds.
fn assert_placement_transform_and_bounds(scene: &WorldScene) {
    assert_eq!(
        scene.geometry.placements[0].source_position,
        RawPosition {
            x: 12288.0,
            y: -4096.0,
            z: 14336.0,
        }
    );

    let transformed = scene.geometry.placements[0]
        .transform
        .transform_point(RenderPosition {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        });

    assert!(approx_position(transformed, (2.0, 0.5, -2.0)));
    assert_eq!(
        scene.geometry.placements[0].local_radius,
        scene.geometry.models[0].bounding_radius
    );
    assert!(
        scene
            .geometry
            .placements
            .iter()
            .all(|placement| { placement.baked_vertex_colours.is_some() })
    );
    assert!(
        scene.geometry.placements[0].render_bounds.min.x
            <= scene.geometry.models[0].bounds.expect("bounds").min.x + 10.0
    );
}

fn assert_model_sections(scene: &WorldScene) {
    let model = &scene.geometry.models[0];

    assert_eq!(model.model_name, "prop");
    assert_eq!(model.sections.len(), 2);
    assert!(model.bounding_radius > 0.0);
    assert!(model.bounds.is_some());

    let textured = &model.sections[0];

    assert_eq!(textured.texture_slot, Some(0));
    assert_eq!(textured.texture_name.as_deref(), Some("tex_a"));
    assert_eq!(textured.texture_index, Some(0));
    assert_eq!(textured.raw_header[0], 0xaa);
    assert_eq!(textured.raw_header.len(), 0x1c);
    assert_eq!(textured.draw_state, MaterialDrawState::model_section());
    assert_eq!(textured.vertices.len(), 3);
    assert_eq!(textured.indices, vec![0, 1, 2]);
    assert!(approx_position(
        textured.vertices[0].position,
        (1.0, 0.0, 0.0)
    ));
    assert!(approx(textured.vertices[0].normal.y, 1.0));
    assert!(approx(textured.vertices[0].uv.u, 0.0));
    assert_eq!(textured.vertices[0].secondary_uv, None);
    assert_eq!(textured.vertices[0].colour, Rgba8::opaque(255, 255, 255));

    let untextured = &model.sections[1];

    assert_eq!(untextured.texture_slot, None);
    assert_eq!(untextured.texture_name, None);
    assert_eq!(untextured.texture_index, None);
    assert!(approx_position(
        untextured.vertices[0].position,
        (0.0, 0.0, -1.0)
    ));
    assert!(approx(untextured.vertices[0].normal.x, 1.0));
}

fn assert_model_texture(scene: &WorldScene) {
    let texture = &scene.geometry.model_textures[0];

    assert_eq!(texture.name, "tex_a");
    assert_eq!((texture.width, texture.height), (2, 2));
    assert_eq!(texture.pixels.len(), 4);
    assert!(!texture.has_alpha);
    assert_eq!(texture.sampler, TextureSampler::model());
    assert_eq!(texture.pixels[0], Rgba8::opaque(255, 0, 0));
}
