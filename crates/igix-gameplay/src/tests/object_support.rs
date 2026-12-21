//! Shared projected object-task runtime setup for tests.

use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::{GameplayTaskRecord, MissionGameplayData};
use crate::tests::fixtures::{manifest_args, recorded};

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
