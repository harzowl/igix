//! Opt-in retail model and terrain collision assembly checks.

mod support;

use igix_core::RenderPosition;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_collision_meshes_and_terrain_collider_cover_spawn() {
    let scene = support::world_scene("location0/level1");
    let parts: usize = scene
        .geometry
        .models
        .iter()
        .map(|model| model.collision_parts.len())
        .sum();
    let triangles: usize = scene
        .geometry
        .models
        .iter()
        .flat_map(|model| &model.collision_parts)
        .map(|part| part.triangles.len())
        .sum();
    let collider = scene
        .geometry
        .terrain_source
        .collision_collider()
        .expect("terrain collision collider");
    let hit = collider
        .segment_hit(
            RenderPosition {
                x: 0.0,
                y: 10.0,
                z: 0.0,
            },
            RenderPosition {
                x: 0.0,
                y: -100.0,
                z: 0.0,
            },
            false,
        )
        .expect("terrain under spawn");

    let spline_parts = spline_collision_parts(&scene);

    assert_eq!(parts, 286);
    assert_eq!(triangles, 33_364);
    assert_eq!(spline_parts, 30);
    assert!(!collider.is_empty());
    assert!((hit.point.y + 2.084_635_5).abs() < 0.01);
    assert!((scene.geometry.spawn.feet_position().y - hit.point.y).abs() < 0.01);
    assert!(hit.distance > 11.0 && hit.distance < 13.0);
    assert!(loaded_material_ids(&scene).contains(&hit.material));
}

/// Counts collision parts carried by generated spline segment meshes.
fn spline_collision_parts(scene: &igix_world::WorldScene) -> usize {
    scene
        .geometry
        .placements
        .iter()
        .filter(|placement| placement.kind == igix_world::PlacementKind::SplineSegment)
        .map(|placement| {
            scene.geometry.models[placement.mesh_index]
                .collision_parts
                .len()
        })
        .sum()
}

/// Collects validated terrain material ids from loaded material rows.
fn loaded_material_ids(scene: &igix_world::WorldScene) -> Vec<i16> {
    scene
        .geometry
        .terrain
        .geometry
        .materials
        .iter()
        .filter_map(|material| i16::try_from(material.stored_field).ok())
        .collect()
}
