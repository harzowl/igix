//! Mission AI QVM script loading, event dispatch and action capture.

pub(crate) mod actions;
pub(crate) mod args;
pub(crate) mod bank;
pub(crate) mod functions;
pub(crate) mod host;
pub(crate) mod setters;
pub(crate) mod settings;
pub(crate) mod types;

#[cfg(test)]
pub(crate) mod tests;

use std::sync::Arc;

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_mission::MissionData;
use igix_qvm::ScriptGlobals;

use crate::error::read_script_bytes;

use crate::error::GameplayError;
use crate::player::WorldVector;

use bank::AiScriptBank;
use host::{AiRuntime, AiRuntimeHost};

pub use settings::AiScriptSettings;
pub use types::{AiAction, AiActionTarget, AiScriptEventType};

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
            runtime: AiRuntime::new_runtime(bank, task_id, ai_type, globals),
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

        self.runtime.run_mission_script()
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

#[bon::bon]
impl AiScriptRuntime {
    /// Loads mission AI scripts and common profiles for one mission.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn load(
        root: &DataRoot,
        mission_rel: &str,
        mission: &MissionData,

        #[builder(default = ScriptGlobals::new())] globals: ScriptGlobals,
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
            .model_state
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

    /// Updates all bound AI hosts with one alarm-control task state change.
    pub fn set_alarm_control_status(&mut self, control_id: i32, active: bool) {
        for instance in self.instances.iter_mut().flatten() {
            instance
                .runtime
                .state_mut()
                .set_alarm_control_status(control_id, active);
        }
    }

    /// Updates all bound AI hosts with one stationary-gun occupancy change.
    pub fn set_gunner_status(&mut self, gunner_id: i32, active: bool) {
        for instance in self.instances.iter_mut().flatten() {
            instance
                .runtime
                .state_mut()
                .set_gunner_status(gunner_id, active);
        }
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

/// Executes every present common AI profile script against the native bindings.
///
/// Used by corpus verification to ensure all common profile call targets
/// resolve; an execution failure is returned as the structured gameplay error.
pub fn verify_common_ai_scripts(root: &DataRoot) -> Result<(), GameplayError> {
    let bank = Arc::new(AiScriptBank::load_common(root)?);
    let validator = AiRuntime::new_runtime(
        Arc::clone(&bank),
        0,
        "AITYPE_PATROL_AK".to_owned(),
        ScriptGlobals::new(),
    );
    let profiles = [
        CommonAiProfile::new("AITYPE_RPG", "rpg"),
        CommonAiProfile::new("AITYPE_GUNNER", "gunner"),
        CommonAiProfile::new("AITYPE_SNIPER", "sniper"),
        CommonAiProfile::new("AITYPE_ANYA", "anya"),
        CommonAiProfile::new("AITYPE_EKK", "ekk"),
        CommonAiProfile::new("AITYPE_PRIBOI", "priboi"),
        CommonAiProfile::new("AITYPE_CIVILIAN", "civilian"),
        CommonAiProfile::new("AITYPE_PATROL_AK", "patrol"),
        CommonAiProfile::new("AITYPE_GUARD_AK", "guard"),
    ];

    for profile in bank.common_names() {
        if let Some(source) = bank.common_script(&profile) {
            validate_source_calls(&validator, source)?;
        }
    }

    verify_common_profiles(&bank, &profiles)
}

/// One script-visible AI type and its matching common profile script name.
struct CommonAiProfile {
    /// Script-visible `ai_type` string bound to the runtime.
    ai_type: &'static str,

    /// Common profile script basename to execute.
    script: &'static str,
}

impl CommonAiProfile {
    /// Pairs one script-visible AI type with its common profile name.
    const fn new(ai_type: &'static str, script: &'static str) -> Self {
        Self { ai_type, script }
    }
}

/// Executes each bound common AI profile script and surfaces its first failure.
fn verify_common_profiles(
    bank: &Arc<AiScriptBank>,
    profiles: &[CommonAiProfile],
) -> Result<(), GameplayError> {
    for profile in profiles {
        if bank.common_script(profile.script).is_none() {
            continue;
        }

        let mut runtime = AiRuntime::new_runtime(
            Arc::clone(bank),
            0,
            profile.ai_type.to_owned(),
            ScriptGlobals::new(),
        );

        let _ = runtime.run_default_handler();
        take_runtime_failure(&mut runtime)?;
    }

    Ok(())
}

/// Executes one AI script file through an AI runtime with native bindings.
pub fn verify_ai_script_file(root: &DataRoot, logical_path: &str) -> Result<(), GameplayError> {
    let bank = Arc::new(AiScriptBank::load_common(root)?);
    let bytes = read_script_bytes(root, logical_path)?;
    let file =
        QvmFile::parse(&bytes).map_err(|error| GameplayError::from_qvm(logical_path, &error))?;
    let mut runtime =
        AiRuntime::new_runtime(bank, 0, "AITYPE_PATROL_AK".to_owned(), ScriptGlobals::new());

    runtime
        .validate_calls(logical_path, &file)
        .map_err(|error| GameplayError::from_bootstrap(&error))?;
    runtime
        .run(logical_path, &file)
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    if let Some(error) = runtime.state_mut().core.failure.take() {
        return Err(error);
    }

    Ok(())
}

/// Executes every mission AI script for all event types through native bindings.
pub fn verify_ai_scripts(
    root: &DataRoot,
    mission_rel: &str,
    mission: &MissionData,
) -> Result<(), GameplayError> {
    verify_ai_scripts_with_globals(root, mission_rel, mission, ScriptGlobals::new())
}

/// Validates every mission AI script call target and executes scripts bound to agents.
pub fn verify_ai_scripts_with_globals(
    root: &DataRoot,
    mission_rel: &str,
    mission: &MissionData,
    globals: ScriptGlobals,
) -> Result<(), GameplayError> {
    let bank = Arc::new(AiScriptBank::load(root, mission_rel)?);
    let validator = AiRuntime::new_runtime(
        Arc::clone(&bank),
        0,
        "AITYPE_PATROL_AK".to_owned(),
        globals.clone(),
    );

    for script_id in bank.mission_ids() {
        if let Some(source) = bank.mission_script(script_id) {
            validate_source_calls(&validator, source)?;
        }
    }

    for profile in bank.common_names() {
        if let Some(source) = bank.common_script(&profile) {
            validate_source_calls(&validator, source)?;
        }
    }

    for record in &mission.model_state.human_ai {
        let script_id = record.header.task_id;

        if bank.mission_script(script_id).is_none() {
            continue;
        }

        run_script_events(&bank, script_id, &record.ai_type, &globals)?;
    }

    Ok(())
}

/// Executes every event code for one bound mission AI script record.
fn run_script_events(
    bank: &Arc<AiScriptBank>,
    script_id: i32,
    ai_type: &str,
    globals: &ScriptGlobals,
) -> Result<(), GameplayError> {
    let mut runtime = AiRuntime::new_runtime(
        Arc::clone(bank),
        script_id,
        ai_type.to_owned(),
        globals.clone(),
    );

    for event_code in 0..24 {
        runtime
            .state_mut()
            .begin_event(event_code, WorldVector::ZERO, WorldVector::ZERO, 0.0);

        let _ = runtime.run_mission_script()?;
        take_runtime_failure(&mut runtime)?;
    }

    Ok(())
}

/// Converts a pending runtime failure into a gameplay error.
fn take_runtime_failure(runtime: &mut AiRuntime) -> Result<(), GameplayError> {
    if let Some(error) = runtime.state_mut().core.failure.take() {
        return Err(error);
    }

    Ok(())
}

/// Parses one AI script source and validates all static call sites.
fn validate_source_calls(
    runtime: &AiRuntime,
    source: &bank::ScriptSource,
) -> Result<(), GameplayError> {
    source.validate_calls(runtime)
}
