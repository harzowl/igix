//! Static object and spline task projection tests.

use igix_qvm::Value;

use super::{extract_with, float, ident, int, string, task_call};
use crate::{StaticModelKind, StaticModelMotion, TbaActivation};

pub(super) fn orientation_values() -> Vec<Value> {
    vec![int(0), int(0), float(0.5)]
}

fn oriented_fields() -> Vec<Value> {
    let mut fields = vec![float(1.0), float(2.0), float(3.0)];

    fields.extend(orientation_values());

    fields
}

fn explodable_fields(model: &str, destroyed: &str) -> Vec<Value> {
    let mut fields = oriented_fields();

    fields.extend([
        string(model),
        string(destroyed),
        float(1.0),
        float(2.5),
        float(1.5),
        float(3.0),
        float(0.5),
        int(4),
        int(2),
        string("external.boom"),
        string("explo_02_m"),
    ]);

    fields
}

mod fixtures;

pub(super) use fixtures::explode_call;

use fixtures::{
    alarm_control_call, alarm_light_call, cabinet_call, camera_call, camera_control_call,
    elevator_call, fence_call, generator_call, generic_pickup_call, generic_tba_call, radio_call,
    siren_call, switch_call, terminal_call, wire_call,
};

#[test]
fn extracts_static_object_task_families() {
    let data = extract_with(vec![
        fence_call(),
        wire_call(),
        switch_call(),
        terminal_call("252_01_1", "203_02_1"),
        explode_call(),
        camera_call(),
    ])
    .expect("static object extraction");

    assert_core_static_objects(&data);
    assert_explode_object_record(&data);
    assert_security_camera_record(&data);
}

/// Asserts extracted fence, wire, switch and terminal placement fields.
fn assert_core_static_objects(data: &crate::MissionData) {
    assert_eq!(data.static_state.fences.len(), 1);
    assert_eq!(data.static_state.fences[0].heading_model.model, "302_01_1");
    assert_eq!(data.static_state.fences[0].heading_model.gamma, 0.5);
    assert_eq!(data.static_state.wires.len(), 1);
    assert_eq!(data.static_state.wires[0].start.x, 1.0);
    assert_eq!(data.static_state.wires[0].stop.z, 7.0);
    assert_eq!(data.static_state.switches.len(), 1);
    assert!(!data.static_state.switches[0].initial_on);
    assert_eq!(data.static_state.switches[0].initial_model(), "202_01_1");
    assert_eq!(data.static_state.terminals.len(), 1);
    assert_eq!(
        data.static_state.terminals[0].body.destroyed_model,
        "203_02_1"
    );
}

/// Asserts every extracted explodable-object field on the sample task.
fn assert_explode_object_record(data: &crate::MissionData) {
    assert_eq!(data.effect_state.explode_objects.len(), 1);

    let details = &data.effect_state.explode_objects[0].destruction;

    assert_eq!(details.model, "203_01_1");
    assert_eq!(details.damage_scale, 1.0);
    assert_eq!(details.explosion_radius, 2.5);
    assert_eq!(details.explosion_falloff_radius, 1.5);
    assert_eq!(details.explosion_damage_scale, 3.0);
    assert_eq!(details.explosion_delay, 0.5);
    assert_eq!(details.explosion_fragments, 4);
    assert_eq!(details.explosion_fireballs, 2);
    assert_eq!(details.explosion_expression, "external.boom");
    assert_eq!(details.explosion_sound, "explo_02_m");
}

/// Asserts extracted security-camera holder and lens fields.
fn assert_security_camera_record(data: &crate::MissionData) {
    assert_eq!(data.effect_state.security_cameras.len(), 1);

    let body = &data.effect_state.security_cameras[0].camera_body;

    assert_eq!(body.holder_gamma, 0.75);
    assert_eq!(body.camera_gamma, 1.25);
    assert_eq!(body.camera_model, "313_02_1");
    assert_eq!(body.camera_destroyed_model, "313_03_1");
}

#[test]
fn extracts_additional_static_model_task_families() {
    let data = extract_with(vec![
        generator_call("201_01_1", "300_01_1"),
        alarm_control_call("300_01_1", ""),
        alarm_light_call(),
        cabinet_call(),
        elevator_call("200_01_1"),
        generic_pickup_call("139_02_1"),
        generic_tba_call("202_01_1", "", false),
        generic_tba_call("", "", true),
        radio_call("204_01_1", "204_02_1"),
        camera_control_call("300_01_1", ""),
        siren_call("310_01_1", ""),
    ])
    .expect("additional static model extraction");

    assert_eq!(data.model_state.static_models.len(), 11);
    assert_first_static_models(&data);
    assert_later_static_models(&data);
}

/// Asserts generator, alarm, cabinet, elevator and pickup static models.
fn assert_first_static_models(data: &crate::MissionData) {
    let models = &data.model_state.static_models;

    assert_eq!(models[0].kind, StaticModelKind::Generator);
    assert_eq!(models[0].model, "201_01_1");
    assert_eq!(models[1].kind, StaticModelKind::AlarmControl);
    assert_eq!(models[2].kind, StaticModelKind::AlarmLight);
    assert_eq!(models[2].model, "344_01_1");
    assert_eq!(models[3].kind, StaticModelKind::Cabinet);
    assert_eq!(models[3].model, "206_01_1");
    assert_eq!(models[3].orientation.third, -1.57);
    assert_eq!(models[4].kind, StaticModelKind::Elevator);
    assert_eq!(models[5].model, "139_02_1");
}

/// Asserts generic TBA, radio, camera-control and siren static models.
fn assert_later_static_models(data: &crate::MissionData) {
    let models = &data.model_state.static_models;

    assert_eq!(models[6].kind, StaticModelKind::GenericTba);
    assert_eq!(
        models[6].motion,
        StaticModelMotion::Tba {
            activation: TbaActivation {
                task_id: -1,
                activate_animation_id: 0,
                status_icon: "1".to_owned(),
                activate_radius_metres: None,
                task_id_to_place: None,
            },
        }
    );
    assert_eq!(models[7].kind, StaticModelKind::PlaceExplosiveTba);
    assert_eq!(
        models[7].motion,
        StaticModelMotion::Tba {
            activation: TbaActivation {
                task_id: -1,
                activate_animation_id: 0,
                status_icon: "1".to_owned(),
                activate_radius_metres: Some(6.8),
                task_id_to_place: Some(1610),
            },
        }
    );
    assert_eq!(models[8].model, "204_01_1");
    assert_eq!(models[9].kind, StaticModelKind::CameraControl);
    assert_eq!(models[10].model, "310_01_1");
}

#[test]
fn switch_initial_model_falls_back_when_preferred_is_empty() {
    let mut fields = oriented_fields();

    fields.extend([
        string("0"),
        ident("TRUE"),
        string(""),
        string(""),
        string("202_01_1"),
        string("202_02_1"),
        string("202_03_1"),
        ident("FALSE"),
    ]);

    let data = extract_with(vec![task_call("Switch", -1, fields)]).expect("switch extraction");

    assert_eq!(data.static_state.switches[0].initial_model(), "202_01_1");
}
