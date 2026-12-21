//! Task-call fixtures for static object extraction tests.

use igix_qvm::RecordedCall;

use crate::tests::{float, ident, int, string, task_call};

use super::{explodable_fields, oriented_fields};

pub(super) fn generator_call(model: &str, destroyed: &str) -> RecordedCall {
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

pub(super) fn alarm_control_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("external.alarm_on"),
        float(1.0),
        string("external.trigger"),
        string("external.alarm"),
    ]);

    task_call("AlarmControl", -1, fields)
}

pub(super) fn terminal_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([string("external.terminal_on"), float(1.0)]);

    task_call("Terminal", -1, fields)
}

pub(super) fn radio_call(model: &str, destroyed: &str) -> RecordedCall {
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

pub(super) fn camera_control_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("external.camera_control_on"),
        float(1.0),
        string("SCamera_1.isOn"),
    ]);

    task_call("SCameraControl", -1, fields)
}

pub(super) fn siren_call(model: &str, destroyed: &str) -> RecordedCall {
    let mut fields = explodable_fields(model, destroyed);

    fields.extend([
        string("siren_work"),
        string("siren_fault"),
        string("external.siren"),
    ]);

    task_call("Siren", -1, fields)
}

pub(super) fn generic_tba_call(model: &str, destroyed: &str, placement: bool) -> RecordedCall {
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

pub(super) fn fence_call() -> RecordedCall {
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

pub(super) fn wire_call() -> RecordedCall {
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

pub(super) fn switch_call() -> RecordedCall {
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

pub(crate) fn explode_call() -> RecordedCall {
    task_call(
        "ExplodeObject",
        -1,
        explodable_fields("203_01_1", "203_02_1"),
    )
}

pub(super) fn camera_call() -> RecordedCall {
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

pub(super) fn generic_pickup_call(model: &str) -> RecordedCall {
    let mut fields = oriented_fields();

    fields.push(string(model));

    task_call("GenericPickup", -1, fields)
}

pub(super) fn elevator_call(model: &str) -> RecordedCall {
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

pub(super) fn alarm_light_call() -> RecordedCall {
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

pub(super) fn cabinet_call() -> RecordedCall {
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
