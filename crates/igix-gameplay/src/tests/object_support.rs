//! Shared projected object-task runtime setup for tests.

use igix_task::Scalar;

use crate::flow::MissionFlowRuntime;
use crate::mission::{GameplayTaskRecord, MissionGameplayData};
use crate::tests::fixtures::{manifest_args, recorded};

/// Builds a projected object runtime and baseline external symbols.
pub(crate) fn runtime_from(tasks: Vec<GameplayTaskRecord>) -> MissionFlowRuntime {
    let data = igix_mission::MissionData::extract(&[recorded("DefineMission", &manifest_args())])
        .expect("mission data");
    let projected = MissionGameplayData { tasks };
    let mut runtime = MissionFlowRuntime::from_mission(&data, &projected).expect("runtime");

    runtime.set_symbol("external.switch_on", Scalar::Bool { value: false });
    runtime.set_symbol("external.terminal_on", Scalar::Bool { value: true });
    runtime.set_symbol("external.boom", Scalar::Bool { value: false });
    runtime.set_symbol("external.boom2", Scalar::Bool { value: false });

    runtime
}
