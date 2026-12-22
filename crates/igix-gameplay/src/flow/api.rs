//! Public mission-flow state and script-symbol accessors.

use igix_mission::MissionData;
use igix_qvm::ScriptGlobals;
use igix_task::Scalar;

use crate::error::GameplayError;
use crate::mission::MissionGameplayData;

use super::runtime::MissionFlowRuntime;
use super::types::MissionFlowOutcome;

impl MissionFlowRuntime {
    /// Builds a runtime directly from mission data by projecting gameplay tasks.
    pub fn load(data: &MissionData) -> Result<Self, GameplayError> {
        let projected = MissionGameplayData::project(data)?;

        Self::builder().data(data).projected(&projected).build()
    }

    /// Returns the current mission outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.outcome
    }

    /// Returns the global mission tick derived from elapsed time.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.execution.tick
    }

    /// Sets one external script symbol such as player health or a key flag.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Scalar) {
        self.script
            .set_global_symbol(name, value.to_runtime_value());
    }

    /// Reads one script-visible symbol value.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<Scalar> {
        self.script
            .symbol_value(name)
            .and_then(Scalar::from_runtime_value)
    }

    /// Returns the manifest next-mission id for completion chaining.
    #[must_use]
    pub fn next_mission_id(&self) -> i32 {
        self.manifest.next_mission_id
    }

    /// Returns the shared global symbol table handle for cooperating runtimes.
    #[must_use]
    pub fn globals_handle(&self) -> ScriptGlobals {
        self.script.globals_handle()
    }

    /// Recomputes the active cutscene camera pose from current task positions.
    pub fn refresh_cutscene_camera(&mut self) {
        self.update_cutscene_camera();
    }

    /// Returns raw task indices whose ancestor `ConditionalContainer` is disabled.
    #[must_use]
    pub fn container_hidden_raw_tasks(&self) -> Vec<usize> {
        self.subsystems
            .container_members
            .iter()
            .filter(|member| {
                member
                    .container_tasks
                    .iter()
                    .any(|task| !self.task_flag(*task, "isRun"))
            })
            .map(|member| member.raw_task_index)
            .collect()
    }

    /// Reports whether every ancestor `ConditionalContainer` of one raw task is enabled.
    #[must_use]
    pub fn raw_task_container_enabled(&self, raw_task_index: usize) -> bool {
        let Ok(index) = self
            .subsystems
            .container_members
            .binary_search_by_key(&raw_task_index, |member| member.raw_task_index)
        else {
            return true;
        };

        self.subsystems.container_members[index]
            .container_tasks
            .iter()
            .all(|task| self.task_flag(*task, "isRun"))
    }
}
