//! Triangle collision world, retail sweep and terrain-ground tests.

use super::fixtures::player_at;
use super::player::{forward_input, general, locomotion};
use crate::player::{CollisionBox, CollisionTriangle, CollisionWorld, WorldVector};

fn floor_world() -> CollisionWorld {
    CollisionWorld::from_boxes(&[CollisionBox {
        min: WorldVector::new(-20.0, -1.0, -20.0),
        max: WorldVector::horizontal(20.0, 20.0),
    }])
}

fn vertical_wall(x: f64, z_min: f64, z_max: f64) -> Vec<CollisionTriangle> {
    let low_a = WorldVector::horizontal(x, z_min);
    let high_a = WorldVector::new(x, 3.0, z_min);
    let high_b = WorldVector::new(x, 3.0, z_max);
    let low_b = WorldVector::horizontal(x, z_max);

    vec![
        CollisionTriangle::new(low_a, high_a, high_b),
        CollisionTriangle::new(low_a, high_b, low_b),
    ]
}

#[test]
fn collision_world_uses_triangle_gap_instead_of_bounding_box() {
    let mut world = floor_world();
    let mut walls = vertical_wall(1.0, -3.0, -0.6);

    walls.extend(vertical_wall(1.0, 0.6, 3.0));
    world.add_triangles(walls);

    let mut through_gap = player_at(WorldVector::ZERO, 90.0);

    for _ in 0..60 {
        through_gap.step(&forward_input(), &general(), &locomotion(), &[], &world);
    }

    assert!(through_gap.position().x > 2.0);

    let mut blocked = player_at(WorldVector::horizontal(0.0, 1.0), 90.0);

    for _ in 0..60 {
        blocked.step(&forward_input(), &general(), &locomotion(), &[], &world);
    }

    assert!(blocked.position().x < 1.0);
}

#[test]
fn sweep_slides_along_wall_at_retail_skin_distance() {
    let mut world = floor_world();
    let wall = vertical_wall(1.0, -10.0, 10.0);

    world.add_triangles(wall);

    let mut player = player_at(WorldVector::ZERO, 45.0);

    for _ in 0..30 {
        player.step(&forward_input(), &general(), &locomotion(), &[], &world);
    }

    assert!(player.position().x < 1.0);
    assert!(player.position().x > 0.95);
    assert!(player.position().z > 1.5);
}

#[test]
fn ground_probe_follows_sloped_terrain_triangles() {
    let low_left = WorldVector::new(-5.0, -1.0, -5.0);
    let low_right = WorldVector::new(-5.0, -1.0, 5.0);
    let high_right = WorldVector::new(5.0, 1.0, 5.0);
    let high_left = WorldVector::new(5.0, 1.0, -5.0);
    let world = CollisionWorld::from_triangles(vec![
        CollisionTriangle::new(low_left, low_right, high_right),
        CollisionTriangle::new(low_left, high_right, high_left),
    ]);
    let mut player = player_at(WorldVector::ZERO, 90.0);

    for _ in 0..30 {
        player.step(&forward_input(), &general(), &locomotion(), &[], &world);
    }

    let position = player.position();

    assert!(position.x > 2.0);
    assert!((position.y - position.x * 0.2).abs() < 0.05);
}

#[test]
fn segment_blocked_reports_any_static_hit() {
    let world = floor_world();

    assert!(world.segment_blocked(WorldVector::vertical(-0.5), WorldVector::vertical(-2.0)));
    assert!(!world.segment_blocked(WorldVector::vertical(1.0), WorldVector::vertical(2.0)));
}

/// Builds a vertical barrier at one world Z with an explicit material index.
fn z_barrier(z: f64, material: i16) -> CollisionTriangle {
    CollisionTriangle {
        first: WorldVector::new(-3.0, 0.0, z),
        second: WorldVector::new(3.0, 0.0, z),
        third: WorldVector::new(3.0, 3.0, z),
        material,
    }
}

#[test]
fn camera_sweep_skips_loaded_pass_through_materials() {
    let start = WorldVector::new(0.0, 1.0, 0.0);
    let end = WorldVector::new(0.0, 1.0, -3.0);
    let mut world = CollisionWorld::from_triangles(vec![z_barrier(-1.0, 5)]);

    let solid = world.segment_camera_hit(start, end).expect("solid hit");

    assert_eq!(solid.material, 5);
    assert!((solid.distance - 1.0).abs() < 1e-5);
    world.set_camera_pass_through_material(5, true);
    assert!(world.segment_camera_hit(start, end).is_none());

    let mut layered = CollisionWorld::from_triangles(vec![z_barrier(-1.0, 5), z_barrier(-2.0, 9)]);

    layered.set_camera_pass_through_material(5, true);

    let hit = layered
        .segment_camera_hit(start, end)
        .expect("solid second wall");

    assert_eq!(hit.material, 9);
    assert!((hit.distance - 2.0).abs() < 1e-5);
}

#[test]
fn camera_orbit_ignores_pass_through_material_occluders() {
    let eye = WorldVector::vertical(1.0);
    let direction = WorldVector::horizontal(0.0, 1.0);
    let solid_world = CollisionWorld::from_triangles(vec![z_barrier(-1.0, 5)]);
    let mut clear_world = CollisionWorld::from_triangles(vec![z_barrier(-1.0, 5)]);

    clear_world.set_camera_pass_through_material(5, true);

    let solid_distance = eye.orbit_distance(direction, &solid_world, 2.0);
    let clear_distance = eye.orbit_distance(direction, &clear_world, 2.0);

    assert!((solid_distance - 0.95).abs() < 1e-5);
    assert!((clear_distance - 2.0).abs() < 1e-5);
}
