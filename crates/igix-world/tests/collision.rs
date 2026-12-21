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

    assert_eq!(parts, 252);
    assert_eq!(triangles, 29_444);
    assert!(!collider.is_empty());
    assert!((hit.point.y + 2.084_635_5).abs() < 0.01);
    assert!((scene.geometry.spawn.feet_position().y - hit.point.y).abs() < 0.01);
    assert!(hit.distance > 11.0 && hit.distance < 13.0);
}
