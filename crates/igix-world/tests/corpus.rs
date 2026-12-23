//! Opt-in retail corpus tests for static world assembly.

mod corpus_cases;
mod support;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::MissionData;
use igix_test_support::corpus_root;
use igix_world::{PlacementKind, TerrainPass, WorldScene};

use support::corpus_checks::lighting::verify_lighting;
use support::corpus_checks::spawn::verify_spawn_and_sky;
use support::corpus_checks::terrain::{verify_camera_morph_vertices, verify_terrain};
use support::corpus_checks::{verify_level3_interior_lightmaps, verify_models};

fn level1_data() -> (DataRoot, MissionData) {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");
    let mission = MissionPath::parse("location0/level1").expect("valid mission path");
    let data = MissionData::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level1 mission extraction");

    (root, data)
}

fn world_scene(level_path: &str) -> WorldScene {
    support::world_scene(level_path)
}

fn level1_world_scene() -> WorldScene {
    world_scene("location0/level1")
}

fn level3_world_scene() -> WorldScene {
    world_scene("location0/level3")
}

/// Asserts measured level1 placement, terrain and texture counts.
fn assert_level1_world_counts(scene: &WorldScene) {
    let stats = scene.presentation.stats;

    assert_eq!(stats.world_core.raw_task_count, 1_360);
    assert_eq!(stats.world_core.building_count, 26);
    assert_eq!(stats.world_core.rigid_object_count, 380);
    assert_eq!(stats.world_core.door_count, 23);
    assert_eq!(stats.world_static.static_placement_count, 429);
    assert_eq!(stats.world_static.static_object_count, 466);
    assert_eq!(stats.world_core.spline_segment_count, 19);
    assert_eq!(stats.world_core.wire_count, 3);
    assert_eq!(stats.world_core.human_player_count, 1);
    assert_eq!(stats.world_terrain.terrain_cell_count, 11_022);
    assert_eq!(stats.world_terrain.terrain_leaf_count, 2_160);
    assert_eq!(stats.world_terrain.terrain_geometry_block_count, 5_005);
    assert_eq!(stats.world_terrain.terrain_triangle_count, 55_224);
    assert_eq!(stats.world_terrain.terrain_vertex_count, 61_940);
    assert_eq!(stats.world_terrain.terrain_group_b_vertex_count, 38_399);
    assert_eq!(stats.world_terrain.terrain_material_count, 6);
    assert_eq!(stats.world_terrain.terrain_tile_map_count, 8);
    assert_eq!(stats.world_terrain.terrain_texture_count, 18);
    assert_eq!(stats.world_terrain.terrain_modifier_count, 9);
    assert_eq!(stats.terrain_summary.terrain_height_map_count, 3);
    assert_eq!(stats.terrain_summary.terrain_lightmap_count, 268);
    assert_eq!(stats.world_core.lightmap_texture_count, 268);
    assert_eq!(stats.world_core.object_lightmap_texture_count, 533);
    assert_eq!(scene.geometry.object_lightmap_textures.len(), 533);
    assert_eq!(stats.world_sky.sky_layer_count, 2);
    assert!(stats.world_loaded.loaded_model_count > 0);
    assert!(stats.world_loaded.loaded_texture_count > 0);
    assert!(stats.world_loaded.loaded_mesh_section_count > 0);
    assert!(stats.world_terrain.terrain_mesh_group_count > 0);
    assert!(stats.world_terrain.terrain_mesh_triangle_count > 0);
    assert_eq!(
        stats.world_core.warning_count + stats.world_core.error_count,
        0
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_static_world_assembles_expected_invariants() {
    let scene = level1_world_scene();
    let stats = scene.presentation.stats;

    assert_level1_world_counts(&scene);
    assert_eq!(
        scene.geometry.models.len(),
        stats.world_loaded.loaded_model_count
    );
    assert_eq!(scene.geometry.placements.len(), 943);
    assert!(
        scene
            .geometry
            .terrain
            .geometry
            .mesh_groups
            .iter()
            .any(|group| group.lightmap.is_some())
    );
    assert_eq!(scene.presentation.lighting.terrain_palette.len(), 256);
    assert_eq!(scene.presentation.sky.dome_environment.dome_stops.len(), 6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_world_consumes_loaded_lod_settings_and_chains() {
    let scene = level1_world_scene();
    let lod = &scene.presentation.lod;

    assert!((lod.scales.spline.first_switch - 1.0).abs() < 1.0e-6);
    assert!((lod.scales.rigid.first_switch - 1.3).abs() < 1.0e-6);
    assert!((lod.scales.bone.first_switch - 1.3).abs() < 1.0e-6);
    assert!((lod.scales.spline.cutoff - 49.0).abs() < 1.0e-6);
    assert!((lod.scales.rigid.cutoff - 49.0).abs() < 1.0e-6);
    assert!((lod.scales.bone.cutoff - 32.0).abs() < 1.0e-6);
    assert!((lod.scales.radius_influence - 0.25).abs() < 1.0e-6);
    assert!((lod.scales.ideal_radius - 15.0).abs() < 1.0e-6);

    let multi_level = lod
        .entries
        .values()
        .filter(|entry| entry.levels.len() > 1)
        .count();

    assert!(multi_level > 0);
    assert!(
        scene
            .geometry
            .placements
            .iter()
            .any(|placement| lod.has_multiple_levels(&placement.model_name))
    );

    let character = lod.entry("000_01_1").expect("soldier LOD chain");

    assert!(character.levels.len() > 1);
    assert!(scene.geometry.placements.iter().any(|placement| {
        placement.kind == PlacementKind::SplineSegment
            && lod
                .generated_mesh_levels(placement.raw_task_index)
                .is_some_and(|levels| levels.len() > 1)
    }));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_scene_matches_typed_mission_records_and_is_deterministic() {
    let (root, data) = level1_data();
    let scene = support::scene(&root, &data).expect("level1 scene from typed mission");
    let repeated = support::scene(&root, &data).expect("repeated level1 scene");

    assert_eq!(scene, repeated);
    verify_spawn_and_sky(&scene, &data);
    verify_lighting(&scene, &data);
    verify_models(&scene, &data);
    verify_terrain(&scene);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn location0_all_levels_load_static_worlds() {
    let root = DataRoot::open(corpus_root()).expect("valid retail data root");

    for level in 1..=14 {
        let path = format!("location0/level{level}");
        let mission = MissionPath::parse(&path).expect("valid mission path");
        let scene = support::scene_from_path(&root, &mission)
            .unwrap_or_else(|error| panic!("{path} should load: {error}"));

        if level == 14 {
            assert!(scene.geometry.terrain.geometry.mesh_groups.is_empty());
            assert!(!scene.geometry.terrain_source.has_terrain());
        } else {
            assert!(!scene.geometry.terrain.geometry.mesh_groups.is_empty());
        }
    }
}
