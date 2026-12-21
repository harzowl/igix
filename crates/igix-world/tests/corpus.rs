//! Opt-in retail corpus tests for static world assembly.

mod support;

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_mission::MissionData;
use igix_test_support::corpus_root;
use igix_world::{PlacementKind, TerrainPass, WorldScene};

use support::corpus_checks::{
    verify_camera_morph_vertices, verify_level3_interior_lightmaps, verify_lighting, verify_models,
    verify_spawn_and_sky, verify_terrain,
};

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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_static_world_assembles_expected_invariants() {
    let scene = level1_world_scene();
    let stats = scene.stats;

    assert_eq!(stats.raw_task_count, 1_360);
    assert_eq!(stats.building_count, 26);
    assert_eq!(stats.rigid_object_count, 380);
    assert_eq!(stats.door_count, 23);
    assert_eq!(stats.static_placement_count, 429);
    assert_eq!(stats.static_object_count, 466);
    assert_eq!(stats.spline_segment_count, 19);
    assert_eq!(stats.wire_count, 3);
    assert_eq!(stats.human_player_count, 1);
    assert_eq!(stats.terrain_cell_count, 11_022);
    assert_eq!(stats.terrain_leaf_count, 2_160);
    assert_eq!(stats.terrain_geometry_block_count, 5_005);
    assert_eq!(stats.terrain_triangle_count, 55_224);
    assert_eq!(stats.terrain_vertex_count, 61_940);
    assert_eq!(stats.terrain_group_b_vertex_count, 38_399);
    assert_eq!(stats.terrain_material_count, 6);
    assert_eq!(stats.terrain_tile_map_count, 8);
    assert_eq!(stats.terrain_texture_count, 18);
    assert_eq!(stats.terrain_modifier_count, 9);
    assert_eq!(stats.terrain_height_map_count, 3);
    assert_eq!(stats.terrain_lightmap_count, 268);
    assert_eq!(stats.lightmap_texture_count, 268);
    assert_eq!(stats.object_lightmap_texture_count, 533);
    assert_eq!(scene.object_lightmap_textures.len(), 533);
    assert_eq!(stats.sky_layer_count, 2);
    assert!(stats.loaded_model_count > 0);
    assert!(stats.loaded_texture_count > 0);
    assert!(stats.loaded_mesh_section_count > 0);
    assert!(stats.terrain_mesh_group_count > 0);
    assert!(stats.terrain_mesh_triangle_count > 0);
    assert_eq!(stats.warning_count + stats.error_count, 0);
    assert_eq!(scene.models.len(), stats.loaded_model_count);
    assert_eq!(scene.placements.len(), 943);
    assert!(
        scene
            .terrain
            .mesh_groups
            .iter()
            .any(|group| group.lightmap.is_some())
    );
    assert_eq!(scene.lighting.terrain_palette.len(), 256);
    assert_eq!(scene.sky.dome_stops.len(), 6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_terrain_lod_cut_covers_mission_region() {
    let scene = level1_world_scene();
    let groups = &scene.terrain.mesh_groups;

    assert!(groups.len() > scene.stats.terrain_leaf_count);
    assert!(groups.iter().all(|group| {
        group.bounds.min.x.is_finite()
            && group.bounds.max.x.is_finite()
            && group.bounds.min.z.is_finite()
            && group.bounds.max.z.is_finite()
    }));

    for placement in &scene.placements {
        let center = placement.transform.translation;

        assert!(
            groups.iter().any(|group| {
                group.bounds.min.x <= center.x
                    && group.bounds.max.x >= center.x
                    && group.bounds.min.z <= center.z
                    && group.bounds.max.z >= center.z
            }),
            "placement {} at ({}, {}, {}) lacks terrain coverage",
            placement.model_name,
            center.x,
            center.y,
            center.z
        );
    }

    let near_detail: Vec<u8> = groups
        .iter()
        .filter(|group| group.cell_primary)
        .map(|group| group.level)
        .collect();

    assert_eq!(near_detail.iter().copied().max(), Some(16));
    assert!(near_detail.iter().any(|level| *level < 16));
    assert!(groups.iter().any(|group| {
        group.level == 16
            && group.vertices.iter().any(|vertex| {
                let position = vertex.position;

                position.x * position.x + position.y * position.y + position.z * position.z < 100.0
            })
    }));
    assert!(groups.iter().any(|group| group.pass == TerrainPass::Base));
    assert!(
        groups
            .iter()
            .any(|group| group.pass == TerrainPass::Additive)
    );
    assert!(groups.iter().any(|group| group.lightmap.is_some()));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_terrain_lod_cut_follows_camera_and_crossfades() {
    let scene = level1_world_scene();
    let spawn_cut = &scene.terrain.mesh_groups;
    let east = scene
        .terrain_source
        .build_cut(
            igix_core::RenderPosition {
                x: 200.0,
                y: 0.0,
                z: 0.0,
            },
            igix_world::TERRAIN_LOD_GRID_SIZE,
        )
        .expect("east cut");
    assert_ne!(east, *spawn_cut);
    assert!(east.iter().any(|group| group.level == 16));
    assert!(east.iter().any(|group| group.level < 16));
    verify_camera_morph_vertices(&east);
    assert!(
        spawn_cut
            .iter()
            .filter(|group| group.cell_primary)
            .map(|group| (group.cell_index, group.level))
            .ne(east
                .iter()
                .filter(|group| group.cell_primary)
                .map(|group| (group.cell_index, group.level)))
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_terrain_discards_cut_underground_access_holes() {
    let scene = level3_world_scene();

    assert_eq!(scene.terrain.discards.len(), 14);
    assert_eq!(
        scene
            .terrain
            .discards
            .iter()
            .filter(|discard| discard.level == 15)
            .count(),
        13
    );
    assert_eq!(
        scene
            .terrain
            .discards
            .iter()
            .filter(|discard| discard.level == 14)
            .count(),
        1
    );
    assert_eq!(scene.terrain.discards[12].task_index, 12);
    assert!((scene.terrain.discards[12].origin_raw.x - 23_461_888.0).abs() < 1.0);

    let origin = scene.origin_raw;

    for group in &scene.terrain.mesh_groups {
        for vertex in &group.vertices {
            let raw_x = origin.x + f64::from(vertex.position.x) * 4096.0;
            let raw_y = origin.y - f64::from(vertex.position.z) * 4096.0;

            for discard in &scene.terrain.discards {
                let half = (1_u64 << (30 - u32::from(discard.level))) as f64;
                let min_x = discard.origin_raw.x;
                let max_x = min_x + half * 2.0;
                let min_y = discard.origin_raw.y;
                let max_y = min_y + half * 2.0;
                let inside = raw_x > min_x + 4.0
                    && raw_x < max_x - 4.0
                    && raw_y > min_y + 4.0
                    && raw_y < max_y - 4.0;

                assert!(
                    !inside,
                    "terrain vertex ({raw_x}, {raw_y}) lies inside discard task {}",
                    discard.task_index
                );
            }
        }
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level11_high_camera_keeps_coarse_cells_over_discards() {
    let scene = world_scene("location0/level11");
    let camera = igix_core::RenderPosition {
        x: -100.0,
        y: 100.0,
        z: -50.0,
    };
    let cut = scene
        .terrain_source
        .build_cut(camera, igix_world::TERRAIN_LOD_GRID_SIZE)
        .expect("high camera cut");
    let origin = scene.origin_raw;

    assert!(!scene.terrain.discards.is_empty());

    for discard in &scene.terrain.discards {
        let center_x = ((discard.center_raw.x - origin.x) / 4096.0) as f32;
        let center_z = (-(discard.center_raw.y - origin.y) / 4096.0) as f32;
        let covered = cut
            .iter()
            .filter(|group| group.pass == TerrainPass::Base && group.cell_primary)
            .any(|group| {
                group.bounds.min.x <= center_x
                    && group.bounds.max.x >= center_x
                    && group.bounds.min.z <= center_z
                    && group.bounds.max.z >= center_z
            });

        assert!(
            covered,
            "high cut split discard task {} into mixed-level cells",
            discard.task_index
        );
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level2_static_world_assembles_without_optional_height_grid() {
    let scene = world_scene("location0/level2");

    assert!(scene.terrain.height_maps.is_empty());
    assert_eq!(scene.stats.terrain_height_map_count, 0);
    assert_eq!(scene.stats.warning_count + scene.stats.error_count, 0);

    let added: Vec<_> = scene
        .placements
        .iter()
        .filter(|placement| {
            matches!(
                placement.kind,
                PlacementKind::GenericTba | PlacementKind::GenericPickup
            )
        })
        .collect();

    assert_eq!(added.len(), 4);
    assert!(added.iter().all(|placement| {
        placement.lightmap.is_none() && placement.baked_vertex_colours.is_some()
    }));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_renders_additional_static_model_families_with_baked_lighting() {
    let scene = level3_world_scene();
    let count = |kind| {
        scene
            .placements
            .iter()
            .filter(|placement| placement.kind == kind)
            .count()
    };

    assert_eq!(
        (
            count(PlacementKind::Elevator),
            count(PlacementKind::Generator),
            count(PlacementKind::RotatingObject),
        ),
        (2, 2, 1)
    );
    assert_eq!(count(PlacementKind::AlarmControl), 0);

    let generator = scene
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 1219)
        .expect("level3 generator placement");
    let binding = generator.lightmap.as_ref().expect("generator lightmap");

    assert_eq!(generator.kind, PlacementKind::Generator);
    assert_eq!(generator.model_name, "201_01_1");
    assert_eq!(binding.logical_name, "obj00018");
    assert_eq!(binding.ref_index, 93);

    for placement in scene.placements.iter().filter(|placement| {
        matches!(
            placement.kind,
            PlacementKind::Elevator | PlacementKind::Generator | PlacementKind::RotatingObject
        )
    }) {
        assert!(
            placement.lightmap.is_some() || placement.baked_vertex_colours.is_some(),
            "{} lacks baked lighting",
            placement.model_name
        );
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_interior_buildings_bind_multi_model_lightmap_sets() {
    let scene = level3_world_scene();

    verify_level3_interior_lightmaps(&scene);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level9_lightmap_refs_skip_models_without_ltmp_pages() {
    let scene = world_scene("location0/level9");

    for (task, model) in [
        (721_usize, "419_01_1"),
        (723, "419_01_1"),
        (713, "300_01_1"),
        (718, "611_01_1"),
    ] {
        let placement = scene
            .placements
            .iter()
            .find(|placement| placement.raw_task_index == task && placement.model_name == model)
            .expect("level9 placement");

        assert!(
            placement.lightmap.is_some(),
            "task {task} model {model} lacks object lightmap binding"
        );
    }

    let cabinet = scene
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 718 && placement.model_name == "611_01_1")
        .expect("level9 cabinet");
    let binding = cabinet.lightmap.as_ref().expect("cabinet lightmap");

    assert_eq!(binding.logical_name, "obj00023");
    assert_eq!(binding.ref_index, 32);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level9_rockets_align_lengthwise_along_their_racks() {
    let scene = world_scene("location0/level9");
    let rockets: Vec<_> = scene
        .placements
        .iter()
        .filter(|placement| {
            (659..=663).contains(&placement.raw_task_index) && placement.model_name == "615_01_1"
        })
        .collect();

    assert_eq!(rockets.len(), 3);

    for rocket in rockets {
        let bounds = rocket.render_bounds;
        let width_x = bounds.max.x - bounds.min.x;
        let length_z = bounds.max.z - bounds.min.z;

        assert!(
            length_z > width_x * 5.0,
            "rocket {} is not aligned along the rack length: x={width_x} z={length_z}",
            rocket.raw_task_index
        );
    }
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
            assert!(scene.terrain.mesh_groups.is_empty());
            assert!(!scene.terrain_source.has_terrain());
        } else {
            assert!(!scene.terrain.mesh_groups.is_empty());
        }
    }
}
