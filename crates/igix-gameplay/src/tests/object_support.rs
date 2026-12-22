//! Shared projected object-task runtime setup for tests.

use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::{GameplayField, GameplayTaskRecord, MissionGameplayData};
use crate::tests::fixtures::{manifest_args, recorded};
use crate::tests::gameplay_fields::{
    gameplay_explosion_fields, gameplay_expression as expression, gameplay_float as float_field,
    gameplay_text as text_field,
};

/// Builds the synthetic empty mission data shared by runtime tests.
pub(crate) fn mission_data() -> igix_mission::MissionData {
    igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data")
}

/// Builds a projected object runtime and baseline external symbols.
pub(crate) fn runtime_from(tasks: Vec<GameplayTaskRecord>) -> MissionFlowRuntime {
    let mut runtime = try_runtime_from(tasks).expect("runtime");

    runtime.set_symbol("external.switch_on", Scalar::Bool { value: false });
    runtime.set_symbol("external.terminal_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.boom", Scalar::Bool { value: false });
    runtime.set_symbol("external.boom2", Scalar::Bool { value: false });

    runtime
}

/// Builds a projected object runtime without panicking on setup failures.
pub(crate) fn try_runtime_from(
    tasks: Vec<GameplayTaskRecord>,
) -> Result<MissionFlowRuntime, crate::GameplayError> {
    let data = mission_data();
    let projected = MissionGameplayData { tasks };

    MissionFlowRuntime::builder()
        .data(&data)
        .projected(&projected)
        .build()
}

/// Reads one required boolean runtime symbol from an object test runtime.
pub(crate) fn bool_symbol(runtime: &MissionFlowRuntime, name: &str) -> bool {
    match runtime.symbol(name) {
        Some(Scalar::Bool { value }) => value,
        other => panic!("{name}: expected bool, found {other:?}"),
    }
}

/// Sets one external boolean expression symbol on a test runtime.
pub(crate) fn set_bool_symbol(runtime: &mut MissionFlowRuntime, name: &str, value: bool) {
    runtime.set_symbol(name, Scalar::Bool { value });
}

/// Builds terminal fields with the shared explodable group and authored hack time.
pub(crate) fn terminal_fields(hack_seconds: f32) -> Vec<GameplayField> {
    let mut fields = vec![
        expression("On Expression", "external.terminal_on"),
        expression("Explosion expression", "external.boom"),
    ];

    fields.extend(gameplay_explosion_fields(0.0));
    fields.extend([
        text_field("Model", ""),
        text_field("Destroyed model", ""),
        float_field("Hack Time (s)", hack_seconds),
    ]);

    fields
}

/// Builds generic TBA fields with the shared explodable group and activate time.
pub(crate) fn generic_tba_fields(activate_seconds: f32) -> Vec<GameplayField> {
    let mut fields = vec![
        expression("On Expression", "external.tba_on"),
        expression("Explosion expression", "external.boom"),
    ];

    fields.extend(gameplay_explosion_fields(0.0));
    fields.extend(object_model_fields("", ""));
    fields.push(float_field("Activate Time (s)", activate_seconds));

    fields
}

/// Builds the intact and destroyed model fields shared by explodable objects.
pub(crate) fn object_model_fields(model: &str, destroyed: &str) -> Vec<GameplayField> {
    vec![
        text_field("Model", model),
        text_field("Destroyed model", destroyed),
    ]
}
