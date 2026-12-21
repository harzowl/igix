//! Terrain LOD and discard corpus test cases.

use super::super::*;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_terrain_lod_cut_covers_mission_region() {
    let scene = level1_world_scene();
    let groups = &scene.geometry.terrain.geometry.mesh_groups;

    assert!(groups.len() > scene.presentation.stats.world_terrain.terrain_leaf_count);
    assert!(groups.iter().all(|group| {
        group.bounds.min.x.is_finite()
            && group.bounds.max.x.is_finite()
            && group.bounds.min.z.is_finite()
            && group.bounds.max.z.is_finite()
    }));

    assert_placements_have_terrain_coverage(&scene, groups);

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
    let spawn_cut = &scene.geometry.terrain.geometry.mesh_groups;
    let east = scene
        .geometry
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

    assert_eq!(scene.geometry.terrain.geometry.discards.len(), 14);
    assert_eq!(
        scene
            .geometry
            .terrain
            .geometry
            .discards
            .iter()
            .filter(|discard| discard.level == 15)
            .count(),
        13
    );
    assert_eq!(
        scene
            .geometry
            .terrain
            .geometry
            .discards
            .iter()
            .filter(|discard| discard.level == 14)
            .count(),
        1
    );
    assert_eq!(scene.geometry.terrain.geometry.discards[12].task_index, 12);
    assert!((scene.geometry.terrain.geometry.discards[12].origin_raw.x - 23_461_888.0).abs() < 1.0);

    assert_no_vertices_inside_discards(&scene);
}

/// Asserts no emitted terrain vertex lies inside any authored discard square.
fn assert_no_vertices_inside_discards(scene: &WorldScene) {
    let origin = scene.geometry.origin_raw;

    for group in &scene.geometry.terrain.geometry.mesh_groups {
        for vertex in &group.vertices {
            let raw_x = origin.x + f64::from(vertex.position.x) * 4096.0;
            let raw_y = origin.y - f64::from(vertex.position.z) * 4096.0;

            for discard in &scene.geometry.terrain.geometry.discards {
                assert!(!vertex_in_discard(raw_x, raw_y, discard));
            }
        }
    }
}

/// Reports whether one raw terrain coordinate falls inside a discard square.
fn vertex_in_discard(
    raw_x: f64,
    raw_y: f64,
    discard: &igix_world::TerrainDiscardPlacement,
) -> bool {
    let half = (1_u64 << (30 - u32::from(discard.level))) as f64;
    let min_x = discard.origin_raw.x;
    let max_x = min_x + half * 2.0;
    let min_y = discard.origin_raw.y;
    let max_y = min_y + half * 2.0;

    raw_x > min_x + 4.0 && raw_x < max_x - 4.0 && raw_y > min_y + 4.0 && raw_y < max_y - 4.0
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
        .geometry
        .terrain_source
        .build_cut(camera, igix_world::TERRAIN_LOD_GRID_SIZE)
        .expect("high camera cut");
    let origin = scene.geometry.origin_raw;

    assert!(!scene.geometry.terrain.geometry.discards.is_empty());

    for discard in &scene.geometry.terrain.geometry.discards {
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

/// Asserts every static placement center lies inside one terrain mesh group.
fn assert_placements_have_terrain_coverage(
    scene: &WorldScene,
    groups: &[igix_world::TerrainMeshGroup],
) {
    for placement in &scene.geometry.placements {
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
}
