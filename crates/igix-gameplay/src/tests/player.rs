//! Player movement, collision, interaction, camera and HUD tests.

use super::fixtures::player_at;
use crate::definitions::{
    DirectionalMotion, DirectionalVelocity, HumanPlayerGeneral, PlayerLocomotion,
};
use crate::player::{
    CameraMode, CollisionBox, CollisionWorld, InteractionTarget, PlayerController, PlayerInput,
    PlayerStance, StationaryGunView, WorldVector,
};

pub(super) fn general() -> HumanPlayerGeneral {
    HumanPlayerGeneral {
        movement_scale: 1.75,
        forward_speed_scale: 17.5,
        vertical_speed_scale: 27.0,
        side_speed_scale: 0.5,
        fall_scale_low: 0.85,
        fall_scale_high: 0.85,
        fall_tick_count: 0.25,
        fall_sound_scale: 3.0,
        fall_sound_limit: 0.5,
        movement_tuning: vec![0.5; 17],
        action_tuning: vec![0.5; 17],
    }
}

pub(super) fn locomotion() -> PlayerLocomotion {
    let motion = DirectionalMotion {
        forward: DirectionalVelocity {
            forward: 2.0,
            right: 0.0,
        },
        backward: DirectionalVelocity {
            forward: -2.0,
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
        ..DirectionalMotion::default()
    };

    PlayerLocomotion::from_motions(motion.clone(), motion.clone(), motion)
}

pub(super) fn forward_input() -> PlayerInput {
    PlayerInput {
        forward: true,
        ..PlayerInput::default()
    }
}

/// Advances a test player on an empty collision world with default tuning.
fn step_player(player: &mut PlayerController, input: &PlayerInput) -> crate::player::PlayerFrame {
    player.step(
        input,
        &general(),
        &locomotion(),
        &[],
        &CollisionWorld::default(),
    )
}

/// Advances a test player a fixed number of reference ticks.
fn step_player_ticks(player: &mut PlayerController, input: &PlayerInput, ticks: usize) {
    for _ in 0..ticks {
        step_player(player, input);
    }
}

/// Advances a test player a fixed number of reference ticks on a collision world.
fn step_player_ticks_world(
    player: &mut PlayerController,
    input: &PlayerInput,
    world: &CollisionWorld,
    ticks: usize,
) {
    for _ in 0..ticks {
        player.step(input, &general(), &locomotion(), &[], world);
    }
}

/// Returns one player's un-leaned eye position at the supplied eye height.
fn base_eye(player: &PlayerController, eye_height: f64) -> WorldVector {
    let position = player.position();

    WorldVector::new(position.x, position.y + eye_height, position.z)
}

/// Builds a flat ground collision box used by lean sweep tests.
fn flat_ground_box() -> CollisionBox {
    CollisionBox {
        min: WorldVector::new(-10.0, -1.0, -10.0),
        max: WorldVector::new(10.0, 0.0, 10.0),
    }
}

#[test]
fn player_moves_forward_crouches_and_clamps_pitch() {
    let mut player = player_at(WorldVector::ZERO, 0.0);

    for _ in 0..30 {
        player.step(
            &forward_input(),
            &general(),
            &locomotion(),
            &[],
            &CollisionWorld::default(),
        );
    }

    assert!(player.position().z > 2.9);
    assert_eq!(player.stance(), PlayerStance::Standing);

    let crouched = PlayerInput {
        crouch: true,
        ..PlayerInput::default()
    };
    let frame = player.step(
        &crouched,
        &general(),
        &locomotion(),
        &[],
        &CollisionWorld::default(),
    );

    assert_eq!(player.stance(), PlayerStance::Crouched);
    assert_eq!(
        frame.camera.mode,
        CameraMode::FirstPerson {
            eye_height: igix_core::CROUCHED_EYE_HEIGHT,
        }
    );
    player.look(10.0, 120.0);

    let frame = player.step(
        &PlayerInput::default(),
        &general(),
        &locomotion(),
        &[],
        &CollisionWorld::default(),
    );

    assert_eq!(frame.camera.pitch_degrees, 89.0);
}

#[test]
fn pitch_clamps_near_vertical_without_flipping_yaw_axis() {
    let mut player = player_at(WorldVector::ZERO, 25.0);

    player.look(0.0, 10000.0);

    let up = player.camera_pose(&CollisionWorld::default());
    let up_heading = WorldVector::horizontal(up.direction.x, up.direction.z).normalized();

    assert_eq!(up.pitch_degrees, 89.0);
    assert!(up.direction.y > 0.999 && up.direction.y < 1.0);

    player.look(0.0, -20000.0);

    let down = player.camera_pose(&CollisionWorld::default());
    let down_heading = WorldVector::horizontal(down.direction.x, down.direction.z).normalized();

    assert_eq!(down.pitch_degrees, -89.0);
    assert!(down.direction.y < -0.999 && down.direction.y > -1.0);
    assert!((up_heading.dot(down_heading) - 1.0).abs() < 1.0e-9);
}

#[test]
fn first_person_camera_uses_grounded_eye_height() {
    let feet = WorldVector::new(1.0, -0.5, 2.0);
    let player = player_at(feet, 0.0);
    let camera = player.camera_pose(&CollisionWorld::default());

    assert!((camera.position.y - (feet.y + igix_core::STANDING_EYE_HEIGHT)).abs() < 1.0e-6);
    assert_eq!(
        camera.mode,
        CameraMode::FirstPerson {
            eye_height: igix_core::STANDING_EYE_HEIGHT,
        }
    );
}

#[test]
fn collision_blocks_walls_and_steps_over_low_obstacles() {
    let wall = CollisionBox {
        min: WorldVector::horizontal(1.0, -2.0),
        max: WorldVector::new(1.4, 3.0, 2.0),
    };
    let floor = CollisionBox {
        min: WorldVector::new(-10.0, -1.0, -10.0),
        max: WorldVector::horizontal(10.0, 10.0),
    };
    let wall_world = CollisionWorld::from_boxes(&[floor, wall]);
    let mut player = player_at(WorldVector::ZERO, 90.0);

    for _ in 0..40 {
        player.step(
            &forward_input(),
            &general(),
            &locomotion(),
            &[],
            &wall_world,
        );
    }

    assert!(player.position().x < 1.0);
    assert!(player.position().x > 0.9);

    let low = CollisionBox {
        min: WorldVector::horizontal(1.0, -2.0),
        max: WorldVector::new(1.4, 0.3, 2.0),
    };
    let low_world = CollisionWorld::from_boxes(&[floor, low]);
    let mut climbing = player_at(WorldVector::horizontal(0.5, 0.0), 90.0);

    for _ in 0..5 {
        climbing.step(&forward_input(), &general(), &locomotion(), &[], &low_world);
    }

    assert!(climbing.position().y >= 0.2 || climbing.position().x > 0.6);
}

#[test]
fn interaction_cone_progress_orbit_camera_and_hud() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let target = InteractionTarget {
        task_id: 42,
        prompt_key: "DOOR_OPEN".to_owned(),
        radius: 2.0,
        view_angle_degrees: 30.0,
        duration_seconds: 0.1,
        contextual_orbit: true,
        position: WorldVector::new(0.0, igix_core::STANDING_EYE_HEIGHT, 1.0),
    };
    let hold = PlayerInput {
        interact: true,
        ..PlayerInput::default()
    };
    let mut events = Vec::new();
    let mut frame = None;

    for _ in 0..5 {
        let next = player.step(
            &hold,
            &general(),
            &locomotion(),
            std::slice::from_ref(&target),
            &CollisionWorld::default(),
        );
        events.extend(next.events.clone());
        frame = Some(next);
    }

    let frame = frame.expect("interaction frame");

    assert_eq!(frame.hud.interaction_prompt.as_deref(), Some("DOOR_OPEN"));
    assert!(matches!(
        frame.camera.mode,
        CameraMode::ContextOrbit { distance } if (0.25..=2.5).contains(&distance)
    ));
    assert!(events.iter().any(|event| event.task_id == 42));
}

#[test]
fn stationary_gun_override_pause_and_restart_preserve_state() {
    let mut player = player_at(WorldVector::ZERO, 90.0);

    step_player(&mut player, &forward_input());

    let stopped = player.position();

    player.set_paused(true);

    step_player(&mut player, &PlayerInput::default());

    assert_eq!(player.position(), stopped);
    player.set_paused(false);

    let forward_frame = step_player(&mut player, &PlayerInput::default());

    assert!(!forward_frame.hud.paused);
    assert!(forward_frame.camera.position.x >= 0.0);

    player.set_stationary_gun_view(Some(StationaryGunView {
        position: WorldVector::vertical(1.0),
        yaw_degrees: 90.0,
        pitch_degrees: 10.0,
    }));

    let frame = step_player(&mut player, &forward_input());

    assert_eq!(
        frame.camera.mode,
        CameraMode::StationaryGun {
            lateral: 0.2,
            forward: 0.5
        }
    );

    let position = frame.camera.position;

    assert!((position.x - 0.5).abs() < 1e-6 && (position.z + 0.2).abs() < 1e-6);
}

#[test]
fn camera_look_is_immediate_and_strafe_matches_renderer_right_axis() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let before = player.camera_pose(&CollisionWorld::default());

    player.look(-10.0, 0.0);

    let after = player.camera_pose(&CollisionWorld::default());

    assert!(after != before);
    assert!(
        after.direction.x < 0.0,
        "negative yaw must look screen-right"
    );

    let strafe = PlayerInput {
        right: true,
        ..PlayerInput::default()
    };
    let mut moving = player_at(WorldVector::ZERO, 0.0);

    moving.step(
        &strafe,
        &general(),
        &locomotion(),
        &[],
        &CollisionWorld::default(),
    );

    assert!(moving.position().x < 0.0, "D must move screen-right");
}

#[test]
fn gameplay_camera_does_not_require_a_logic_tick_after_look() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let first = player.camera_pose(&CollisionWorld::default());

    player.look(-5.0, -5.0);

    let second = player.camera_pose(&CollisionWorld::default());

    assert!(second.direction.x < first.direction.x);
    assert!(second.direction.y < first.direction.y);
}

#[test]
fn player_step_delta_moves_at_real_elapsed_time_without_fixed_tick_cap() {
    let mut real = player_at(WorldVector::ZERO, 0.0);
    let mut ticked = player_at(WorldVector::ZERO, 0.0);

    real.step_delta(
        &forward_input(),
        &general(),
        &locomotion(),
        &[],
        &CollisionWorld::default(),
        1.0,
    );

    for _ in 0..30 {
        ticked.step(
            &forward_input(),
            &general(),
            &locomotion(),
            &[],
            &CollisionWorld::default(),
        );
    }

    assert!((real.position().z - ticked.position().z).abs() < 1.0e-6);
}

#[test]
fn holding_jump_does_not_fly() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let jump = PlayerInput {
        jump: true,
        ..PlayerInput::default()
    };
    let mut max_y = 0.0_f64;

    for _ in 0..600 {
        player.step_delta(
            &jump,
            &general(),
            &locomotion(),
            &[],
            &CollisionWorld::default(),
            1.0 / 60.0,
        );
        max_y = max_y.max(player.position().y);
    }

    assert!(max_y < 3.0, "holding jump must not accumulate flight");
}

/// Builds synthetic retail directional speeds for forward-speed scale tests.
fn retail_speed_locomotion() -> PlayerLocomotion {
    let motion = DirectionalMotion {
        forward: DirectionalVelocity {
            forward: 3.0,
            right: 0.0,
        },
        forward_right: DirectionalVelocity {
            forward: 2.0,
            right: 2.0,
        },
        backward: DirectionalVelocity {
            forward: -2.0,
            right: 0.0,
        },
        right: DirectionalVelocity {
            forward: 0.0,
            right: 1.5,
        },
        ..DirectionalMotion::default()
    };

    PlayerLocomotion::from_motions(motion.clone(), motion.clone(), motion)
}

#[test]
fn forward_speed_uses_loaded_retail_player_scales() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let loaded = retail_speed_locomotion();

    player.step_delta(
        &forward_input(),
        &general(),
        &loaded,
        &[],
        &CollisionWorld::default(),
        1.0,
    );

    assert!((player.position().z - 5.25).abs() < 1.0e-4);

    let mut diagonal = player_at(WorldVector::ZERO, 0.0);
    let diagonal_input = PlayerInput {
        forward: true,
        right: true,
        ..PlayerInput::default()
    };

    diagonal.step_delta(
        &diagonal_input,
        &general(),
        &loaded,
        &[],
        &CollisionWorld::default(),
        1.0,
    );

    assert!((diagonal.position().z - 3.5).abs() < 1.0e-4);
    assert!((diagonal.position().x + 3.5).abs() < 1.0e-4);
}

#[test]
fn strafing_without_peek_keeps_the_view_model_on_the_camera() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let strafe = PlayerInput {
        right: true,
        ..PlayerInput::default()
    };

    step_player_ticks(&mut player, &strafe, 7);

    let pose = player.camera_pose(&CollisionWorld::default());
    let eye = base_eye(&player, igix_core::STANDING_EYE_HEIGHT);

    assert_eq!(pose.lean_offset, crate::player::CameraLeanOffset::default());
    assert!((pose.position.x - eye.x).abs() < 1.0e-9);
    assert!((pose.position.y - eye.y).abs() < 1.0e-9);
    assert!((pose.position.z - eye.z).abs() < 1.0e-9);
}

#[test]
fn peek_lean_uses_loaded_lateral_distance_and_tick_count() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let peek_right = PlayerInput {
        peek: true,
        right: true,
        ..PlayerInput::default()
    };

    step_player_ticks(&mut player, &peek_right, 7);

    let pose = player.camera_pose(&CollisionWorld::default());
    let eye = base_eye(&player, igix_core::STANDING_EYE_HEIGHT);

    assert!((pose.lean_offset.sideways_metres - 0.85).abs() < 1.0e-6);
    assert!(pose.lean_offset.up_metres.abs() < 1.0e-6);
    assert!((pose.position.x - (eye.x - 0.85)).abs() < 1.0e-6);
    assert!((pose.position.y - eye.y).abs() < 1.0e-6);
    assert!((pose.position.z - eye.z).abs() < 1.0e-6);

    step_player(&mut player, &PlayerInput::default());

    let pose = player.camera_pose(&CollisionWorld::default());

    assert_eq!(pose.lean_offset, crate::player::CameraLeanOffset::default());
}

#[test]
fn peek_lean_uses_loaded_vertical_distance_and_tick_count() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let peek_crouch_forward = PlayerInput {
        peek: true,
        forward: true,
        crouch: true,
        ..PlayerInput::default()
    };

    step_player_ticks(&mut player, &peek_crouch_forward, 7);

    let pose = player.camera_pose(&CollisionWorld::default());
    let eye_y = base_eye(&player, igix_core::CROUCHED_EYE_HEIGHT).y;

    assert!((pose.lean_offset.up_metres - 0.85).abs() < 1.0e-6);
    assert!((pose.position.y - (eye_y + 0.85)).abs() < 1.0e-6);

    let peek_crouch = PlayerInput {
        peek: true,
        crouch: true,
        ..PlayerInput::default()
    };

    step_player_ticks(&mut player, &peek_crouch, 7);

    let pose = player.camera_pose(&CollisionWorld::default());
    let eye_y = base_eye(&player, igix_core::CROUCHED_EYE_HEIGHT).y;

    assert!(pose.lean_offset.up_metres.abs() < 1.0e-6);
    assert!((pose.position.y - eye_y).abs() < 1.0e-6);
}

#[test]
fn peek_lean_sweeps_the_eye_short_of_walls() {
    let wall = CollisionBox {
        min: WorldVector::new(-10.0, 1.5, -10.0),
        max: WorldVector::new(-0.35, 1.75, 10.0),
    };
    let world = CollisionWorld::from_boxes(&[flat_ground_box(), wall]);
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let peek_right = PlayerInput {
        peek: true,
        right: true,
        ..PlayerInput::default()
    };

    player.step(&peek_right, &general(), &locomotion(), &[], &world);
    player.step(&peek_right, &general(), &locomotion(), &[], &world);

    let pose = player.camera_pose(&world);

    assert!((pose.position.x + 0.30).abs() < 1.0e-4);
}

/// Builds one vertical wall plane facing a yaw-zero player at `distance`.
fn facing_wall_world(distance: f64) -> CollisionWorld {
    let wall = CollisionBox {
        min: WorldVector::new(-10.0, -10.0, distance),
        max: WorldVector::new(10.0, 10.0, distance + 0.2),
    };

    CollisionWorld::from_boxes(&[wall])
}

#[test]
fn view_model_retracts_at_recovered_wall_probe_rate() {
    let mut player = player_at(WorldVector::ZERO, 0.0);
    let world = facing_wall_world(0.25);
    let input = PlayerInput::default();

    assert_eq!(
        player.camera_pose(&world).view_model_forward_offset_metres,
        0.0
    );

    let frame = player.step(&input, &general(), &locomotion(), &[], &world);

    assert!((frame.camera.view_model_forward_offset_metres + 1.0 / 36.0).abs() < 1.0e-9);

    step_player_ticks_world(&mut player, &input, &world, 8);

    let hit_offset = player.camera_pose(&world).view_model_forward_offset_metres;

    assert!((hit_offset + 0.25).abs() < 1.0e-9);

    let clear_world = CollisionWorld::default();
    let frame = player.step(&input, &general(), &locomotion(), &[], &clear_world);

    assert!((frame.camera.view_model_forward_offset_metres - (-0.25 + 1.0 / 54.0)).abs() < 1.0e-9);

    step_player_ticks_world(&mut player, &input, &clear_world, 14);

    assert!(
        player
            .camera_pose(&clear_world)
            .view_model_forward_offset_metres
            .abs()
            < 1.0e-9
    );
}

#[test]
fn closer_wall_retracts_the_view_model_further() {
    let input = PlayerInput::default();
    let near_world = facing_wall_world(0.1);
    let far_world = facing_wall_world(0.3);
    let mut near = player_at(WorldVector::ZERO, 0.0);
    let mut far = player_at(WorldVector::ZERO, 0.0);

    step_player_ticks_world(&mut near, &input, &near_world, 30);
    step_player_ticks_world(&mut far, &input, &far_world, 30);

    let near_offset = near
        .camera_pose(&near_world)
        .view_model_forward_offset_metres;
    let far_offset = far.camera_pose(&far_world).view_model_forward_offset_metres;

    assert!((near_offset + 0.4).abs() < 1.0e-9);
    assert!((far_offset + 0.2).abs() < 1.0e-9);
    assert!(near_offset < far_offset);
}

#[test]
fn view_model_wall_retraction_scales_with_real_frame_time() {
    let world = facing_wall_world(0.25);
    let input = PlayerInput::default();
    let mut reference = player_at(WorldVector::ZERO, 0.0);
    let mut split = player_at(WorldVector::ZERO, 0.0);

    reference.step(&input, &general(), &locomotion(), &[], &world);

    for _ in 0..2 {
        split.step_delta(&input, &general(), &locomotion(), &[], &world, 1.0 / 60.0);
    }

    let reference_offset = reference
        .camera_pose(&world)
        .view_model_forward_offset_metres;
    let split_offset = split.camera_pose(&world).view_model_forward_offset_metres;

    assert!((split_offset - reference_offset).abs() < 1.0e-9);
}

#[test]
fn view_model_wall_probe_ignores_clear_space_and_walls_behind() {
    let input = PlayerInput::default();
    let far_wall = facing_wall_world(0.51);
    let mut far = player_at(WorldVector::ZERO, 0.0);
    let mut away = player_at(WorldVector::ZERO, 180.0);

    step_player_ticks_world(&mut far, &input, &far_wall, 5);
    step_player_ticks_world(&mut away, &input, &facing_wall_world(0.25), 5);

    assert!(
        far.camera_pose(&far_wall)
            .view_model_forward_offset_metres
            .abs()
            < 1.0e-9
    );
    assert!(
        away.camera_pose(&facing_wall_world(0.25))
            .view_model_forward_offset_metres
            .abs()
            < 1.0e-9
    );
}

#[test]
fn fence_shock_uses_loaded_scale_and_recovered_cooldown() {
    let mut player = player_at(WorldVector::ZERO, 0.0);

    player.set_max_health(2.0);
    assert!(player.apply_fence_shock(0.5));
    assert!((player.health() - 1.5).abs() < 1.0e-6);
    assert!(!player.apply_fence_shock(0.5));
    assert!((player.health() - 1.5).abs() < 1.0e-6);

    for _ in 0..44 {
        step_player(&mut player, &PlayerInput::default());
    }

    assert!(!player.apply_fence_shock(0.5));

    step_player(&mut player, &PlayerInput::default());
    assert!(player.apply_fence_shock(0.5));
    assert!((player.health() - 1.0).abs() < 1.0e-6);
}

#[test]
fn heal_fraction_restores_clamped_health() {
    let mut player = player_at(WorldVector::ZERO, 0.0);

    player.apply_damage(0.5);
    player.heal_fraction(0.01);
    assert!((player.health() - 0.51).abs() < 1.0e-6);
    player.heal_fraction(2.0);
    assert_eq!(player.health(), 1.0);
}
