//! Unit tests for look aiming, patrol, vehicle, rotating and turret motion.

use std::collections::HashMap;
use std::sync::Arc;

use igix_core::RenderPosition;
use igix_mission::MotionAxes;
use igix_qvm::{RecordedCall, Value};

use super::{
    CharacterBehavior, CharacterOverride, DynamicPlacement, PatrolBehavior, PatrolLeg,
    PlacementBehavior, RotatingBehavior, SceneDynamics, TurretBehavior, VehicleBehavior,
};
use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};
use crate::model::{AnimationClip, AnimationEvent, AnimationSet, RawVector, RootKey};

/// Builds one render-local position from scalar components.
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

/// Builds one character behavior with no skin attached.
fn character(patrol: Option<PatrolBehavior>, look_aim: bool) -> PlacementBehavior {
    PlacementBehavior::Character {
        behavior: CharacterBehavior {
            mesh_index: 0,
            skeleton_index: 0,
            clip_id: 0,
            phase: 0.0,
            patrol,
            look_aim,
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
            look_aim: false,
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
fn look_aim_turns_stationary_character_toward_viewer() {
    let update = sample_one(character(None, true), 0.0, position(0.0, 0.0, 4.0));
    let (x, z) = model_forward(update.transform.rotation);

    assert!(x.abs() < 1.0e-4);
    assert!((z - 1.0).abs() < 1.0e-4);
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
    let behavior = character(Some(patrol), false);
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
fn vehicle_moves_along_forward_axis_at_thrust_speed() {
    let behavior = PlacementBehavior::Vehicle {
        behavior: VehicleBehavior {
            forward_x: 0.0,
            forward_z: 1.0,
            speed: 2.0,
        },
    };
    let update = sample_one(behavior, 3.0, position(0.0, 0.0, 0.0));

    assert!((update.transform.translation.z - 6.0).abs() < 1.0e-4);
    assert_eq!(update.transform.rotation, SceneRotation::identity());
}

#[test]
fn rotating_object_integrates_velocity_and_acceleration() {
    let behavior = PlacementBehavior::Rotating {
        behavior: RotatingBehavior {
            velocity: MotionAxes {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            acceleration: MotionAxes {
                x: 0.0,
                y: 0.0,
                z: 90.0,
            },
        },
    };
    let update = sample_one(behavior, 2.0, position(0.0, 0.0, 0.0));
    let (x, z) = forward_x(update.transform.rotation);

    assert!((x + 1.0).abs() < 1.0e-3);
    assert!(z.abs() < 1.0e-3);
}

#[test]
fn turret_clamps_yaw_to_its_sideways_limit() {
    let behavior = PlacementBehavior::Turret {
        behavior: TurretBehavior {
            initial_yaw: 0.0,
            yaw_limit: std::f32::consts::FRAC_PI_6,
        },
    };
    let update = sample_one(behavior, 0.0, position(0.0, 0.0, -5.0));
    let (x, z) = forward_x(update.transform.rotation);

    assert!((x - 30.0_f32.to_radians().cos()).abs() < 1.0e-4);
    assert!((z + 0.5).abs() < 1.0e-4);
}

#[test]
fn character_without_skin_still_samples_an_update() {
    let update = sample_one(character(None, false), 5.0, position(0.0, 0.0, 0.0));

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

#[test]
fn character_override_applies_translation_and_forward_direction() {
    let dynamics = event_dynamics(HashMap::from([(2, event_clip(1010))]), 0.0);
    let overrides = HashMap::from([(
        3,
        CharacterOverride {
            translation: Some(position(5.0, 1.0, -2.0)),
            facing: Some(SceneDirection::horizontal(1.0, 0.0)),
            clip_id: None,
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
    let vehicle = PlacementBehavior::Vehicle {
        behavior: VehicleBehavior {
            forward_x: 1.0,
            forward_z: 0.0,
            speed: 2.0,
        },
    };
    let attachment = PlacementBehavior::Attachment {
        parent_index: 0,
        local_translation: position(1.0, 0.0, 0.0),
        local_rotation: SceneRotation::identity(),
    };
    let dynamics = SceneDynamics {
        placements: vec![
            placement(0, 0.0, 0.0, vehicle),
            placement(1, 1.0, 0.0, attachment),
        ],
        ..SceneDynamics::default()
    };
    let updates = dynamics.sample(1.0, position(0.0, 0.0, 0.0));
    let parent = updates
        .iter()
        .find(|update| update.placement_index == 0)
        .expect("vehicle update");
    let child = updates
        .iter()
        .find(|update| update.placement_index == 1)
        .expect("attachment update");

    assert!((parent.transform.translation.x - 2.0).abs() < 1.0e-5);
    assert!((child.transform.translation.x - 3.0).abs() < 1.0e-5);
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
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].placement_index, 3);
    assert!(updates[0].sections.is_empty());
    assert!(updates[0].section_normals.is_empty());
    assert!(updates[0].animation_events.is_empty());

    let mut kept = Vec::new();
    let updates =
        dynamics.sample_for_render(0.0, 0.6, position(0.0, 0.0, 0.0), &overrides, |index, _| {
            kept.push(index);

            true
        });

    assert_eq!(kept, vec![3]);
    assert_eq!(updates[0].placement_index, 3);
    assert!(updates[0].animation_events.is_empty());
}

/// Builds one synthetic recorded callback with direct argument values.
fn recorded_call(name: &str, arguments: Vec<Value>) -> RecordedCall {
    RecordedCall {
        name: name.to_owned(),
        script: "test/script.qvm".to_owned(),
        pc: 4,
        arguments,
    }
}

/// Builds one `Task_New` recorded call for the conditional-container test.
fn task_new(task_id: i32, type_name: &str, trailing_unit: bool) -> RecordedCall {
    let mut arguments = vec![
        Value::Int { value: task_id },
        Value::String {
            text: type_name.to_owned(),
        },
        Value::String {
            text: String::new(),
        },
    ];

    if trailing_unit {
        arguments.push(Value::Unit);
    }

    recorded_call("Task_New", arguments)
}

#[test]
fn conditional_container_descendants_include_nested_raw_tasks() {
    let manifest = recorded_call(
        "DefineMission",
        vec![
            Value::Int { value: 1 },
            Value::String {
                text: "Mission".to_owned(),
            },
            Value::String {
                text: "Description".to_owned(),
            },
            Value::String {
                text: String::new(),
            },
            Value::Int { value: -1 },
            Value::String {
                text: "missions/location0/level1".to_owned(),
            },
            Value::String {
                text: "missions/location0/common".to_owned(),
            },
            Value::String {
                text: "missions/location0/level1".to_owned(),
            },
            Value::String {
                text: "location0".to_owned(),
            },
            Value::String {
                text: "level1".to_owned(),
            },
            Value::String {
                text: "mission1.spr".to_owned(),
            },
        ],
    );
    let calls = vec![
        manifest,
        task_new(30, "MysteryTask", false),
        task_new(11, "ConditionalContainer", true),
        task_new(10, "ConditionalContainer", true),
    ];
    let mission = igix_mission::MissionData::extract(&calls).expect("synthetic mission");
    let descendants = super::build::conditional_container_descendants(&mission);

    assert!(descendants.contains(&0));
    assert!(descendants.contains(&1));
    assert!(!descendants.contains(&2));
    assert_eq!(descendants.len(), 2);
}
