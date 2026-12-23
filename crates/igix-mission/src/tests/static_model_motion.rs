//! Character, vehicle, train and spline task projection tests.

use igix_qvm::{RecordedCall, Value};

use crate::{CharacterRig, StaticModelKind};

use super::static_objects::orientation_values;
use super::{extract_with, float, ident, int, string, task_call};

fn spline_object_call() -> RecordedCall {
    let mut fields = vec![
        ident("TRUE"),
        ident("FALSE"),
        ident("FALSE"),
        ident("FALSE"),
        int(20),
        int(0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(std::f32::consts::PI),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
        float(0.0),
    ];

    fields.extend([Value::Unit, Value::Unit]);

    task_call("SplineObj", -1, fields)
}

fn character_call(type_name: &str, model: &str, gamma: f32) -> RecordedCall {
    task_call(
        type_name,
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(gamma),
            string(model),
            int(1),
            int(1),
            int(2),
            Value::Unit,
            Value::Unit,
        ],
    )
}

fn vehicle_call(type_name: &str, model: &str) -> RecordedCall {
    let mut fields = vec![float(1.0), float(2.0), float(3.0)];

    fields.extend(orientation_values());
    fields.extend([
        float(1.5),
        float(0.0),
        float(0.0),
        float(0.0),
        string(model),
    ]);

    if type_name == "Plane" {
        fields.extend([
            ident("FALSE"),
            ident("FALSE"),
            ident("TRUE"),
            ident("FALSE"),
            string(""),
        ]);
    } else {
        fields.extend(vehicle_control_fields());
    }

    task_call(type_name, -1, fields)
}

/// Returns shared car/helicopter motion-only fields after the common prefix.
pub(super) fn vehicle_control_fields() -> Vec<Value> {
    vec![
        ident("TRUE"),
        ident("FALSE"),
        string(""),
        string(""),
        string(""),
        float(45.0),
        float(60.0),
        float(15.0),
    ]
}

fn train_call(model: &str) -> RecordedCall {
    task_call(
        "Train",
        -1,
        vec![
            float(12.5),
            float(0.5),
            int(1500),
            string(model),
            float(0.05),
            float(200.0),
            ident("FALSE"),
            float(0.25),
            float(0.5),
            string("TRIGGER"),
        ],
    )
}

fn waypoint_call() -> RecordedCall {
    let mut fields = vec![int(0), int(0), float(std::f32::consts::PI)];

    fields.extend([float(100.0), float(200.0), float(300.0)]);
    fields.extend([
        string(""),
        string("320_02_1"),
        int(20),
        ident("FALSE"),
        ident("FALSE"),
        ident("FALSE"),
    ]);

    task_call("SplineObjWaypoint", 400, fields)
}

#[test]
fn extracts_character_vehicle_holder_and_train_families() {
    let data = extract_with(vec![
        character_call("HumanSoldier", "000_01_1", 1.25),
        character_call("HumanSoldierFemale", "012_01_1", -0.5),
        character_call("HumanSoldierRPG", "013_01_1", 2.0),
        vehicle_call("Car", "622_01_1"),
        vehicle_call("Heli", "709_01_1"),
        vehicle_call("Plane", "702_02_1"),
        train_call("609_01_1"),
    ])
    .expect("dynamic model family extraction");

    assert_eq!(data.model_state.static_models.len(), 6);
    assert_character_models(&data);
    assert_vehicle_models(&data);
    assert_train_parameters(&data);
}

/// Asserts extracted human-soldier kinds, orientation and rig binding.
fn assert_character_models(data: &crate::MissionData) {
    let models = &data.model_state.static_models;

    assert_eq!(models[0].kind, StaticModelKind::HumanSoldier);
    assert_eq!(models[0].orientation.third, 1.25);
    assert_eq!(
        models[0].rig,
        Some(CharacterRig {
            skeleton_id: 1,
            stand_animation: 2,
            team: 1,
        })
    );
    assert_eq!(models[1].kind, StaticModelKind::HumanSoldierFemale);
    assert_eq!(models[2].kind, StaticModelKind::HumanSoldierRpg);
}

/// Asserts extracted car, helicopter and plane placement fields.
fn assert_vehicle_models(data: &crate::MissionData) {
    let models = &data.model_state.static_models;

    assert_eq!(models[3].kind, StaticModelKind::Car);
    assert_eq!(models[3].model, "622_01_1");
    assert_eq!(models[3].orientation.third, 0.5);
    assert_eq!(models[3].rig, None);
    assert_eq!(models[4].kind, StaticModelKind::Heli);
    assert_eq!(models[5].kind, StaticModelKind::Plane);
}

/// Asserts extracted train consist parameter fields.
fn assert_train_parameters(data: &crate::MissionData) {
    assert_eq!(data.model_state.trains.len(), 1);

    let parameters = &data.model_state.trains[0].parameters;

    assert_eq!(parameters.track_position, 12.5);
    assert_eq!(parameters.original_thrust, 0.5);
    assert_eq!(parameters.railroad_task_id, 1500);
    assert_eq!(parameters.model, "609_01_1");
    assert_eq!(parameters.thrust_step, 0.05);
    assert_eq!(parameters.max_speed, 200.0);
    assert_eq!(parameters.displacement_x, 0.25);
    assert_eq!(parameters.displacement_y, 0.5);
    assert_eq!(data.model_state.trains[0].play_sound, "TRIGGER");
}

#[test]
fn extracts_spline_objects_and_waypoints_in_task_order() {
    let data =
        extract_with(vec![waypoint_call(), spline_object_call()]).expect("spline extraction");

    assert_eq!(data.effect_state.spline_objects.len(), 1);

    let spline = &data.effect_state.spline_objects[0];
    assert!(spline.linear_segments);
    assert!(!spline.display_waypoints);
    assert_eq!(spline.matrices_per_segment, 20);
    assert_eq!(spline.collision_lod, 0);
    assert_eq!(spline.gamma, std::f32::consts::PI);
    assert_eq!(spline.dirlight_angular_effect.blue, 0.0);
    assert_eq!(spline.dirlight_ambient_effect.red, 0.0);
    assert_eq!(data.effect_state.spline_waypoints.len(), 1);
    assert!(
        data.effect_state.spline_waypoints[0]
            .waypoint_model
            .is_empty()
    );
    assert_eq!(data.effect_state.spline_waypoints[0].position.x, 100.0);
    assert_eq!(
        data.effect_state.spline_waypoints[0].segment_model,
        "320_02_1"
    );
    assert_eq!(data.effect_state.spline_waypoints[0].sample_count, 20);
}
