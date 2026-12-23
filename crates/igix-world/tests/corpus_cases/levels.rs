//! Per-level static world corpus test cases.

use super::super::*;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level2_static_world_assembles_without_optional_height_grid() {
    let scene = world_scene("location0/level2");

    assert!(scene.geometry.terrain.geometry.height_maps.is_empty());
    assert_eq!(
        scene
            .presentation
            .stats
            .terrain_summary
            .terrain_height_map_count,
        0
    );
    assert_eq!(
        scene.presentation.stats.world_core.warning_count
            + scene.presentation.stats.world_core.error_count,
        0
    );

    let added: Vec<_> = scene
        .geometry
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
        placement.lightmap.is_none() && placement.shading.baked_vertex_colours.is_some()
    }));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level3_renders_additional_static_model_families_with_baked_lighting() {
    let scene = level3_world_scene();
    let count = |kind| {
        scene
            .geometry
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
        .geometry
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 1219)
        .expect("level3 generator placement");
    let binding = generator.lightmap.as_ref().expect("generator lightmap");

    assert_eq!(generator.kind, PlacementKind::Generator);
    assert_eq!(generator.model_name, "201_01_1");
    assert_eq!(binding.logical_name, "obj00018");
    assert_eq!(binding.ref_index, 93);

    for placement in scene.geometry.placements.iter().filter(|placement| {
        matches!(
            placement.kind,
            PlacementKind::Elevator | PlacementKind::Generator | PlacementKind::RotatingObject
        )
    }) {
        assert!(
            placement.lightmap.is_some() || placement.shading.baked_vertex_colours.is_some(),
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
            .geometry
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
        .geometry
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
        .geometry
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
