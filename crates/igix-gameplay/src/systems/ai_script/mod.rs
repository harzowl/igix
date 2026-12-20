//! Mission AI QVM script loading, event dispatch and action capture.

mod actions;
mod args;
mod bank;
mod functions;
mod host;
mod random;
mod settings;
mod types;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use igix_assets::DataRoot;
use igix_mission::MissionData;
use igix_qvm::ScriptGlobals;

use crate::error::GameplayError;
use crate::player::WorldVector;

use bank::AiScriptBank;
use host::AiRuntime;

pub use settings::AiScriptSettings;
pub use types::{AiAction, AiScriptEventType};

/// One bound mission AI script instance with persistent runtime state.
#[derive(Debug)]
struct AiScriptInstance {
    /// Persistent generic script runtime and captured actions.
    runtime: AiRuntime,
}

impl AiScriptInstance {
    /// Creates one instance for a mission AI task id and AI type string.
    fn new(bank: Arc<AiScriptBank>, task_id: i32, ai_type: String, globals: ScriptGlobals) -> Self {
        Self {
            runtime: host::new_runtime(bank, task_id, ai_type, globals),
        }
    }

    /// Dispatches one event and returns the actions queued by its handlers.
    fn dispatch(
        &mut self,
        event_type: AiScriptEventType,
        event_position: WorldVector,
        agent_position: WorldVector,
        agent_yaw_degrees: f64,
    ) -> Result<Vec<AiAction>, GameplayError> {
        self.runtime.state_mut().begin_event(
            event_type.code(),
            event_position,
            agent_position,
            agent_yaw_degrees,
        );

        host::run_mission_script(&mut self.runtime)
    }
}

/// Loaded mission/common AI script bank and per-agent script instances.
#[derive(Debug)]
pub struct AiScriptRuntime {
    /// Shared validated script sources.
    bank: Arc<AiScriptBank>,

    /// Script instances aligned with extracted `HumanAI` records.
    instances: Vec<Option<AiScriptInstance>>,

    /// Shared mission-wide global symbol table.
    globals: ScriptGlobals,
}

impl AiScriptRuntime {
    /// Loads mission AI scripts and common profiles for one mission.
    pub fn load(
        root: &DataRoot,
        mission_rel: &str,
        mission: &MissionData,
    ) -> Result<Self, GameplayError> {
        Self::load_with_globals(root, mission_rel, mission, ScriptGlobals::new())
    }

    /// Loads AI scripts sharing one mission-wide global symbol table.
    pub fn load_with_globals(
        root: &DataRoot,
        mission_rel: &str,
        mission: &MissionData,
        globals: ScriptGlobals,
    ) -> Result<Self, GameplayError> {
        let bank = Arc::new(AiScriptBank::load(root, mission_rel)?);
        let mut runtime = Self {
            bank,
            instances: Vec::new(),
            globals,
        };

        runtime.reset_for_mission(mission);

        Ok(runtime)
    }

    /// Rebuilds fresh per-agent instances from the already loaded script bank.
    pub fn reset_for_mission(&mut self, mission: &MissionData) {
        self.instances = mission
            .human_ai
            .iter()
            .map(|record| {
                let task_id = record.header.task_id;

                self.bank.mission_script(task_id).map(|_| {
                    AiScriptInstance::new(
                        Arc::clone(&self.bank),
                        task_id,
                        record.ai_type.clone(),
                        self.globals.clone(),
                    )
                })
            })
            .collect();
    }

    /// Returns the number of extracted agents with a bound mission script.
    #[must_use]
    pub fn loaded_count(&self) -> usize {
        self.instances
            .iter()
            .filter(|instance| instance.is_some())
            .count()
    }

    /// Returns the number of agent slots aligned with extracted `HumanAI` records.
    #[must_use]
    pub fn agent_count(&self) -> usize {
        self.instances.len()
    }

    /// Returns the number of mission AI script files loaded from the mission.
    #[must_use]
    pub fn mission_script_count(&self) -> usize {
        self.bank.mission_count()
    }

    /// Returns the number of common AI profile scripts loaded from the data root.
    #[must_use]
    pub fn common_script_count(&self) -> usize {
        self.bank.common_count()
    }

    /// Returns the current settings snapshot for one agent slot when bound.
    #[must_use]
    pub fn settings(&self, agent_index: usize) -> Option<AiScriptSettings> {
        self.instances
            .get(agent_index)?
            .as_ref()
            .map(|instance| instance.runtime.state().settings())
    }

    /// Dispatches one script event to one agent slot and returns queued actions.
    pub fn dispatch_event(
        &mut self,
        agent_index: usize,
        event_type: AiScriptEventType,
        event_position: WorldVector,
        agent_position: WorldVector,
        agent_yaw_degrees: f64,
    ) -> Result<Vec<AiAction>, GameplayError> {
        let Some(instance) = self.instances.get_mut(agent_index).and_then(Option::as_mut) else {
            return Ok(Vec::new());
        };

        instance.dispatch(
            event_type,
            event_position,
            agent_position,
            agent_yaw_degrees,
        )
    }
}
