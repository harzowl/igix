//! Root-motion movement direction, gait and crouch speed tests.

use super::fixtures::player_at;
use crate::definitions::{DirectionalMotion, DirectionalVelocity, PlayerLocomotion};
use crate::player::{
    CollisionBox, CollisionWorld, PlayerController, PlayerInput, PlayerStance, WorldVector,
};
use crate::tests::player::{general, locomotion};

const TICK_SECONDS: f64 = 1.0 / 30.0;

/// Asserts a crouched forward step uses the full run forward speed.
fn assert_crouched_forward_speed(loaded: &PlayerLocomotion) {
    let mut crouched = player_at(WorldVector::ZERO, 0.0);
    let crouch_input = PlayerInput {
        forward: true,
        crouch: true,
        ..PlayerInput::default()
    };

    crouched.step_delta(
        &crouch_input,
        &general(),
        loaded,
        &[],
        &CollisionWorld::default(),
        1.0,
    );

    assert!((crouched.position().z - 7.0).abs() < 1.0e-4);
}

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
        let mut player = player_at(WorldVector::ZERO, 0.0);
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

    assert_crouched_forward_speed(&loaded);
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

    PlayerLocomotion::from_motions(motion.clone(), motion.clone(), motion)
}

/// Builds a flat synthetic floor at one top height.
fn floor_world(top: f64) -> CollisionWorld {
    CollisionWorld::from_boxes(&[CollisionBox {
        min: WorldVector::new(-10.0, -10.0, -10.0),
        max: WorldVector::new(10.0, top, 10.0),
    }])
}

/// Advances one test player on a supplied collision world with default tuning.
fn step_world(player: &mut PlayerController, input: &PlayerInput, world: &CollisionWorld) {
    player.step(input, &general(), &locomotion(), &[], world);
}

/// Advances a player with neutral input for a fixed number of ticks.
fn step_defaults(player: &mut PlayerController, world: &CollisionWorld, ticks: usize) {
    for _ in 0..ticks {
        step_world(player, &PlayerInput::default(), world);
    }
}

/// Builds a jump-only input.
fn jump_input() -> PlayerInput {
    PlayerInput {
        jump: true,
        ..PlayerInput::default()
    }
}

/// Creates a test player at the world origin.
fn origin_player() -> PlayerController {
    player_at(WorldVector::ZERO, 0.0)
}

/// Steps with the supplied input until the player lands.
fn advance_until_landed(
    player: &mut PlayerController,
    input: &PlayerInput,
    world: &CollisionWorld,
) {
    while player.stance() == PlayerStance::Falling {
        step_world(player, input, world);
    }
}

#[test]
fn jump_launch_and_fall_use_recovered_air_velocity() {
    let world = floor_world(0.0);
    let input = PlayerInput {
        forward: true,
        jump: true,
        ..PlayerInput::default()
    };
    let mut airborne = player_at(WorldVector::ZERO, 0.0);

    step_world(&mut airborne, &input, &world);

    let jump_horizontal = 17.5 * 5.0 / 18.0;
    let launch_step = jump_horizontal * TICK_SECONDS;
    let launch_height = (27.0 * 5.0 / 18.0) * TICK_SECONDS;

    assert_eq!(airborne.stance(), PlayerStance::Falling);
    assert!((airborne.position().z - launch_step).abs() < 1.0e-6);
    assert!((airborne.position().y - launch_height).abs() < 1.0e-6);

    let mut grounded = player_at(WorldVector::ZERO, 0.0);
    let ground_input = PlayerInput {
        forward: true,
        ..PlayerInput::default()
    };

    step_world(&mut grounded, &ground_input, &world);
    assert!((grounded.position().z - 2.0 * 1.75 * TICK_SECONDS).abs() < 1.0e-6);

    let before = airborne.position();

    step_world(&mut airborne, &PlayerInput::default(), &world);

    let after = airborne.position();
    let fall_step = after.z - before.z;

    assert!((fall_step - launch_step).abs() < 1.0e-6);
    assert!(airborne.position().y > before.y);
    assert!((fall_step - grounded.position().z).abs() > 1.0e-3);
}

#[test]
fn air_input_accelerates_and_landing_clears_air_velocity() {
    let world = floor_world(0.0);
    let jump = jump_input();
    let mut player = origin_player();

    step_world(&mut player, &jump, &world);

    let strafe = PlayerInput {
        right: true,
        ..PlayerInput::default()
    };
    let acceleration = general().air_acceleration_metres_per_second_squared();
    let velocity_step = acceleration * TICK_SECONDS * TICK_SECONDS;
    let mut previous_delta = 0.0;

    for tick in 0..10 {
        let before = player.position();

        step_world(&mut player, &strafe, &world);

        let delta = before.x - player.position().x;

        if tick > 0 {
            assert!((delta - previous_delta - velocity_step).abs() < 1.0e-6);
        }

        assert!(delta >= -1.0e-9);
        previous_delta = delta;
    }

    let just_before_release = player.position();

    step_world(&mut player, &PlayerInput::default(), &world);

    let coast = just_before_release.x - player.position().x;

    assert!((coast - previous_delta).abs() < 1.0e-6);

    advance_until_landed(&mut player, &PlayerInput::default(), &world);

    let landed = player.position();

    step_defaults(&mut player, &world, 5);

    assert!((player.position().x - landed.x).abs() < 1.0e-9);
    assert!((player.position().z - landed.z).abs() < 1.0e-9);
}

#[test]
fn high_fall_uses_loaded_damage_scale_and_fall_sound_tier() {
    let world = floor_world(0.0);
    let general = general();
    let mut player = player_at(WorldVector::vertical(10.0), 0.0);

    player.set_max_health(general.max_health());

    let mut landing_event = None;

    for _ in 0..180 {
        let frame = player.step(
            &PlayerInput::default(),
            &general,
            &locomotion(),
            &[],
            &world,
        );

        if let Some(event) = frame.motion_events.iter().find(|event| {
            matches!(
                event.kind,
                crate::player::PlayerMotionEventKind::Landing { .. }
            )
        }) {
            landing_event = Some(event.kind);
            break;
        }
    }

    let crate::player::PlayerMotionEventKind::Landing { fall_sound_tier } =
        landing_event.expect("high fall landing")
    else {
        unreachable!("filtered landing event");
    };

    assert!(fall_sound_tier.is_some());
    assert!(
        player.health_ratio() < 1.0 && player.health_ratio() > 0.0,
        "ratio={} hud={:?}",
        player.health_ratio(),
        player.hud()
    );
}

#[test]
fn held_jump_requires_release_before_relaunch() {
    let world = floor_world(0.0);
    let jump = jump_input();
    let mut player = origin_player();

    step_world(&mut player, &jump, &world);
    advance_until_landed(&mut player, &jump, &world);

    assert_eq!(player.stance(), PlayerStance::Standing);

    let landed = player.position();

    for _ in 0..5 {
        step_world(&mut player, &jump, &world);
    }

    assert!((player.position().y - landed.y).abs() < 1.0e-9);
    assert_eq!(player.stance(), PlayerStance::Standing);

    step_world(&mut player, &PlayerInput::default(), &world);
    step_world(&mut player, &jump, &world);

    assert_eq!(player.stance(), PlayerStance::Falling);
}

#[test]
fn airborne_spawn_falls_from_authored_height_and_lands() {
    let floor_y = -2.0;
    let world = floor_world(floor_y);
    let spawn_y = -igix_core::HUMAN_BODY_ORIGIN_HEIGHT;
    let mut player = player_at(WorldVector::vertical(spawn_y), 0.0);

    player.start_airborne();

    assert_eq!(player.stance(), PlayerStance::Falling);

    step_world(&mut player, &PlayerInput::default(), &world);

    assert_eq!(player.stance(), PlayerStance::Falling);
    assert!(player.position().y < spawn_y);
    assert!(player.position().y > floor_y + 0.5);

    for _ in 0..180 {
        if player.stance() != PlayerStance::Falling {
            break;
        }

        step_world(&mut player, &PlayerInput::default(), &world);
    }

    assert_eq!(player.stance(), PlayerStance::Standing);
    assert!((player.position().y - floor_y).abs() < 1.0e-4);
}

/// Drops a fresh airborne player at `height` until its landing tick.
fn fall_until_landing(
    world: &CollisionWorld,
    height: f64,
) -> (PlayerController, crate::player::PlayerFrame) {
    let mut player = player_at(WorldVector::vertical(height), 0.0);

    player.start_airborne();

    loop {
        let frame = step_world_frame(&mut player, &PlayerInput::default(), world);

        if frame.motion_events.iter().any(|event| {
            matches!(
                event.kind,
                crate::player::PlayerMotionEventKind::Landing { .. }
            )
        }) {
            return (player, frame);
        }
    }
}

#[test]
fn landing_plays_recovered_single_half_sine_camera_and_view_model_dip() {
    let world = floor_world(0.0);
    let (mut player, frame) = fall_until_landing(&world, 3.0);
    let resting_y = player.position().y + igix_core::STANDING_EYE_HEIGHT;

    assert!((frame.camera.position.y - resting_y).abs() < 1.0e-6);
    assert!(frame.camera.view_model_offset_metres.abs() < 1.0e-9);

    assert_single_half_sine_dip(&mut player, &world);
}

/// Verifies the recovered 15-tick half-sine dip shape and view-model share.
fn assert_single_half_sine_dip(player: &mut PlayerController, world: &CollisionWorld) {
    let eye_height = igix_core::STANDING_EYE_HEIGHT;
    let mut nonzero_ticks = 0_usize;
    let mut deepest = 0.0_f64;
    let mut first_dip_tick = None;

    for tick in 0..20 {
        let frame = step_world_frame(player, &PlayerInput::default(), world);
        let offset = frame.camera.position.y - (player.position().y + eye_height);

        // Sampling sin(0) before stepping leaves the first armed tick level.
        assert!(offset <= 1.0e-9, "tick {tick} offset {offset}");
        assert!(
            (frame.camera.view_model_offset_metres - offset * 0.075).abs() < 1.0e-9,
            "tick {tick} view-model offset {} camera offset {offset}",
            frame.camera.view_model_offset_metres
        );

        if offset < -1.0e-9 {
            nonzero_ticks += 1;
            first_dip_tick.get_or_insert(tick);
            deepest = deepest.min(offset);
        }
    }

    assert_eq!(first_dip_tick, Some(1));
    assert_eq!(nonzero_ticks, 14);
    assert!(deepest < -0.24, "deepest {deepest}");
    assert!(deepest >= -0.25 - 1.0e-9, "deepest {deepest}");
}

#[test]
fn landing_dip_lasts_half_a_real_second_at_higher_frame_rates() {
    let world = floor_world(0.0);
    let eye_height = igix_core::STANDING_EYE_HEIGHT;

    for frame_rate in [30.0_f64, 60.0, 144.0] {
        let (mut player, _) = fall_until_landing(&world, 3.0);
        let frame_seconds = 1.0 / frame_rate;
        let mut elapsed = 0.0_f64;
        let mut last_dip_time = 0.0_f64;

        for _ in 0..frame_rate as usize {
            elapsed += frame_seconds;

            let frame = player.step_delta(
                &PlayerInput::default(),
                &general(),
                &locomotion(),
                &[],
                &world,
                frame_seconds,
            );
            let offset = frame.camera.position.y - (player.position().y + eye_height);

            assert!(
                offset <= 1.0e-9,
                "offset {offset} at {elapsed}s ({frame_rate} Hz)"
            );

            if offset < -1.0e-9 {
                last_dip_time = elapsed;
            }
        }

        assert!(
            (last_dip_time - 0.5).abs() <= frame_seconds + 1.0e-9,
            "dip last non-zero at {last_dip_time}s at {frame_rate} Hz, expected half a second"
        );
    }
}

#[test]
fn harmless_jump_landing_also_arms_camera_and_view_model_dip() {
    let world = floor_world(0.0);
    let mut player = player_at(WorldVector::ZERO, 0.0);

    let takeoff = step_world_frame(&mut player, &jump_input(), &world);

    assert!(
        takeoff
            .motion_events
            .iter()
            .any(|event| { matches!(event.kind, crate::player::PlayerMotionEventKind::Jump) })
    );

    while player.stance() == PlayerStance::Falling {
        step_world(&mut player, &PlayerInput::default(), &world);
    }

    let mut deepest = 0.0_f64;

    for _ in 0..15 {
        let frame = step_world_frame(&mut player, &PlayerInput::default(), &world);
        let offset =
            frame.camera.position.y - (player.position().y + igix_core::STANDING_EYE_HEIGHT);

        deepest = deepest.min(offset);
    }

    assert!(
        deepest < -0.15 && deepest >= -0.25 - 1.0e-9,
        "jump landing dip {deepest}"
    );
}

/// Steps one controller and returns its frame for landing reaction checks.
fn step_world_frame(
    player: &mut PlayerController,
    input: &PlayerInput,
    world: &CollisionWorld,
) -> crate::player::PlayerFrame {
    player.step(input, &general(), &locomotion(), &[], world)
}

#[test]
fn settle_on_ground_places_feet_on_support() {
    let world = floor_world(-2.084_635_5);
    let mut player = player_at(WorldVector::ZERO, 0.0);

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
    let mut player = player_at(WorldVector::ZERO, 0.0);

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
