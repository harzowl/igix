//! QVM runtime state, symbol lookup and nested default-handler execution.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use igix_formats_qvm::QvmFile;
use igix_qvm::{ScriptGlobals, ScriptRuntime, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::bank::{AiScriptBank, ScriptSource, common_profile_for_ai_type};
use super::random::AiRandom;
use super::settings::AiScriptSettings;
use super::types::AiAction;

/// Maximum nested common AI script default-handler depth.
pub(super) const MAX_DEFAULT_DEPTH: u32 = 4;

/// Raw units per metre used by recovered script distance helpers.
pub(super) const RAW_UNITS_PER_METRE: f32 = 4096.0;

/// Generic script runtime bound to one AI host state.
pub(super) type AiRuntime = ScriptRuntime<AiScriptHost>;

/// Recovered engine script constants visible to AI scripts.
const AI_SCRIPT_CONSTANTS: [(&str, i32); 28] = [
    ("AIEVENT_CREATE", 0),
    ("AIEVENT_DELETE", 1),
    ("AIEVENT_DEAD", 2),
    ("AIEVENT_ANIMATION", 3),
    ("AIEVENT_IDLE", 4),
    ("AIEVENT_ALERT", 5),
    ("AIEVENT_ALERT_RESPONSE", 6),
    ("AIEVENT_COMBAT", 7),
    ("AIEVENT_ALARMON", 8),
    ("AIEVENT_ALARMOFF", 9),
    ("AIEVENT_WALK", 10),
    ("AIEVENT_GROUNDIMPACT", 11),
    ("AIEVENT_DOOR", 12),
    ("AIEVENT_FENCE", 13),
    ("AIEVENT_LADDER", 14),
    ("AIEVENT_TAKINGDAMAGE", 15),
    ("AIEVENT_GUNSHOT", 16),
    ("AIEVENT_GRENADETHROWN", 17),
    ("AIEVENT_GRENADELAND", 18),
    ("AIEVENT_FLASHBANG", 19),
    ("AIEVENT_GUNSHOTMISS", 20),
    ("AIEVENT_EXPLOSION", 21),
    ("AIEVENT_ENEMYDETECTION", 22),
    ("AIEVENT_FRIENDLYDETECTION", 23),
    ("AIACTIONFLAG_NONE", 0),
    ("AIACTIONFLAG_PUSHABLE", 1),
    ("AIALARMACCESS_BEFORECOMBAT", 0),
    ("AIALARMACCESS_AFTERCOMBAT", 1),
];

/// One entry in the per-agent weighted animation selection table.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AnimationEntry {
    /// Animation clip identifier.
    pub(super) clip_id: i32,

    /// Relative selection weight or duration.
    pub(super) duration: f64,
}

/// Mutable host state for one mission HumanAI script instance.
#[derive(Debug)]
pub(super) struct AiScriptHost {
    /// Shared script bank used for mission and default-handler lookups.
    pub(super) bank: Arc<AiScriptBank>,

    /// Mission AI task id selecting the instance script.
    pub(super) script_id: i32,

    /// AI type string selecting the common default-handler profile.
    pub(super) ai_type: String,

    /// Numeric event constant for the current dispatch.
    pub(super) current_event_type: i32,

    /// Event position supplied to the current dispatch.
    pub(super) event_position: WorldVector,

    /// Owning agent position in metres.
    pub(super) agent_position: WorldVector,

    /// Owning agent forward yaw in degrees.
    pub(super) agent_yaw_degrees: f64,

    /// Actions queued during the current dispatch.
    pub(super) actions: Vec<AiAction>,

    /// First structured failure recorded during native callbacks.
    pub(super) failure: Option<GameplayError>,

    /// Deterministic script RNG state.
    pub(super) random: AiRandom,

    /// Nested default-handler recursion depth.
    pub(super) default_depth: u32,

    /// Alarm trigger task id configured by scripts.
    pub(super) alarm_trigger_id: i32,

    /// Alarm control task id configured by scripts.
    pub(super) alarm_control_id: i32,

    /// Alarm access mode configured by scripts.
    pub(super) alarm_access: i32,

    /// Current active state of the configured alarm-control task.
    pub(super) alarm_control_status: i32,

    /// Stationary-gun task id configured by scripts.
    pub(super) gunner_id: i32,

    /// Whether the configured stationary-gun task is currently occupied.
    pub(super) gunner_status: i32,

    /// Configured death animation clip id.
    pub(super) death_animation: i32,

    /// Script invulnerability setting.
    pub(super) invulnerability: i32,

    /// Script instant-death setting.
    pub(super) instant_death: bool,

    /// Primary vision length in raw units.
    pub(super) view_length: f64,

    /// Alarm vision length in raw units.
    pub(super) alarm_view_length: f64,

    /// Primary vision alpha in radians.
    pub(super) view_alpha_radians: f64,

    /// Primary vision gamma in radians.
    pub(super) view_gamma_radians: f64,

    /// Secondary vision length in raw units.
    pub(super) secondary_view_length: f64,

    /// Secondary alarm vision length in raw units.
    pub(super) secondary_alarm_view_length: f64,

    /// Secondary vision alpha in radians.
    pub(super) secondary_view_alpha_radians: f64,

    /// Secondary vision gamma in radians.
    pub(super) secondary_view_gamma_radians: f64,

    /// Event ids registered as priority events.
    pub(super) event_priorities: HashSet<i32>,

    /// Script integer storage keyed by script index.
    pub(super) script_integers: HashMap<i32, i32>,

    /// Script real storage keyed by script index.
    pub(super) script_reals: HashMap<i32, f64>,

    /// Weighted animation selection entries for AIEVENT_ANIMATION.
    pub(super) animation_entries: Vec<AnimationEntry>,

    /// Whether the current event sent an alert response.
    pub(super) response_sent: bool,
}

impl AiScriptHost {
    /// Creates one host bound to an AI script id and AI type string.
    pub(super) fn new(bank: Arc<AiScriptBank>, script_id: i32, ai_type: String) -> Self {
        Self {
            bank,
            script_id,
            ai_type,
            current_event_type: 0,
            event_position: WorldVector::new(0.0, 0.0, 0.0),
            agent_position: WorldVector::new(0.0, 0.0, 0.0),
            agent_yaw_degrees: 0.0,
            actions: Vec::new(),
            failure: None,
            random: AiRandom::seeded(script_id as u32),
            default_depth: 0,
            alarm_trigger_id: -1,
            alarm_control_id: -1,
            alarm_access: 0,
            alarm_control_status: 0,
            gunner_id: -1,
            gunner_status: 0,
            death_animation: -1,
            invulnerability: 0,
            instant_death: false,
            view_length: 0.0,
            alarm_view_length: 0.0,
            view_alpha_radians: 0.0,
            view_gamma_radians: 0.0,
            secondary_view_length: 0.0,
            secondary_alarm_view_length: 0.0,
            secondary_view_alpha_radians: 0.0,
            secondary_view_gamma_radians: 0.0,
            event_priorities: HashSet::new(),
            script_integers: HashMap::new(),
            script_reals: HashMap::new(),
            animation_entries: Vec::new(),
            response_sent: false,
        }
    }

    /// Resets per-event scratch state and stores the new event context.
    pub(super) fn begin_event(
        &mut self,
        event_type: i32,
        event_position: WorldVector,
        agent_position: WorldVector,
        agent_yaw_degrees: f64,
    ) {
        self.current_event_type = event_type;
        self.event_position = event_position;
        self.agent_position = agent_position;
        self.agent_yaw_degrees = agent_yaw_degrees;
        self.actions.clear();
        self.failure = None;
        self.response_sent = false;
    }

    /// Records one structured callback failure without overwriting an earlier one.
    pub(super) fn record_failure(&mut self, error: GameplayError) {
        if self.failure.is_none() {
            self.failure = Some(error);
        }
    }

    /// Returns the current event distance in raw world units.
    pub(super) fn event_distance_raw(&self) -> f64 {
        self.event_position.minus(self.agent_position).length() * f64::from(RAW_UNITS_PER_METRE)
    }

    /// Updates the alarm-control status observed by script query callbacks.
    pub(super) fn set_alarm_control_status(&mut self, control_id: i32, active: bool) {
        if self.alarm_control_id == control_id {
            self.alarm_control_status = i32::from(active);
        }
    }

    /// Updates the gunner occupancy status observed by script query callbacks.
    pub(super) fn set_gunner_status(&mut self, gunner_id: i32, active: bool) {
        if self.gunner_id == gunner_id {
            self.gunner_status = i32::from(active);
        }
    }

    /// Captures the current configuration snapshot for read-only inspection.
    pub(super) fn settings(&self) -> AiScriptSettings {
        AiScriptSettings::from_host(self)
    }

    /// Reports whether the current event lies behind the agent forward axis.
    pub(super) fn event_is_behind(&self) -> bool {
        let yaw = self.agent_yaw_degrees.to_radians();
        let offset = self.event_position.minus(self.agent_position);

        offset.x * yaw.sin() + offset.z * yaw.cos() < 0.0
    }
}

/// Builds one bound runtime with constants and native AI callbacks registered.
pub(super) fn new_runtime(
    bank: Arc<AiScriptBank>,
    script_id: i32,
    ai_type: String,
    globals: ScriptGlobals,
) -> AiRuntime {
    let mut runtime = ScriptRuntime::new(AiScriptHost::new(bank, script_id, ai_type))
        .with_shared_globals(globals);

    for (name, value) in AI_SCRIPT_CONSTANTS {
        runtime
            .registry_mut()
            .register_constant(name, Value::Int { value })
            .expect("AI script constants are unique");
    }

    super::actions::register(&mut runtime).expect("AI action bindings are unique");
    super::functions::register(&mut runtime).expect("AI function bindings are unique");

    runtime
}

/// Runs the bound mission script and returns actions queued for this event.
pub(super) fn run_mission_script(runtime: &mut AiRuntime) -> Result<Vec<AiAction>, GameplayError> {
    let Some(source) = runtime
        .state()
        .bank
        .mission_script(runtime.state().script_id)
        .cloned()
    else {
        return Ok(Vec::new());
    };
    let result = run_source(&source, runtime);

    if let Some(error) = runtime.state_mut().failure.take() {
        return Err(error);
    }

    result?;

    Ok(std::mem::take(&mut runtime.state_mut().actions))
}

/// Executes the common profile script for the current event.
pub(super) fn run_default_handler(runtime: &mut AiRuntime) -> i32 {
    let profile = {
        let ai_type = runtime.state().ai_type.clone();

        common_profile_for_ai_type(&ai_type)
    };
    let Some(profile) = profile else {
        return 0;
    };

    if runtime.state().default_depth >= MAX_DEFAULT_DEPTH {
        runtime
            .state_mut()
            .record_failure(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                "common/ai",
                "AI default-handler recursion limit exceeded",
            ));

        return 0;
    }

    let source = {
        let bank = Arc::clone(&runtime.state().bank);

        bank.common_script(profile).cloned()
    };
    let Some(source) = source else {
        return 1;
    };

    runtime.state_mut().default_depth += 1;

    let result = run_source(&source, runtime);

    runtime.state_mut().default_depth -= 1;

    match result {
        Ok(()) if runtime.state().failure.is_none() => 1,
        Ok(()) => 0,
        Err(error) => {
            runtime.state_mut().record_failure(error);

            0
        }
    }
}

/// Decodes one validated AI script source for execution or static checks.
fn parse_source(source: &ScriptSource) -> Result<QvmFile<'_>, GameplayError> {
    QvmFile::parse(&source.bytes)
        .map_err(|error| GameplayError::from_qvm(&source.logical_path, &error))
}

/// Validates every static call site in one decoded AI script source.
fn check_source_calls(
    runtime: &AiRuntime,
    source: &ScriptSource,
    file: &QvmFile<'_>,
) -> Result<(), GameplayError> {
    runtime
        .validate_calls(&source.logical_path, file)
        .map_err(|error| GameplayError::from_bootstrap(&error))
}

/// Statically validates every call site in one AI script source.
pub(super) fn validate_source_calls(
    source: &ScriptSource,
    runtime: &AiRuntime,
) -> Result<(), GameplayError> {
    let file = parse_source(source)?;

    check_source_calls(runtime, source, &file)
}

/// Parses and executes one script source against the supplied runtime.
fn run_source(source: &ScriptSource, runtime: &mut AiRuntime) -> Result<(), GameplayError> {
    let file = parse_source(source)?;

    check_source_calls(runtime, source, &file)?;
    runtime
        .run(&source.logical_path, &file)
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    Ok(())
}
