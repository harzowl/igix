//! Root-motion movement direction, gait and crouch speed tests.

use crate::definitions::{DirectionalMotion, DirectionalVelocity, PlayerLocomotion};
use crate::player::{
    CollisionBox, CollisionWorld, PlayerController, PlayerInput, PlayerStance, WorldVector,
};
use crate::tests::player::{general, locomotion};

#[test]
fn movement_uses_distinct_root_motion_speeds_for_every_direction() {
    let loaded = all_direction_locomotion();
    let cases = [
        (true, false, false, false, 7.0, 0.0),
        (false, true, false, false, -5.25, 0.0),
        (false, false, false, true, 0.0, -3.5),
        (false, false, true, false, 0.0, 3.5),
        (true, false, true, false, 2.625, 2.625),
        (true, false, false, true, 2.625, -2.625),
        (false, true, true, false, -2.625, 2.625),
        (false, true, false, true, -2.625, -2.625),
    ];

    for (forward, backward, right, left, expected_forward, expected_right) in cases {
        let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);
        let input = PlayerInput {
            forward,
            backward,
            right,
            left,
            ..PlayerInput::default()
        };

        player.step_delta(
            &input,
            &general(),
            &loaded,
            &[],
            &CollisionWorld::default(),
            1.0,
        );

        let position = player.position();

        assert!((position.z - expected_forward).abs() < 1.0e-4);
        assert!((position.x + expected_right).abs() < 1.0e-4);
    }

    let mut crouched = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);
    let crouch_input = PlayerInput {
        forward: true,
        crouch: true,
        ..PlayerInput::default()
    };

    crouched.step_delta(
        &crouch_input,
        &general(),
        &loaded,
        &[],
        &CollisionWorld::default(),
        1.0,
    );

    assert!((crouched.position().z - 7.0).abs() < 1.0e-4);
}

/// Builds distinct synthetic velocity values for all eight directions.
fn all_direction_locomotion() -> PlayerLocomotion {
    let motion = DirectionalMotion {
        forward: DirectionalVelocity {
            forward: 4.0,
            right: 0.0,
        },
        backward: DirectionalVelocity {
            forward: -3.0,
            right: 0.0,
        },
        right: DirectionalVelocity {
            forward: 0.0,
            right: 2.0,
        },
        left: DirectionalVelocity {
            forward: 0.0,
            right: -2.0,
        },
        forward_right: DirectionalVelocity {
            forward: 1.5,
            right: 1.5,
        },
        forward_left: DirectionalVelocity {
            forward: 1.5,
            right: -1.5,
        },
        backward_right: DirectionalVelocity {
            forward: -1.5,
            right: 1.5,
        },
        backward_left: DirectionalVelocity {
            forward: -1.5,
            right: -1.5,
        },
    };

    PlayerLocomotion {
        run: motion.clone(),
        walk: motion.clone(),
        crouch: motion,
    }
}

/// Builds a flat synthetic floor at one top height.
fn floor_world(top: f64) -> CollisionWorld {
    CollisionWorld::from_boxes(&[CollisionBox {
        min: WorldVector::new(-10.0, -10.0, -10.0),
        max: WorldVector::new(10.0, top, 10.0),
    }])
}

#[test]
fn settle_on_ground_places_spawn_feet_on_support() {
    let world = floor_world(-2.084_635_5);
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);

    player.settle_on_ground(&world);

    assert!((player.position().y + 2.084_635_5).abs() < 1.0e-4);

    player.step(
        &PlayerInput::default(),
        &general(),
        &locomotion(),
        &[],
        &world,
    );

    assert!((player.position().y + 2.084_635_5).abs() < 1.0e-4);
}

#[test]
fn large_frame_delta_does_not_tunnel_through_ground() {
    let world = floor_world(-0.928_385_4);
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);

    player.step_delta(
        &PlayerInput::default(),
        &general(),
        &locomotion(),
        &[],
        &world,
        1.0,
    );

    assert!((player.position().y + 0.928_385_4).abs() < 1.0e-4);
    assert_eq!(player.stance(), PlayerStance::Standing);
}
