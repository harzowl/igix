//! QVM host state, symbol lookup and nested default-handler execution.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, Interpreter, Value, VmArguments, VmHost};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::bank::{AiScriptBank, ScriptSource, common_profile_for_ai_type};
use super::random::AiRandom;
use super::settings::AiScriptSettings;
use super::types::AiAction;

/// Maximum nested common AI script default-handler depth.
const MAX_DEFAULT_DEPTH: u32 = 4;

/// Raw units per metre used by recovered script distance helpers.
pub(super) const RAW_UNITS_PER_METRE: f32 = 4096.0;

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

    /// Script-visible assigned symbols.
    pub(super) symbols: HashMap<String, Value>,

    /// Nested default-handler recursion depth.
    pub(super) default_depth: u32,

    /// Alarm trigger task id configured by scripts.
    pub(super) alarm_trigger_id: i32,

    /// Alarm control task id configured by scripts.
    pub(super) alarm_control_id: i32,

    /// Alarm access mode configured by scripts.
    pub(super) alarm_access: i32,

    /// Stationary-gun task id configured by scripts.
    pub(super) gunner_id: i32,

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
            symbols: HashMap::new(),
            default_depth: 0,
            alarm_trigger_id: -1,
            alarm_control_id: -1,
            alarm_access: 0,
            gunner_id: -1,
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

    /// Runs the bound mission script and returns actions queued for this event.
    pub(super) fn run_mission_script(&mut self) -> Result<Vec<AiAction>, GameplayError> {
        let Some(source) = self.bank.mission_script(self.script_id).cloned() else {
            return Ok(Vec::new());
        };
        let result = run_source(&source, self);

        if let Some(error) = self.failure.take() {
            return Err(error);
        }

        result?;

        Ok(std::mem::take(&mut self.actions))
    }

    /// Records one structured callback failure without overwriting an earlier one.
    pub(super) fn record_failure(&mut self, error: GameplayError) {
        if self.failure.is_none() {
            self.failure = Some(error);
        }
    }

    /// Executes the common profile script for the current event.
    pub(super) fn run_default_handler(&mut self) -> i32 {
        let Some(profile) = common_profile_for_ai_type(&self.ai_type) else {
            return 0;
        };

        if self.default_depth >= MAX_DEFAULT_DEPTH {
            self.record_failure(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                "common/ai",
                "AI default-handler recursion limit exceeded",
            ));

            return 0;
        }

        let Some(source) = self.bank.common_script(profile).cloned() else {
            return 1;
        };

        self.default_depth += 1;

        let result = run_source(&source, self);

        self.default_depth -= 1;

        match result {
            Ok(()) if self.failure.is_none() => 1,
            Ok(()) => 0,
            Err(error) => {
                self.record_failure(error);

                0
            }
        }
    }

    /// Returns the recovered numeric constant or assigned symbol value.
    pub(super) fn symbol_value(&self, name: &str) -> Value {
        if let Some(value) = script_constant(name) {
            return Value::Int { value };
        }

        self.symbols
            .get(name)
            .cloned()
            .unwrap_or(Value::Int { value: 0 })
    }

    /// Returns the current event distance in raw world units.
    pub(super) fn event_distance_raw(&self) -> f64 {
        self.event_position.minus(self.agent_position).length() * f64::from(RAW_UNITS_PER_METRE)
    }

    /// Captures the current configuration snapshot for read-only inspection.
    pub(super) fn settings(&self) -> AiScriptSettings {
        AiScriptSettings::from_host(self)
    }

    /// Reports whether the current event lies behind the agent forward axis.
    pub(super) fn event_is_behind(&self) -> bool {
        let yaw = self.agent_yaw_degrees.to_radians();
        let offset = self.event_position.minus(self.agent_position);
        let forward_x = yaw.sin();
        let forward_z = yaw.cos();

        offset.x * forward_x + offset.z * forward_z < 0.0
    }
}

impl VmHost for AiScriptHost {
    /// Dispatches one AI action or function intrinsic by script symbol name.
    fn call(
        &mut self,
        logical_path: &str,
        call_offset: usize,
        symbol_name: &str,
        argument_cursor: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        if let Some(result) = super::actions::handle(self, symbol_name, argument_cursor) {
            return result;
        }

        if let Some(result) = super::functions::handle(symbol_name, self, argument_cursor) {
            return result;
        }

        self.record_failure(GameplayError::at(
            GameplayErrorKind::InvalidValue,
            logical_path,
            call_offset,
            format!("unknown AI callback '{symbol_name}'"),
        ));

        Ok(Value::Int { value: 0 })
    }

    /// Resolves registered AI constants and task-symbol placeholders.
    fn read_symbol(&mut self, symbol_name: &str) -> Result<Option<Value>, BootstrapError> {
        Ok(Some(self.symbol_value(symbol_name)))
    }

    /// Stores one assigned script symbol value.
    fn write_symbol(
        &mut self,
        symbol_name: &str,
        assigned: Value,
    ) -> Result<Value, BootstrapError> {
        self.symbols
            .insert(symbol_name.to_owned(), assigned.clone());

        Ok(assigned)
    }
}

/// Parses and executes one script source against the supplied host.
fn run_source(source: &ScriptSource, host: &mut AiScriptHost) -> Result<(), GameplayError> {
    let file = QvmFile::parse(&source.bytes)
        .map_err(|error| GameplayError::from_qvm(&source.logical_path, &error))?;

    Interpreter::new()
        .run_with_host(&source.logical_path, &file, host)
        .map_err(|error| GameplayError::from_bootstrap(&error))?;

    Ok(())
}

/// Maps recovered AI script constants to their numeric values.
fn script_constant(name: &str) -> Option<i32> {
    let value = match name {
        "AIEVENT_CREATE" => 0,
        "AIEVENT_DELETE" => 1,
        "AIEVENT_DEAD" => 2,
        "AIEVENT_ANIMATION" => 3,
        "AIEVENT_IDLE" => 4,
        "AIEVENT_ALERT" => 5,
        "AIEVENT_ALERT_RESPONSE" => 6,
        "AIEVENT_COMBAT" => 7,
        "AIEVENT_ALARMON" => 8,
        "AIEVENT_ALARMOFF" => 9,
        "AIEVENT_WALK" => 10,
        "AIEVENT_GROUNDIMPACT" => 11,
        "AIEVENT_DOOR" => 12,
        "AIEVENT_FENCE" => 13,
        "AIEVENT_LADDER" => 14,
        "AIEVENT_TAKINGDAMAGE" => 15,
        "AIEVENT_GUNSHOT" => 16,
        "AIEVENT_GRENADETHROWN" => 17,
        "AIEVENT_GRENADELAND" => 18,
        "AIEVENT_FLASHBANG" => 19,
        "AIEVENT_GUNSHOTMISS" => 20,
        "AIEVENT_EXPLOSION" => 21,
        "AIEVENT_ENEMYDETECTION" => 22,
        "AIEVENT_FRIENDLYDETECTION" => 23,
        "AIACTIONFLAG_NONE" => 0,
        "AIACTIONFLAG_PUSHABLE" => 1,
        "AIALARMACCESS_BEFORECOMBAT" => 0,
        "AIALARMACCESS_AFTERCOMBAT" => 1,
        "TRUE" => 1,
        "FALSE" => 0,
        "WORLD_METER" => 4096,
        _ => return None,
    };

    Some(value)
}
