//! Animation-trigger definition script and native `DefineAnimTrigger` binding.

use igix_assets::DataRoot;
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
    /// Loads every animation-trigger definition from `animtrigger/animtrigger.qvm`.
    pub fn load_all(root: &DataRoot) -> Result<Vec<Self>, GameplayError> {
        load_definition_file(root, "animtrigger/animtrigger.qvm", |state| {
            std::mem::take(&mut state.presentation_state.anim_triggers)
        })
    }
}
