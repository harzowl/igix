use super::*;

#[test]
fn raw_rotation_round_trips_through_scene_rotation() {
    let raw = RawRotation::from_angles(0.4, -0.7, 1.1);
    let scene = raw.to_scene_rotation();
    let recovered = RawRotation::from_scene_rotation(scene);

    for (left, right) in [
        (raw.first_row, recovered.first_row),
        (raw.second_row, recovered.second_row),
        (raw.third_row, recovered.third_row),
    ] {
        assert!((left.x - right.x).abs() < 1.0e-4);
        assert!((left.y - right.y).abs() < 1.0e-4);
        assert!((left.z - right.z).abs() < 1.0e-4);
    }
}

#[test]
fn raw_rigid_body_applies_local_gravity_through_identity_rotation() {
    let mut position = RawPoint::new(10.0, 20.0, 30.0);
    let mut rotation = RawRotation::identity();
    let mut body = RawRigidBody::vehicle_box(1000.0, 4096.0, 4096.0, 4096.0);

    body.step(&mut position, &mut rotation, 44.601, 1.0, 0.92);

    assert!((body.velocity.x).abs() < 1.0e-4);
    assert!((body.velocity.y).abs() < 1.0e-4);
    assert!((body.velocity.z + 44.601).abs() < 1.0e-3);
    assert!(position.z < 30.0);
}

#[test]
fn raw_rigid_body_ignores_translation_below_speed_threshold() {
    let mut position = RawPoint::new(0.0, 0.0, 0.0);
    let mut rotation = RawRotation::identity();
    let mut body = RawRigidBody::vehicle_box(3000.0, 1000.0, 1000.0, 1000.0);
    body.velocity = RawVec3::new(1.0, 0.0, 0.0);

    body.step(&mut position, &mut rotation, 0.0, 1.0, 0.92);

    assert_eq!(position, RawPoint::new(0.0, 0.0, 0.0));
    assert!((body.speed - 1.0).abs() < 1.0e-5);
}

#[test]
fn distributed_force_matches_axis_projection() {
    let mut body = RawRigidBody::vehicle_box(100.0, 100.0, 100.0, 100.0);
    let sources = [RawForceSource {
        strength: 2.0,
        direction: RawVec3::new(1.0, 0.0, 0.0),
        position: RawVec3::new(0.0, 0.0, 0.0),
    }];

    body.apply_distributed_force(
        &sources,
        0.000_327,
        RawRotation::identity(),
        RawVec3::new(10.0, 0.0, 0.0),
    );

    assert_eq!(body.entries.len(), 1);

    let force = body.entries[0].force;
    let expected = 10.0_f32 * 10.0 * 0.000_327 * 2.0;
    assert!((force.x - expected).abs() < 1.0e-5);
}
