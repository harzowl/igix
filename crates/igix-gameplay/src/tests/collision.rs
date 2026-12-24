//! Triangle collision world, retail sweep and terrain-ground tests.

use super::fixtures::player_at;
use super::player::{forward_input, general, locomotion};
use crate::player::collision::{MotionResult, ground_snap_distance, sliding_ground_snap_distance};
use crate::player::{
    CollisionBox, CollisionTriangle, CollisionWorld, PlayerInput, SurfaceHit,
    TerrainCollisionSource, WorldVector,
};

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

/// Builds one flat floor triangle at a chosen height and material.
fn flat_floor(y: f64, material: i16) -> CollisionTriangle {
    let mut triangle = CollisionTriangle::new(
        WorldVector::new(-11.0, y, 11.0),
        WorldVector::new(11.0, y, 11.0),
        WorldVector::new(-11.0, y, -11.0),
    );

    triangle.material = material;

    triangle
}

#[test]
fn player_ground_hit_resolves_default_level_material_below_player_hull() {
    let mut world = CollisionWorld::from_triangles(vec![flat_floor(0.0, 11)]);

    world.add_player_triangles(vec![flat_floor(0.1, 21)]);

    let start = WorldVector::vertical(1.0);
    let end = WorldVector::vertical(-1.0);
    let ground = world.ground_hit(start, end).expect("ground hit");
    let world_hit = world.segment_hit(start, end).expect("default world hit");

    assert!((ground.point.y - 0.1).abs() < 1e-6);
    assert_eq!(ground.material, 11);
    assert!(world_hit.point.y.abs() < 1e-6);
    assert_eq!(world_hit.material, 11);
}

#[test]
fn player_ground_hit_keeps_hull_material_when_detail_is_outside_probe_band() {
    let mut world = CollisionWorld::from_triangles(vec![flat_floor(-0.5, 11)]);

    world.add_player_triangles(vec![flat_floor(0.1, 21)]);

    let ground = world
        .ground_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("ground hit");

    assert!((ground.point.y - 0.1).abs() < 1e-6);
    assert_eq!(ground.material, 21);
}

/// Test terrain source returning a fixed inward normal for downward probes.
#[derive(Debug)]
struct InvertedTerrain;

impl TerrainCollisionSource for InvertedTerrain {
    fn segment_hit(
        &self,
        _start: WorldVector,
        _end: WorldVector,
        _wall_only: bool,
    ) -> Option<SurfaceHit> {
        Some(SurfaceHit {
            point: WorldVector::ZERO,
            normal: WorldVector::vertical(-1.0),
            distance: 1.0,
            material: 1,
            object_tag: None,
        })
    }

    fn is_empty(&self) -> bool {
        false
    }
}

#[test]
fn shot_segment_orients_terrain_normal_toward_shooter() {
    let mut world = CollisionWorld::new();

    world.set_terrain(std::sync::Arc::new(InvertedTerrain));

    let hit = world
        .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("terrain hit");

    assert!(hit.normal.y > 0.9, "{:?}", hit.normal);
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

/// Builds one vertical wall rectangle at a fixed X between two heights and Zs.
fn wall_rectangle(
    x: f64,
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
) -> Vec<CollisionTriangle> {
    let low_a = WorldVector::new(x, y_min, z_min);
    let high_a = WorldVector::new(x, y_max, z_min);
    let high_b = WorldVector::new(x, y_max, z_max);
    let low_b = WorldVector::new(x, y_min, z_max);

    vec![
        CollisionTriangle::new(low_a, high_a, high_b),
        CollisionTriangle::new(low_a, high_b, low_b),
    ]
}

/// Builds one horizontal triangle at a fixed height.
fn horizontal_plane(y: f64) -> CollisionTriangle {
    flat_floor(y, 0)
}

#[test]
fn grounded_sweep_skips_low_probe_but_airborne_blocks_a_kerb() {
    let world = CollisionWorld::from_triangles(wall_rectangle(1.0, 0.0, 0.3, -3.0, 3.0));
    let start = WorldVector::ZERO;
    let end = WorldVector::horizontal(2.0, 0.0);
    let grounded = MotionResult::resolve(start, end, false, true, &world);
    let airborne = MotionResult::resolve(start, end, false, false, &world);

    assert!(!grounded.touched_wall);
    assert!((grounded.position.x - 2.0).abs() < 1e-9);
    assert!(airborne.touched_wall);
    assert!(airborne.position.x < 1.0);
}

#[test]
fn crouching_lowers_the_upper_wall_probes() {
    let world = CollisionWorld::from_triangles(wall_rectangle(1.0, 1.5, 3.0, -3.0, 3.0));
    let start = WorldVector::ZERO;
    let end = WorldVector::horizontal(2.0, 0.0);
    let standing = MotionResult::resolve(start, end, false, true, &world);
    let crouched = MotionResult::resolve(start, end, true, true, &world);

    assert!(standing.touched_wall);
    assert!(standing.position.x < 1.0);
    assert!(!crouched.touched_wall);
    assert!((crouched.position.x - 2.0).abs() < 1e-9);
}

#[test]
fn airborne_low_probe_snaps_onto_a_thin_floor_it_crossed() {
    let world = CollisionWorld::from_triangles(vec![horizontal_plane(1.0)]);
    let start = WorldVector::vertical(4.0);
    let end = WorldVector::vertical(0.0);
    let result = MotionResult::resolve(start, end, false, false, &world);

    assert!(!result.stopped_by_overhang);
    assert!((result.position.y - 0.9).abs() < 1e-6);
}

#[test]
fn airborne_high_probe_stops_below_a_ceiling() {
    let world = CollisionWorld::from_triangles(vec![horizontal_plane(3.0)]);
    let start = WorldVector::ZERO;
    let end = WorldVector::vertical(2.0);
    let result = MotionResult::resolve(start, end, false, false, &world);

    assert!(result.stopped_by_overhang);
    assert!(!result.cancelled_horizontal_motion);
    assert!((result.position.y - (3.0 - 1.8 - 10.24 / 4096.0)).abs() < 1e-6);
}

#[test]
fn ground_step_down_budgets_are_half_metre_and_two_metres() {
    assert!((ground_snap_distance() - 0.5).abs() < 1e-9);
    assert!((sliding_ground_snap_distance() - 2.0).abs() < 1e-9);
}

#[test]
fn slope_slide_bands_replace_or_add_and_damp() {
    let flat = WorldVector::vertical(1.0).slope_degrees();
    let vertical = WorldVector::horizontal(1.0, 0.0).slope_degrees();

    assert!(flat.abs() < 1e-9);
    assert!((vertical - 90.0).abs() < 1e-9);

    let gentle = WorldVector::new(44f64.to_radians().sin(), 44f64.to_radians().cos(), 0.0);
    let steep = WorldVector::new(70f64.to_radians().sin(), 70f64.to_radians().cos(), 0.0);
    let moderate = WorldVector::new(47f64.to_radians().sin(), 47f64.to_radians().cos(), 0.0);
    let replaced = WorldVector::new(100.0, 0.0, 0.0).accumulate_slope_slide(Some(steep), 1.0);
    let once = WorldVector::ZERO.accumulate_slope_slide(Some(moderate), 1.0);
    let twice = once.accumulate_slope_slide(Some(moderate), 1.0);
    let expected = 948.0 / 4096.0 * 70f64.to_radians().sin();

    assert_eq!(
        WorldVector::ZERO.accumulate_slope_slide(Some(gentle), 1.0),
        WorldVector::ZERO
    );
    assert!((replaced.x - expected).abs() < 1e-9);
    assert_eq!(replaced.y, 0.0);
    assert_eq!(replaced.z, 0.0);
    assert!(once.x > 0.0);
    assert!(twice.x > once.x);
    assert_eq!(once.accumulate_slope_slide(None, 1.0), WorldVector::ZERO);

    let damped = WorldVector::new(10.0, 20.0, 30.0).damp_slope_slide();

    assert!((damped.x - 9.0).abs() < 1e-9);
    assert!((damped.y - 18.0).abs() < 1e-9);
    assert!((damped.z - 27.0).abs() < 1e-9);
}

#[test]
fn human_separation_refuses_closing_moves_inside_the_cylinder() {
    let start = WorldVector::ZERO;
    let end = WorldVector::horizontal(0.6, 0.0);
    let other = WorldVector::horizontal(1.0, 0.0);

    assert_eq!(
        start.resolve_human_separation(end, &[other]),
        WorldVector::new(start.x, end.y, start.z)
    );

    let away_start = WorldVector::horizontal(0.6, 0.0);
    let away_end = WorldVector::horizontal(0.4, 0.0);

    assert_eq!(
        away_start.resolve_human_separation(away_end, &[other]),
        away_end
    );

    let separate_floor = WorldVector::new(other.x, 1.8, other.z);

    assert_eq!(start.resolve_human_separation(end, &[separate_floor]), end);
}

/// Builds one large inclined floor matching the supplied uphill X rise.
fn inclined_floor(degrees: f64) -> CollisionWorld {
    let slope_value = degrees.to_radians().tan();
    let half = 10.0;
    let low_left = WorldVector::new(-half, -half * slope_value, -half);
    let low_right = WorldVector::new(-half, -half * slope_value, half);
    let high_right = WorldVector::new(half, half * slope_value, half);
    let high_left = WorldVector::new(half, half * slope_value, -half);

    CollisionWorld::from_triangles(vec![
        CollisionTriangle::new(low_left, low_right, high_right),
        CollisionTriangle::new(low_left, high_right, high_left),
    ])
}

#[test]
fn grounded_player_slides_down_a_moderate_slope_without_input() {
    let world = inclined_floor(50.0);
    let mut player = player_at(WorldVector::ZERO, 0.0);

    player.settle_on_ground(&world);

    for _ in 0..6 {
        player.step(
            &PlayerInput::default(),
            &general(),
            &locomotion(),
            &[],
            &world,
        );
    }

    assert!(player.position().x < -0.01);
    assert!(player.slope_slide().x < 0.0);
}

#[test]
fn roof_probe_tracks_a_ceiling_within_standing_clearance() {
    let roofed = CollisionWorld::from_triangles(vec![horizontal_plane(0.0), horizontal_plane(1.5)]);
    let open = CollisionWorld::from_triangles(vec![horizontal_plane(0.0), horizontal_plane(1.9)]);
    let mut player = player_at(WorldVector::ZERO, 0.0);

    player.settle_on_ground(&roofed);
    player.step(
        &PlayerInput::default(),
        &general(),
        &locomotion(),
        &[],
        &roofed,
    );

    assert!(player.under_roof());

    player.settle_on_ground(&open);
    player.step(
        &PlayerInput::default(),
        &general(),
        &locomotion(),
        &[],
        &open,
    );

    assert!(!player.under_roof());
}
