//! Static object and spline task projection tests.

use igix_qvm::{RecordedCall, Value};

use super::{extract_with, float, ident, int, string, task_call};
use crate::StaticModelKind;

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

fn generator_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("gen_run"),
        string("gen_stop"),
        string("external.power"),
        ident("FALSE"),
        float(0.0),
    ]);

    task_call("Generator", -1, fields)
}

fn alarm_control_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("external.alarm_on"),
        float(1.0),
        string("external.trigger"),
        string("external.alarm"),
    ]);

    task_call("AlarmControl", -1, fields)
}

fn terminal_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([string("external.terminal_on"), float(1.0)]);

    task_call("Terminal", -1, fields)
}

fn radio_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("radio0"),
        string("radio1"),
        string("radio2"),
        string("radio3"),
        string("radio_stop"),
        string("external.radio"),
    ]);

    task_call("Radio", -1, fields)
}

fn camera_control_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("external.camera_control_on"),
        float(1.0),
        string("SCamera_1.isOn"),
    ]);

    task_call("SCameraControl", -1, fields)
}

fn siren_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("siren_work"),
        string("siren_fault"),
        string("external.siren"),
    ]);

    task_call("Siren", -1, fields)
}

fn generic_tba_call(model: &str, destroyed: &str, placement: bool) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        ident("TRUE"),
        string("external.tba"),
        int(0),
        float(1.0),
        string("1"),
    ]);

    if placement {
        fields.extend([float(6.8), int(1610)]);

        task_call("PlaceExplosiveTBA", -1, fields)
    } else {
        task_call("GenericTBA", -1, fields)
    }
}

fn fence_call() -> RecordedCall {
    task_call(
        "Fence",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(0.5),
            string("302_01_1"),
            string(""),
        ],
    )
}

fn wire_call() -> RecordedCall {
    task_call(
        "Wire",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(9.0),
            float(8.0),
            float(7.0),
            string("320_01_1"),
        ],
    )
}

fn switch_call() -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string("1"),
        ident("FALSE"),
        string("234_01_1"),
        string("234_02_1"),
        string("202_01_1"),
        string("202_02_1"),
        string("202_03_1"),
        ident("FALSE"),
    ]);

    task_call("Switch", -1, fields)
}

pub(super) fn explode_call() -> RecordedCall {
    task_call(
        "ExplodeObject",
        -1,
        explodable_fields("203_01_1", "203_02_1"),
    )
}

fn camera_call() -> RecordedCall {
    let fields = vec![
        float(1.0),
        float(2.0),
        float(3.0),
        float(0.75),
        string("313_01_1"),
        float(-0.1),
        float(1.25),
        string("313_02_1"),
        string("313_03_1"),
        int(30),
        int(20),
        int(1),
        float(0.5),
        int(90),
        int(90),
        float(12.0),
        string("TRUE"),
    ];

    task_call("SCamera", 1301, fields)
}

fn generic_pickup_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.push(string(model));

    task_call("GenericPickup", -1, fields)
}

fn elevator_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string(model),
        int(10),
        ident("TRUE"),
        ident("FALSE"),
        float(0.0),
        float(5.0),
        float(1.0),
        string("external.floor_down"),
        string("external.floor_up"),
        string("external.can_start"),
    ]);

    for index in 0..10 {
        fields.push(string(&format!("external.floor_{index}")));
    }

    fields.extend([string("start"), string("stop"), string("move")]);

    task_call("Elevator", -1, fields)
}

fn alarm_light_call() -> RecordedCall {
    let mut fields = oriented_fields();

    fields.extend([
        string("1"),
        string("344_03_1"),
        string("344_01_1"),
        string("344_02_1"),
        string("alarm_on"),
        string("alarm_explode"),
    ]);

    task_call("AlarmLight", -1, fields)
}

fn cabinet_call() -> RecordedCall {
    task_call(
        "Cabinet",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            float(-1.57),
            string("206_01_1"),
            float(2.0),
        ],
    )
}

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

    assert_eq!(data.fences.len(), 1);
    assert_eq!(data.fences[0].model, "302_01_1");
    assert_eq!(data.fences[0].gamma, 0.5);
    assert_eq!(data.wires.len(), 1);
    assert_eq!(data.wires[0].start.x, 1.0);
    assert_eq!(data.wires[0].stop.z, 7.0);
    assert_eq!(data.switches.len(), 1);
    assert!(!data.switches[0].initial_on);
    assert_eq!(data.switches[0].initial_model(), "202_01_1");
    assert_eq!(data.terminals.len(), 1);
    assert_eq!(data.terminals[0].destroyed_model, "203_02_1");
    assert_eq!(data.explode_objects.len(), 1);
    assert_eq!(data.explode_objects[0].model, "203_01_1");
    assert_eq!(data.explode_objects[0].damage_scale, 1.0);
    assert_eq!(data.explode_objects[0].explosion_radius, 2.5);
    assert_eq!(data.explode_objects[0].explosion_falloff_radius, 1.5);
    assert_eq!(data.explode_objects[0].explosion_damage_scale, 3.0);
    assert_eq!(data.explode_objects[0].explosion_delay, 0.5);
    assert_eq!(data.explode_objects[0].explosion_fragments, 4);
    assert_eq!(data.explode_objects[0].explosion_fireballs, 2);
    assert_eq!(
        data.explode_objects[0].explosion_expression,
        "external.boom"
    );
    assert_eq!(data.explode_objects[0].explosion_sound, "explo_02_m");
    assert_eq!(data.security_cameras.len(), 1);
    assert_eq!(data.security_cameras[0].holder_gamma, 0.75);
    assert_eq!(data.security_cameras[0].camera_gamma, 1.25);
    assert_eq!(data.security_cameras[0].camera_model, "313_02_1");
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

    assert_eq!(data.static_models.len(), 11);
    assert_eq!(data.static_models[0].kind, StaticModelKind::Generator);
    assert_eq!(data.static_models[0].model, "201_01_1");
    assert_eq!(data.static_models[1].kind, StaticModelKind::AlarmControl);
    assert_eq!(data.static_models[2].kind, StaticModelKind::AlarmLight);
    assert_eq!(data.static_models[2].model, "344_01_1");
    assert_eq!(data.static_models[3].kind, StaticModelKind::Cabinet);
    assert_eq!(data.static_models[3].model, "206_01_1");
    assert_eq!(data.static_models[3].orientation.third, -1.57);
    assert_eq!(data.static_models[4].kind, StaticModelKind::Elevator);
    assert_eq!(data.static_models[5].model, "139_02_1");
    assert_eq!(data.static_models[6].kind, StaticModelKind::GenericTba);
    assert_eq!(
        data.static_models[7].kind,
        StaticModelKind::PlaceExplosiveTba
    );
    assert_eq!(data.static_models[8].model, "204_01_1");
    assert_eq!(data.static_models[9].kind, StaticModelKind::CameraControl);
    assert_eq!(data.static_models[10].model, "310_01_1");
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

    assert_eq!(data.switches[0].initial_model(), "202_01_1");
}
