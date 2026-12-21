//! Animation-trigger definition script and native `DefineAnimTrigger` binding.

use igix_assets::{AssetErrorKind, DataRoot};
use igix_qvm::{BootstrapError, Value};

use crate::error::{GameplayError, GameplayErrorKind};
use crate::value::DataValue;
use crate::value::arg_int;

use super::script::{
    DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall, load_definition_file,
};

/// One animation-trigger entry defined by `animtrigger/animtrigger.qvm`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimTriggerDefinition {
    /// Trigger id matched against animation clip event ids.
    pub trigger_id: i32,

    /// Type-specific trailing trigger payload preserved losslessly.
    pub payload: Vec<DataValue>,

    /// Event/task type token preserved as authored.
    pub event_type: DataValue,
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
    if call.values().len() < 2 {
        return Err(GameplayError::at(
            GameplayErrorKind::MalformedCallback,
            &call.script,
            call.pc,
            "DefineAnimTrigger expects trigger id and event type arguments",
        ));
    }

    let trigger_id = arg_int(
        call.values(),
        0,
        &call.script,
        call.pc,
        "DefineAnimTrigger.triggerId",
    )?;
    let definition = AnimTriggerDefinition {
        trigger_id,
        payload: call.values()[2..].to_vec(),
        event_type: call.values()[1].clone(),
    };

    runtime
        .state_mut()
        .presentation_state
        .anim_triggers
        .push(definition);

    Ok(Value::int(1))
}

impl AnimTriggerDefinition {
    /// Returns the authored sound definition name for a sound trigger.
    #[must_use]
    pub fn sound_name(&self) -> Option<&str> {
        if self.event_type.as_symbol() != Some("TASKTYPE_ANIMSOUND") {
            return None;
        }

        self.payload.first().and_then(crate::DataValue::as_text)
    }

    /// Returns the authored trigger owner/global selector boolean.
    #[must_use]
    pub fn trigger_flag(&self) -> bool {
        matches!(
            self.payload.get(1),
            Some(crate::DataValue::Bool { value: true })
        )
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
