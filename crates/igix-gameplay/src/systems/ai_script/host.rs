//! QVM runtime state, symbol lookup and nested default-handler execution.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use igix_formats_qvm::QvmFile;
use igix_qvm::{ScriptGlobals, ScriptRuntime, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;
use crate::random::PseudoRandomState;

use super::actions::AiActionBindings;
use super::bank::{AiScriptBank, ScriptSource};
use super::functions::AiFunctionBindings;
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

/// Per-agent animation entries and AIEVENT_ANIMATION interval timer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AiAnimationState {
    /// Weighted animation selection entries in declaration order.
    pub(super) entries: Vec<AnimationEntry>,

    /// Minimum animation event interval in 30 Hz ticks.
    pub(super) interval_min_ticks: i32,

    /// Maximum animation event interval in 30 Hz ticks.
    pub(super) interval_max_ticks: i32,

    /// Remaining ticks before the next AIEVENT_ANIMATION dispatch.
    pub(super) interval_remaining_ticks: i32,
}

impl Default for AiAnimationState {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            interval_min_ticks: 0,
            interval_max_ticks: 0,
            interval_remaining_ticks: 0,
        }
    }
}

/// AI script host active script id and integer and real slot values.
#[derive(Debug)]
pub(super) struct AiScriptHostScript {
    /// Mission AI task id selecting the instance script.
    pub(super) script_id: i32,

    /// Script integer storage keyed by script index.
    pub(super) script_integers: HashMap<i32, i32>,

    /// Script real storage keyed by script index.
    pub(super) script_reals: HashMap<i32, f64>,
}

/// AI script host occupied gunner id and status.
pub(super) type AiScriptHostAlarm = super::settings::AiScriptSettingsAlarm;

/// AI script host occupied gunner id and status.
#[derive(Debug)]
pub(super) struct AiScriptHostGunner {
    /// Stationary-gun task id configured by scripts.
    pub(super) gunner_id: i32,

    /// Whether the configured stationary-gun task is currently occupied.
    pub(super) gunner_status: i32,
}

/// AI script host primary view length and angle state.
#[derive(Debug)]
pub(super) struct AiScriptHostView {
    /// Primary vision length in raw units.
    pub(super) view_length: f64,

    /// Primary vision alpha in radians.
    pub(super) view_alpha_radians: f64,

    /// Primary vision gamma in radians.
    pub(super) view_gamma_radians: f64,
}

/// AI script host bank, type, actions, events and animation state.
pub(super) type AiScriptHostSecondary = super::settings::AiScriptSettingsSecondary;

/// AI script host bank, type, actions, events and animation state.
#[derive(Debug)]
pub(super) struct AiScriptHostCore {
    /// Shared script bank used for mission and default-handler lookups.
    pub(super) bank: Arc<AiScriptBank>,

    /// AI type string selecting the common default-handler profile.
    pub(super) ai_type: String,

    /// Numeric event constant for the current dispatch.
    pub(super) current_event_type: i32,

    /// Owning agent forward yaw in degrees.
    pub(super) agent_yaw_degrees: f64,

    /// Actions queued during the current dispatch.
    pub(super) actions: Vec<AiAction>,

    /// First structured failure recorded during native callbacks.
    pub(super) failure: Option<GameplayError>,

    /// Nested default-handler recursion depth.
    pub(super) default_depth: u32,

    /// Configured death animation clip id.
    pub(super) death_animation: i32,

    /// Script invulnerability setting.
    pub(super) invulnerability: i32,

    /// Script instant-death setting.
    pub(super) instant_death: bool,

    /// Event ids registered as priority events.
    pub(super) event_priorities: HashSet<i32>,

    /// Weighted animation entries and AIEVENT_ANIMATION interval state.
    pub(super) animation: AiAnimationState,
}

/// AI script host pending response flag.
#[derive(Debug)]
pub(super) struct AiScriptResponseState {
    /// Whether the current event sent an alert response.
    pub(super) response_sent: bool,
}

/// Mutable host state for one mission HumanAI script instance.
#[derive(Debug)]
pub(super) struct AiScriptHost {
    /// AI script host bank, type, actions, events and animation state.
    pub(super) core: AiScriptHostCore,

    /// AI script host active script id and integer and real slot values.
    pub(super) script: AiScriptHostScript,

    /// Event position supplied to the current dispatch.
    pub(super) event_position: WorldVector,

    /// Owning agent position in metres.
    pub(super) agent_position: WorldVector,

    /// Deterministic script RNG state.
    pub(super) random: PseudoRandomState,

    /// AI script settings alarm trigger, control, access and view length.
    pub(super) alarm: super::settings::AiScriptSettingsAlarm,

    /// AI script host occupied gunner id and status.
    pub(super) gunner: AiScriptHostGunner,

    /// AI script host primary view length and angle state.
    pub(super) view: AiScriptHostView,

    /// AI script settings secondary view length and angles.
    pub(super) secondary_view: super::settings::AiScriptSettingsSecondary,

    /// AI script host pending response flag.
    pub(super) response_state: AiScriptResponseState,
}

impl AiScriptHost {
    /// Creates one host bound to an AI script id and AI type string.
    pub(super) fn new(bank: Arc<AiScriptBank>, script_id: i32, ai_type: String) -> Self {
        Self {
            core: AiScriptHostCore {
                bank,
                ai_type,
                current_event_type: 0,
                agent_yaw_degrees: 0.0,
                actions: Vec::new(),
                failure: None,
                default_depth: 0,
                death_animation: -1,
                invulnerability: 0,
                instant_death: false,
                event_priorities: HashSet::new(),
                animation: AiAnimationState::default(),
            },
            script: AiScriptHostScript {
                script_id,
                script_integers: HashMap::new(),
                script_reals: HashMap::new(),
            },
            event_position: WorldVector::ZERO,
            agent_position: WorldVector::ZERO,
            random: PseudoRandomState::seeded(script_id as u32),
            alarm: AiScriptHostAlarm {
                alarm_trigger_id: -1,
                alarm_control_id: -1,
                alarm_access: 0,
                alarm_control_status: 0,
                alarm_view_length: 0.0,
            },
            gunner: AiScriptHostGunner {
                gunner_id: -1,
                gunner_status: 0,
            },
            view: AiScriptHostView {
                view_length: 0.0,
                view_alpha_radians: 0.0,
                view_gamma_radians: 0.0,
            },
            secondary_view: AiScriptHostSecondary {
                secondary_view_length: 0.0,
                secondary_alarm_view_length: 0.0,
                secondary_view_alpha_radians: 0.0,
                secondary_view_gamma_radians: 0.0,
            },
            response_state: AiScriptResponseState {
                response_sent: false,
            },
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
        self.core.current_event_type = event_type;
        self.event_position = event_position;
        self.agent_position = agent_position;
        self.core.agent_yaw_degrees = agent_yaw_degrees;
        self.core.actions.clear();
        self.core.failure = None;
        self.response_state.response_sent = false;
    }

    /// Records one structured callback failure without overwriting an earlier one.
    pub(super) fn record_failure(&mut self, error: GameplayError) {
        if self.core.failure.is_none() {
            self.core.failure = Some(error);
        }
    }

    /// Returns the current event distance in raw world units.
    pub(super) fn event_distance_raw(&self) -> f64 {
        self.event_position.minus(self.agent_position).length() * f64::from(RAW_UNITS_PER_METRE)
    }

    /// Advances one 30 Hz animation interval tick and reports whether an event is due.
    pub(super) fn advance_animation_interval(&mut self) -> bool {
        let remaining = self.core.animation.interval_remaining_ticks;

        if remaining < 0 || self.core.animation.entries.is_empty() {
            return false;
        }

        if remaining > 0 {
            self.core.animation.interval_remaining_ticks = remaining - 1;

            return false;
        }

        let max_ticks = self.core.animation.interval_max_ticks.max(0) as u32;
        let offset = self.random.bounded(max_ticks) as i32;

        self.core.animation.interval_remaining_ticks =
            self.core.animation.interval_min_ticks.max(0) + offset;

        true
    }

    /// Updates the alarm-control status observed by script query callbacks.
    pub(super) fn set_alarm_control_status(&mut self, control_id: i32, active: bool) {
        if self.alarm.alarm_control_id == control_id {
            self.alarm.alarm_control_status = i32::from(active);
        }
    }

    /// Updates the gunner occupancy status observed by script query callbacks.
    pub(super) fn set_gunner_status(&mut self, gunner_id: i32, active: bool) {
        if self.gunner.gunner_id == gunner_id {
            self.gunner.gunner_status = i32::from(active);
        }
    }

    /// Captures the current configuration snapshot for read-only inspection.
    pub(super) fn settings(&self) -> AiScriptSettings {
        AiScriptSettings::from_host(self)
    }

    /// Reports whether the current event lies behind the agent forward axis.
    pub(super) fn event_is_behind(&self) -> bool {
        let yaw = self.core.agent_yaw_degrees.to_radians();
        let offset = self.event_position.minus(self.agent_position);

        offset.x * yaw.sin() + offset.z * yaw.cos() < 0.0
    }
}

/// Runtime construction, mission script execution and default-handler dispatch.
pub(super) trait AiRuntimeHost {
    /// Builds one bound runtime with constants and native AI callbacks registered.
    fn new_runtime(
        bank: Arc<AiScriptBank>,
        script_id: i32,
        ai_type: String,
        globals: ScriptGlobals,
    ) -> AiRuntime;

    /// Runs the bound mission script and returns actions queued for this event.
    fn run_mission_script(&mut self) -> Result<Vec<AiAction>, GameplayError>;

    /// Executes the common profile script for the current event.
    fn run_default_handler(&mut self) -> i32;
}

impl AiRuntimeHost for AiRuntime {
    fn new_runtime(
        bank: Arc<AiScriptBank>,
        script_id: i32,
        ai_type: String,
        globals: ScriptGlobals,
    ) -> AiRuntime {
        let mut runtime = ScriptRuntime::builder()
            .state(AiScriptHost::new(bank, script_id, ai_type))
            .globals(globals)
            .build()
            .expect("AI script runtime");

        for (name, value) in AI_SCRIPT_CONSTANTS {
            runtime
                .registry_mut()
                .register_constant(name, Value::Int { value })
                .expect("AI script constants are unique");
        }

        runtime
            .register_ai_actions()
            .expect("AI action bindings are unique");
        runtime
            .register_ai_functions()
            .expect("AI function bindings are unique");

        runtime
    }

    fn run_mission_script(&mut self) -> Result<Vec<AiAction>, GameplayError> {
        let Some(source) = self
            .state()
            .core
            .bank
            .mission_script(self.state().script.script_id)
            .cloned()
        else {
            return Ok(Vec::new());
        };
        let result = run_source(&source, self);

        if let Some(error) = self.state_mut().core.failure.take() {
            return Err(error);
        }

        result?;

        Ok(std::mem::take(&mut self.state_mut().core.actions))
    }

    fn run_default_handler(&mut self) -> i32 {
        let source = {
            let bank = Arc::clone(&self.state().core.bank);
            let ai_type = self.state().core.ai_type.clone();

            bank.common_profile_for_ai_type(&ai_type)
                .and_then(|profile| bank.common_script(profile))
                .cloned()
        };
        let Some(source) = source else {
            return 0;
        };

        if self.state().core.default_depth >= MAX_DEFAULT_DEPTH {
            self.state_mut()
                .record_failure(GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    "common/ai",
                    "AI default-handler recursion limit exceeded",
                ));

            return 0;
        }

        self.state_mut().core.default_depth += 1;

        let result = run_source(&source, self);

        self.state_mut().core.default_depth -= 1;

        match result {
            Ok(()) if self.state().core.failure.is_none() => 1,
            Ok(()) => 0,
            Err(error) => {
                self.state_mut().record_failure(error);

                0
            }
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

impl ScriptSource {
    /// Statically validates every call site in one AI script source.
    pub(super) fn validate_calls(&self, runtime: &AiRuntime) -> Result<(), GameplayError> {
        let file = parse_source(self)?;

        check_source_calls(runtime, self, &file)
    }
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
