//! Animation-trigger definition script and native `DefineAnimTrigger` binding.

use igix_assets::{AssetErrorKind, DataRoot};
use igix_qvm::{BootstrapError, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::{DataValue, arg_bool, arg_int, arg_text};

use super::script::{
    DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall, load_definition_file,
};

/// Supported animation-trigger task families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimTriggerEventType {
    /// Plays an authored sound definition at the clip event.
    AnimSound,
}

impl AnimTriggerEventType {
    /// Resolves one script task-type token without substituting a fallback.
    fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("TASKTYPE_ANIMSOUND") {
            return Some(Self::AnimSound);
        }

        None
    }
}

/// One animation-trigger entry defined by `animtrigger/animtrigger.qvm`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimTriggerDefinition {
    /// Trigger id matched against animation clip event ids.
    pub trigger_id: i32,

    /// Validated task family selecting how the trigger is played.
    pub event_type: AnimTriggerEventType,

    /// Authored sound definition name played by the trigger.
    pub sound_name: String,

    /// Whether the sound plays listener-relative rather than at the event.
    pub listener_relative: bool,
}

/// Binds animation-trigger definition callbacks onto a definition runtime.
pub(crate) trait AnimTriggerDefinitionBindings {
    /// Registers the native `DefineAnimTrigger` callback.
    fn register_anim_trigger_definition(&mut self) -> Result<(), BootstrapError>;
}

impl AnimTriggerDefinitionBindings for DefinitionRuntime {
    fn register_anim_trigger_definition(&mut self) -> Result<(), BootstrapError> {
        self.bind_runtime_value("DefineAnimTrigger", handle_definition)
    }
}

/// Handles one animation-trigger entry directly into definition state.
fn handle_definition(
    runtime: &mut DefinitionRuntime,
    call: &ScriptCall,
) -> Result<Value, GameplayError> {
    let definition = parse_definition(call)?;

    runtime
        .state_mut()
        .presentation_state
        .anim_triggers
        .push(definition);

    Ok(Value::int(1))
}

/// Parses one exact `DefineAnimTrigger` AnimSound definition.
fn parse_definition(call: &ScriptCall) -> Result<AnimTriggerDefinition, GameplayError> {
    call.require_arity(4, "DefineAnimTrigger")?;

    let values = call.values();
    let trigger_id = arg_int(
        values,
        0,
        &call.script,
        call.pc,
        "DefineAnimTrigger.triggerId",
    )?;
    let event_type = parse_event_type(values, &call.script, call.pc)?;
    let sound_name = arg_text(
        values,
        2,
        &call.script,
        call.pc,
        "DefineAnimTrigger.soundName",
    )?;

    if sound_name.trim().is_empty() {
        return Err(GameplayError::at(
            GameplayErrorKind::InvalidValue,
            &call.script,
            call.pc,
            "DefineAnimTrigger.soundName must not be empty",
        ));
    }

    let listener_relative = arg_bool(
        values,
        3,
        &call.script,
        call.pc,
        "DefineAnimTrigger.listenerRelative",
    )?;

    Ok(AnimTriggerDefinition {
        trigger_id,
        event_type,
        sound_name,
        listener_relative,
    })
}

/// Parses and validates one animation-trigger task-type token.
fn parse_event_type(
    values: &[DataValue],
    script: &str,
    pc: usize,
) -> Result<AnimTriggerEventType, GameplayError> {
    let value = values.get(1).ok_or_else(|| {
        GameplayError::at(
            GameplayErrorKind::MalformedCallback,
            script,
            pc,
            "DefineAnimTrigger missing event type",
        )
    })?;
    let name = match value {
        DataValue::Symbol { name } => name.as_str(),
        DataValue::Text { value } => value.as_str(),
        other => {
            return Err(GameplayError::invalid_value(
                script,
                pc,
                "DefineAnimTrigger.eventType",
                "task type symbol",
                other,
            ));
        }
    };

    AnimTriggerEventType::from_name(name).ok_or_else(|| {
        GameplayError::at(
            GameplayErrorKind::InvalidValue,
            script,
            pc,
            format!("DefineAnimTrigger.eventType: unsupported task type '{name}'"),
        )
    })
}

impl AnimTriggerDefinition {
    /// Returns the authored sound definition name for a sound trigger.
    #[must_use]
    pub fn sound_name(&self) -> Option<&str> {
        match self.event_type {
            AnimTriggerEventType::AnimSound => Some(&self.sound_name),
        }
    }

    /// Returns the authored listener-relative playback flag.
    #[must_use]
    pub fn trigger_flag(&self) -> bool {
        self.listener_relative
    }

    /// Loads every animation-trigger definition from `animtrigger/animtrigger.qvm`.
    ///
    /// A missing definition script yields an empty catalog so minimal synthetic
    /// data roots without trigger scripts still load; present scripts fail closed.
    pub fn load_all(root: &DataRoot) -> Result<Vec<Self>, GameplayError> {
        const LOGICAL_PATH: &str = "animtrigger/animtrigger.qvm";

        if root
            .read_relative(LOGICAL_PATH)
            .is_err_and(|error| error.kind() == AssetErrorKind::MissingFile)
        {
            return Ok(Vec::new());
        }

        load_definition_file(root, LOGICAL_PATH, |state| {
            std::mem::take(&mut state.presentation_state.anim_triggers)
        })
    }
}
