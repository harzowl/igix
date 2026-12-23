//! Motion metadata, vehicle, turret and patrol extraction tests.

use igix_qvm::{RecordedCall, Value};

use super::static_model_motion::vehicle_control_fields;
use super::{extract_with, float, ident, int, string, task_call};
use crate::{
    MotionAxes, RotatingObjectMotion, StaticModelKind, StaticModelMotion, TurretMotion,
    VehicleMotion,
};

fn oriented_fields() -> Vec<Value> {
    vec![
        float(1.0),
        float(2.0),
        float(3.0),
        int(0),
        int(0),
        float(0.5),
    ]
}

fn rotating_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string(model),
        string(""),
        float(0.0),
        float(0.0),
        float(90.0),
        float(0.0),
        float(0.0),
        float(5.0),
        ident("FALSE"),
        string("1"),
    ]);

    task_call("RotatingObject", -1, fields)
}

fn stationary_gun_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string(model),
        string("WEAPON_ID_M2HB"),
        float(25.0),
        float(-25.0),
        float(60.0),
        int(-1),
    ]);

    task_call("StationaryGun", -1, fields)
}

fn ai_gun_holder_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string(model),
        float(180.0),
        float(360.0),
        float(20.0),
        string("1"),
        string("0"),
    ]);

    task_call("AIStationaryGunHolder", -1, fields)
}

#[test]
fn extracts_rotating_and_turret_motion_fields() {
    let data = extract_with(vec![
        rotating_call("436_02_1"),
        stationary_gun_call("123_02_1"),
        ai_gun_holder_call("456_11_1"),
    ])
    .expect("motion model extraction");

    assert_eq!(data.model_state.static_models.len(), 3);
    assert_eq!(
        data.model_state.static_models[0].kind,
        StaticModelKind::RotatingObject
    );
    assert_eq!(
        data.model_state.static_models[0].motion,
        StaticModelMotion::Rotating {
            motion: RotatingObjectMotion {
                velocity: MotionAxes {
                    x: 0.0,
                    y: 0.0,
                    z: 90.0,
                },
                acceleration: MotionAxes {
                    x: 0.0,
                    y: 0.0,
                    z: 5.0,
                },
                sound_name: String::new(),
                destructable: false,
                on_expression: "1".to_owned(),
            }
        }
    );
    assert_turret_and_holder_motion(&data);
}

/// Asserts extracted turret and gun-holder motion fields.
fn assert_turret_and_holder_motion(data: &crate::MissionData) {
    assert_eq!(
        data.model_state.static_models[1].kind,
        StaticModelKind::StationaryGun
    );
    assert!(matches!(
        &data.model_state.static_models[1].motion,
        StaticModelMotion::Turret {
            motion: TurretMotion {
                max_sideways_degrees: 60.0,
                ..
            }
        }
    ));
    assert_eq!(
        data.model_state.static_models[2].kind,
        StaticModelKind::AiStationaryGunHolder
    );
    assert_eq!(data.model_state.static_models[2].model, "456_11_1");

    let StaticModelMotion::Turret { motion } = &data.model_state.static_models[2].motion else {
        panic!("AI gun holder turret motion expected");
    };
    assert_eq!(motion.on_expression, "1");
    assert_eq!(motion.team_expression, "0");
    assert_eq!(motion.max_up_degrees, None);
    assert_eq!(motion.max_down_degrees, None);
}

#[test]
fn extracts_vehicle_motion_from_shared_vehicle_fields() {
    let mut fields = oriented_fields();

    fields.extend([
        float(1.5),
        float(0.0),
        float(0.0),
        float(0.0),
        string("622_01_1"),
    ]);
    fields.extend(vehicle_control_fields());

    let data = extract_with(vec![task_call("Car", -1, fields)]).expect("vehicle extraction");

    assert_eq!(data.model_state.static_models[0].kind, StaticModelKind::Car);
    assert_eq!(
        data.model_state.static_models[0].motion,
        StaticModelMotion::Vehicle {
            motion: VehicleMotion {
                original_thrust: 1.5,
                speed: MotionAxes {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                options: crate::VehicleOptions {
                    force_z: false,
                    collision_detection: true,
                    open_door: String::new(),
                    can_fire: String::new(),
                    play_sound: String::new(),
                    gear: false,
                    canopy: false,
                    viewcone_alpha_degrees: 45.0,
                    viewcone_gamma_degrees: 60.0,
                    viewcone_length_metres: 15.0,
                },
            }
        }
    );
}

#[test]
fn extracts_patrol_paths_commands_and_human_ai() {
    let data = extract_with(vec![
        task_call("PatrolPath", 3030, Vec::new()),
        task_call("PatrolPathCommand", -1, vec![int(2), int(63)]),
        task_call("HumanAI", 3091, vec![string("AITYPE_PATROL_AK"), int(13)]),
    ])
    .expect("patrol extraction");

    assert_eq!(data.model_state.patrol_paths.len(), 1);
    assert_eq!(data.model_state.patrol_paths[0].header.task_id, 3030);
    assert_eq!(data.model_state.patrol_commands.len(), 1);
    assert_eq!(data.model_state.patrol_commands[0].command, 2);
    assert_eq!(data.model_state.patrol_commands[0].parameter, 63);
    assert_eq!(data.model_state.human_ai.len(), 1);
    assert_eq!(data.model_state.human_ai[0].ai_type, "AITYPE_PATROL_AK");
    assert_eq!(data.model_state.human_ai[0].graph_id, 13);
}
