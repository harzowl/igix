//! Unit tests for character orientation, patrol, vehicle, rotating and turret motion.

use std::collections::HashMap;
use std::sync::Arc;

use igix_core::RenderPosition;
use igix_mission::MotionAxes;
use igix_qvm::{RecordedCall, Value};

use super::{
    CharacterBehavior, CharacterOverride, DynamicPlacement, PatrolBehavior, PatrolLeg,
    PlacementBehavior, RotatingBehavior, SceneDynamics, TurretBehavior,
};
use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};
use crate::model::{AnimationClip, AnimationEvent, AnimationSet, RawVector, RootKey};

/// Builds one render-local position from scalar components.
mod extra;

fn position(x: f32, y: f32, z: f32) -> RenderPosition {
    RenderPosition { x, y, z }
}

/// Builds one identity placement at the supplied render-local origin.
fn placement(index: usize, x: f32, z: f32, behavior: PlacementBehavior) -> DynamicPlacement {
    DynamicPlacement {
        placement_index: index,
        raw_task_index: index,
        kind: crate::model::PlacementKind::RigidObject,
        initial: SceneTransform {
            translation: position(x, 0.0, z),
            rotation: SceneRotation::identity(),
        },
        behavior,
    }
}

/// Builds one zero-acceleration rotating behavior around the raw Z axis.
fn rotating_behavior(velocity_z: f32, acceleration_z: f32) -> PlacementBehavior {
    PlacementBehavior::Rotating {
        behavior: RotatingBehavior {
            velocity: MotionAxes {
                x: 0.0,
                y: 0.0,
                z: velocity_z,
            },
            acceleration: MotionAxes {
                x: 0.0,
                y: 0.0,
                z: acceleration_z,
            },
        },
    }
}

/// Builds one character behavior with no skin attached.
fn character(patrol: Option<PatrolBehavior>) -> PlacementBehavior {
    PlacementBehavior::Character {
        behavior: CharacterBehavior {
            mesh_index: 0,
            skeleton_index: 0,
            clip_id: 0,
            phase: 0.0,
            patrol,
            runtime_parent: None,
            runtime_parent_lag: false,
        },
    }
}

/// Rotates the engine +X unit vector by one quaternion.
fn forward_x(rotation: SceneRotation) -> (f32, f32) {
    let rotated = rotation.rotate_position(position(1.0, 0.0, 0.0));

    (rotated.x, rotated.z)
}

/// Rotates the character model's local -Z forward axis into world X/Z.
fn model_forward(rotation: SceneRotation) -> (f32, f32) {
    let rotated = rotation.rotate_direction(SceneDirection::horizontal(0.0, -1.0));

    (rotated.x, rotated.z)
}

/// Builds one cyclic clip emitting one event at the half-second mark.
fn event_clip(trigger_id: i32) -> AnimationClip {
    AnimationClip {
        duration: 1.0,
        cyclic: true,
        root_keys: Vec::<RootKey>::new(),
        tracks: Vec::new(),
        events: vec![AnimationEvent {
            trigger_id,
            reserved: 0,
            time: 0.5,
            offset: RawVector {
                x: 4096.0,
                y: 0.0,
                z: 0.0,
            },
        }],
    }
}

/// Builds one character dynamics set with authored and override test clips.
fn event_dynamics(clips: HashMap<i32, AnimationClip>, x: f32) -> SceneDynamics {
    let set = AnimationSet {
        skeleton_id: 1,
        parents: Vec::new(),
        rest_translations: Vec::new(),
        clips,
    };
    let behavior = PlacementBehavior::Character {
        behavior: CharacterBehavior {
            mesh_index: 0,
            skeleton_index: 0,
            clip_id: 2,
            phase: 0.0,
            patrol: None,
            runtime_parent: None,
            runtime_parent_lag: false,
        },
    };

    SceneDynamics {
        animation_sets: vec![Arc::new(set)],
        placements: vec![placement(3, x, 0.0, behavior)],
        ..SceneDynamics::default()
    }
}

/// Samples one single-placement dynamics set at a time and viewer position.
fn sample_one(
    behavior: PlacementBehavior,
    time: f32,
    viewer: RenderPosition,
) -> crate::DynamicPlacementUpdate {
    let dynamics = SceneDynamics {
        placements: vec![placement(0, 0.0, 0.0, behavior)],
        ..SceneDynamics::default()
    };

    dynamics
        .sample(time, viewer)
        .into_iter()
        .next()
        .expect("placement update")
}

#[test]
fn stationary_character_keeps_authored_orientation() {
    let update = sample_one(character(None), 0.0, position(0.0, 0.0, 4.0));
    let (x, z) = model_forward(update.transform.rotation);

    assert!(x.abs() < 1.0e-4);
    assert!((z + 1.0).abs() < 1.0e-4);
}

#[test]
fn patrol_follows_authored_waypoint_legs_and_turns_without_jump() {
    let patrol = PatrolBehavior {
        legs: vec![
            PatrolLeg {
                start: position(0.0, 0.0, 0.0),
                end: position(2.0, 0.0, 0.0),
                speed: 1.0,
            },
            PatrolLeg {
                start: position(2.0, 0.0, 0.0),
                end: position(0.0, 0.0, 0.0),
                speed: 1.0,
            },
        ],
    };
    let behavior = character(Some(patrol));
    let dynamics = SceneDynamics {
        placements: vec![placement(0, 0.0, 0.0, behavior)],
        ..SceneDynamics::default()
    };
    let origin = position(0.0, 0.0, 0.0);
    let start = dynamics.sample(0.0, origin);
    let forward = dynamics.sample(1.0, origin);
    let back = dynamics.sample(3.0, origin);

    assert!(start[0].transform.translation.x.abs() < 1.0e-5);
    assert!((forward[0].transform.translation.x - 1.0).abs() < 1.0e-4);
    assert!((back[0].transform.translation.x - 1.0).abs() < 1.0e-4);
    assert!(back[0].transform.rotation.y.abs() > 0.5);
}

#[test]
fn sampling_leaves_vehicle_and_train_motion_to_the_runtime() {
    let dynamics = SceneDynamics {
        placements: vec![
            placement(0, 0.0, 0.0, PlacementBehavior::Vehicle),
            placement(1, 3.0, 0.0, PlacementBehavior::Train),
        ],
        ..SceneDynamics::default()
    };
    let updates = dynamics.sample(3.0, position(0.0, 0.0, 0.0));

    assert!(updates.is_empty());
}

#[test]
fn rotating_object_integrates_velocity_and_acceleration() {
    let behavior = rotating_behavior(0.0, 90.0);
    let update = sample_one(behavior, 2.0, position(0.0, 0.0, 0.0));
    let (x, z) = forward_x(update.transform.rotation);

    assert!((x + 1.0).abs() < 1.0e-3);
    assert!(z.abs() < 1.0e-3);
}

#[test]
fn rotating_object_uses_runtime_active_clock_override() {
    let behavior = rotating_behavior(90.0, 0.0);
    let dynamics = SceneDynamics {
        placements: vec![placement(7, 0.0, 0.0, behavior)],
        ..SceneDynamics::default()
    };
    let times = HashMap::from([(7, 1.0)]);
    let updates = dynamics.sample_for_render_with_runtime_times(
        0.0,
        5.0,
        position(0.0, 0.0, 0.0),
        &HashMap::new(),
        &HashMap::new(),
        &times,
        |_, _| true,
    );

    assert_eq!(updates.len(), 1);
    assert_eq!(
        updates[0].transform.rotation,
        dynamics.sample(1.0, position(0.0, 0.0, 0.0))[0]
            .transform
            .rotation
    );
}

#[test]
fn turret_clamps_yaw_to_its_sideways_limit() {
    let behavior = PlacementBehavior::Turret {
        behavior: TurretBehavior {
            initial_yaw: 0.0,
            yaw_limit: std::f32::consts::FRAC_PI_6,
            pitch_min: 0.0,
            pitch_max: 0.0,
        },
    };
    let update = sample_one(behavior, 0.0, position(0.0, 0.0, -5.0));
    let (x, z) = forward_x(update.transform.rotation);

    assert!((x - 30.0_f32.to_radians().cos()).abs() < 1.0e-4);
    assert!((z + 0.5).abs() < 1.0e-4);
}

#[test]
fn turret_clamps_pitch_to_authored_up_and_down_limits() {
    let behavior = PlacementBehavior::Turret {
        behavior: TurretBehavior {
            initial_yaw: 0.0,
            yaw_limit: std::f32::consts::FRAC_PI_6,
            pitch_min: -15.0_f32.to_radians(),
            pitch_max: std::f32::consts::FRAC_PI_6,
        },
    };
    let up = sample_one(behavior.clone(), 0.0, position(5.0, 5.0, 0.0));
    let up_forward = up
        .transform
        .rotation
        .rotate_position(position(1.0, 0.0, 0.0));
    let down = sample_one(behavior, 0.0, position(5.0, -5.0, 0.0));
    let down_forward = down
        .transform
        .rotation
        .rotate_position(position(1.0, 0.0, 0.0));

    assert!((up_forward.y - 0.5).abs() < 1.0e-4);
    assert!((down_forward.y + 15.0_f32.to_radians().sin()).abs() < 1.0e-4);
}

#[test]
fn turret_preserves_signed_pitch_bounds_below_horizon() {
    let behavior = PlacementBehavior::Turret {
        behavior: TurretBehavior {
            initial_yaw: 0.0,
            yaw_limit: std::f32::consts::PI,
            pitch_min: -90.0_f32.to_radians(),
            pitch_max: -10.0_f32.to_radians(),
        },
    };
    let update = sample_one(behavior, 0.0, position(5.0, 0.0, 0.0));
    let forward = update
        .transform
        .rotation
        .rotate_position(position(1.0, 0.0, 0.0));

    assert!((forward.y + 10.0_f32.to_radians().sin()).abs() < 1.0e-4);
}

#[test]
fn character_without_skin_still_samples_an_update() {
    let update = sample_one(character(None), 5.0, position(0.0, 0.0, 0.0));

    assert!(update.sections.is_empty());
    assert_eq!(update.placement_index, 0);
}

#[test]
fn sample_interval_emits_character_clip_events_at_transformed_offsets() {
    let dynamics = event_dynamics(HashMap::from([(2, event_clip(1010))]), 2.0);
    let updates = dynamics.sample_interval(0.0, 0.6, position(0.0, 0.0, 0.0));
    let events = &updates[0].animation_events;

    assert_eq!(updates[0].placement_index, 3);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].trigger_id, 1010);
    assert!((events[0].position.x - 3.0).abs() < 1.0e-5);
    assert_eq!(events[0].clip_time, 0.5);
}

#[test]
fn clip_override_switches_character_events_when_clip_exists() {
    let dynamics = event_dynamics(
        HashMap::from([(2, event_clip(1010)), (4, event_clip(2020))]),
        0.0,
    );
    let overrides = HashMap::from([(
        3,
        CharacterOverride {
            clip_id: Some(4),
            ..CharacterOverride::default()
        },
    )]);
    let updates = dynamics.sample_with_overrides(0.0, 0.6, position(0.0, 0.0, 0.0), &overrides);

    assert_eq!(updates[0].animation_events[0].trigger_id, 2020);
}

/// Builds one scripted clip-time override map for placement three.
fn clip_time_overrides(clip_time: f32) -> HashMap<usize, CharacterOverride> {
    HashMap::from([(
        3,
        CharacterOverride {
            clip_id: Some(2),
            clip_time: Some(clip_time),
            apply_root_motion: true,
            ..CharacterOverride::default()
        },
    )])
}

#[test]
fn clip_time_override_samples_events_over_the_clip_interval() {
    let dynamics = event_dynamics(HashMap::from([(2, event_clip(1010))]), 0.0);
    let active = clip_time_overrides(0.55);
    let updates = dynamics.sample_with_overrides(4.0, 4.1, position(0.0, 0.0, 0.0), &active);

    assert_eq!(updates[0].animation_events.len(), 1);
    assert_eq!(updates[0].animation_events[0].trigger_id, 1010);

    let quiet = clip_time_overrides(0.1);
    let updates = dynamics.sample_with_overrides(4.0, 4.1, position(0.0, 0.0, 0.0), &quiet);

    assert!(updates[0].animation_events.is_empty());
}

#[test]
fn character_override_applies_translation_and_forward_direction() {
    let dynamics = event_dynamics(HashMap::from([(2, event_clip(1010))]), 0.0);
    let overrides = HashMap::from([(
        3,
        CharacterOverride {
            translation: Some(position(5.0, 1.0, -2.0)),
            facing: Some(SceneDirection::horizontal(1.0, 0.0)),
            clip_id: None,
            clip_time: None,
            apply_root_motion: false,
            lock_transform: false,
        },
    )]);
    let updates = dynamics.sample_with_overrides(0.0, 0.0, position(0.0, 0.0, 0.0), &overrides);
    let transform = updates[0].transform;
    let (x, z) = model_forward(transform.rotation);

    assert_eq!(transform.translation, position(5.0, 1.0, -2.0));
    assert!((x - 1.0).abs() < 1.0e-5);
    assert!(z.abs() < 1.0e-5);
}

#[test]
fn attachment_follows_dynamic_parent_transform() {
    let rotating = rotating_behavior(90.0, 0.0);
    let local_translation = position(1.0, 0.0, 0.0);
    let local_rotation = SceneRotation::identity();
    let attachment = PlacementBehavior::Attachment {
        parent_index: 0,
        local_translation,
        local_rotation,
        door: None,
        rudder: None,
        gear: None,
        cockpit: None,
        hatch: None,
    };
    let dynamics = SceneDynamics {
        placements: vec![
            placement(0, 0.0, 0.0, rotating),
            placement(1, 1.0, 0.0, attachment),
        ],
        ..SceneDynamics::default()
    };
    let updates = dynamics.sample(1.0, position(0.0, 0.0, 0.0));
    let parent = updates
        .iter()
        .find(|update| update.placement_index == 0)
        .expect("parent update");
    let child = updates
        .iter()
        .find(|update| update.placement_index == 1)
        .expect("attachment update");

    assert_ne!(parent.transform, dynamics.placements[0].initial);
    assert_eq!(
        child.transform,
        parent.transform.compose(local_translation, local_rotation)
    );
}

#[test]
fn render_sampling_culls_rejected_character_poses_and_omits_events() {
    let clips = HashMap::from([(2, event_clip(2020))]);
    let dynamics = event_dynamics(clips, 5.0);
    let overrides = HashMap::new();
    let mut rejected = Vec::new();
    let updates = dynamics.sample_for_render(
        0.0,
        0.6,
        position(0.0, 0.0, 0.0),
        &overrides,
        |index, transform| {
            rejected.push((index, transform.translation));

            false
        },
    );

    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].0, 3);
    assert_rejected_render_updates(&updates);

    let mut kept = Vec::new();
    let updates =
        dynamics.sample_for_render(0.0, 0.6, position(0.0, 0.0, 0.0), &overrides, |index, _| {
            kept.push(index);

            true
        });

    assert_eq!(kept, vec![3]);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].placement_index, 3);
    assert_eq!(updates[0].animation_events.len(), 1);
}

/// Asserts one sampled update keeps placement three without geometry or events.
fn assert_rejected_render_updates(updates: &[crate::dynamics::DynamicPlacementUpdate]) {
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].placement_index, 3);
    assert!(updates[0].sections.is_empty());
    assert!(updates[0].section_normals.is_empty());
    assert!(updates[0].animation_events.is_empty());
}
