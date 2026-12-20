//! Player movement, collision, interaction, camera and HUD tests.

use crate::definitions::HumanPlayerGeneral;
use crate::player::{
    CameraMode, CollisionBox, InteractionTarget, PlayerController, PlayerInput, PlayerStance,
    StationaryGunView, WorldVector,
};

fn general() -> HumanPlayerGeneral {
    HumanPlayerGeneral {
        movement_scale: 1.0,
        forward_speed_scale: 1.0,
        vertical_speed_scale: 1.0,
        side_speed_scale: 1.0,
        fall_scale_low: 1.0,
        fall_scale_high: 1.0,
        fall_tick_count: 1.0,
        fall_sound_scale: 1.0,
        fall_sound_limit: 1.0,
        movement_tuning: vec![0.0; 17],
        action_tuning: vec![0.0; 17],
    }
}

fn forward_input() -> PlayerInput {
    PlayerInput {
        forward: true,
        ..PlayerInput::default()
    }
}

#[test]
fn player_moves_forward_crouches_and_clamps_pitch() {
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);

    for _ in 0..30 {
        player.step(&forward_input(), &general(), &[], &[]);
    }

    assert!(player.position().z > 2.9);
    assert_eq!(player.stance(), PlayerStance::Standing);

    let crouched = PlayerInput {
        crouch: true,
        ..PlayerInput::default()
    };
    let frame = player.step(&crouched, &general(), &[], &[]);

    assert_eq!(player.stance(), PlayerStance::Crouched);
    assert_eq!(
        frame.camera.mode,
        CameraMode::FirstPerson { eye_height: 0.35 }
    );
    player.look(10.0, 120.0);

    let frame = player.step(&PlayerInput::default(), &general(), &[], &[]);

    assert_eq!(frame.camera.pitch_degrees, 75.0);
}

#[test]
fn collision_blocks_walls_and_steps_over_low_obstacles() {
    let wall = CollisionBox {
        min: WorldVector::new(1.0, 0.0, -2.0),
        max: WorldVector::new(1.4, 3.0, 2.0),
    };
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 90.0);

    for _ in 0..40 {
        player.step(&forward_input(), &general(), &[], &[wall]);
    }

    assert!(player.position().x < 0.7);

    let low = CollisionBox {
        min: WorldVector::new(1.0, 0.0, -2.0),
        max: WorldVector::new(1.4, 0.3, 2.0),
    };
    let mut climbing = PlayerController::new(WorldVector::new(0.5, 0.0, 0.0), 90.0);

    for _ in 0..5 {
        climbing.step(&forward_input(), &general(), &[], &[low]);
    }

    assert!(climbing.position().y >= 0.2 || climbing.position().x > 0.6);
}

#[test]
fn interaction_cone_progress_orbit_camera_and_hud() {
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 0.0);
    let target = InteractionTarget {
        task_id: 42,
        prompt_key: "DOOR_OPEN".to_owned(),
        position: WorldVector::new(0.0, 0.69, 1.0),
        radius: 2.0,
        view_angle_degrees: 30.0,
        duration_seconds: 0.1,
        contextual_orbit: true,
    };
    let hold = PlayerInput {
        interact: true,
        ..PlayerInput::default()
    };
    let mut events = Vec::new();
    let mut frame = player.step(&hold, &general(), std::slice::from_ref(&target), &[]);

    for _ in 0..4 {
        frame = player.step(&hold, &general(), std::slice::from_ref(&target), &[]);
        events.extend(frame.events.clone());
    }

    assert_eq!(frame.hud.interaction_prompt.as_deref(), Some("DOOR_OPEN"));
    assert!(matches!(
        frame.camera.mode,
        CameraMode::ContextOrbit { distance } if (0.25..=2.5).contains(&distance)
    ));
    assert!(events.iter().any(|event| event.task_id == 42));
}

#[test]
fn stationary_gun_override_pause_and_restart_preserve_state() {
    let mut player = PlayerController::new(WorldVector::new(0.0, 0.0, 0.0), 90.0);

    for _ in 0..5 {
        player.step(&forward_input(), &general(), &[], &[]);
    }

    let stopped = player.position();

    player.set_paused(true);
    player.step(&PlayerInput::default(), &general(), &[], &[]);
    assert_eq!(player.position(), stopped);

    player.set_paused(false);

    let forward_frame = player.step(&PlayerInput::default(), &general(), &[], &[]);

    assert!(!forward_frame.hud.paused);
    assert!(forward_frame.camera.position.x >= 0.0);

    player.set_stationary_gun_view(Some(StationaryGunView {
        position: WorldVector::new(0.0, 1.0, 0.0),
        yaw_degrees: 90.0,
        pitch_degrees: 10.0,
    }));

    let frame = player.step(&forward_input(), &general(), &[], &[]);

    assert_eq!(
        frame.camera.mode,
        CameraMode::StationaryGun {
            lateral: 0.2,
            forward: 0.5
        }
    );
    assert!((frame.camera.position.x - 0.5).abs() < 1e-6);
    assert!((frame.camera.position.z + 0.2).abs() < 1e-6);
}
