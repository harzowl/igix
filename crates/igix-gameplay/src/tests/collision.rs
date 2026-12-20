//! Triangle collision world, retail sweep and terrain-ground tests.

use super::player::{forward_input, general, locomotion};
use crate::player::{
    CollisionBox, CollisionTriangle, CollisionWorld, PlayerController, WorldVector,
};

fn floor_world() -> CollisionWorld {
    CollisionWorld::from_boxes(&[CollisionBox {
        min: WorldVector::new(-20.0, -1.0, -20.0),
        max: WorldVector::new(20.0, 0.0, 20.0),
    }])
}

fn vertical_wall(x: f64, z_min: f64, z_max: f64) -> Vec<CollisionTriangle> {
    let low_a = WorldVector::new(x, 0.0, z_min);
    let high_a = WorldVector::new(x, 3.0, z_min);
    let high_b = WorldVector::new(x, 3.0, z_max);
    let low_b = WorldVector::new(x, 0.0, z_max);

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

    let mut through_gap = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 90.0);

    for _ in 0..60 {
        through_gap.step(&forward_input(), &general(), &locomotion(), &[], &world);
    }

    assert!(through_gap.position().x > 2.0);

    let mut blocked = PlayerController::new(WorldVector::new(0.0, 0.0, 1.0), 90.0);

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

    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 45.0);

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
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 90.0);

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

    assert!(world.segment_blocked(
        WorldVector::new(0.0, -0.5, 0.0),
        WorldVector::new(0.0, -2.0, 0.0)
    ));
    assert!(!world.segment_blocked(
        WorldVector::new(0.0, 1.0, 0.0),
        WorldVector::new(0.0, 2.0, 0.0)
    ));
}
