//! Schema-free recording host and callback traits for the QVM interpreter.

use std::collections::HashMap;

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::value::Value;
use crate::vm::VmArguments;

/// Closed set of native callbacks recorded during mission and config loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallbackKind {
    /// `DefineMission` manifest callback.
    DefineMission,

    /// `Task_DeclareParameters` metadata callback.
    TaskDeclareParameters,

    /// `Task_New` raw task record callback.
    TaskNew,

    /// `CreateTerrainTileMap` terrain tile map callback.
    CreateTerrainTileMap,

    /// `CreateTerrainMaterial` terrain material table callback.
    CreateTerrainMaterial,

    /// `DefineMagicObj` attachment magic-object definition callback.
    DefineMagicObj,

    /// `DefineWeaponType` baseline weapon definition callback.
    DefineWeaponType,

    /// `DefineAmmoType` ammunition definition callback.
    DefineAmmoType,

    /// `DefineHumanPlayerGeneral` player tuning callback.
    DefineHumanPlayerGeneral,

    /// `DefineHumanPlayerWeaponCycle` ordered weapon-cycle callback.
    DefineHumanPlayerWeaponCycle,

    /// `DefineHumanPlayerWeaponCategory` weapon selection-group callback.
    DefineHumanPlayerWeaponCategory,

    /// `DefineHumanPlayerAmmoLimit` reserve-limit callback.
    DefineHumanPlayerAmmoLimit,

    /// `SetActiveMaterial` material index selection callback.
    SetActiveMaterial,

    /// `DefineQMaterial` material render/audio values callback.
    DefineQMaterial,

    /// `DefineGameMaterial` gameplay material definition callback.
    DefineGameMaterial,

    /// `DefineGroup` sound definition group callback.
    DefineGroup,

    /// `DefineSound` sound definition callback.
    DefineSound,

    /// `DefineGraph` parameter-envelope sound graph callback.
    DefineGraph,

    /// `DefineTriggerOnce` edge-triggered sound callback.
    DefineTriggerOnce,
}

impl CallbackKind {
    /// Maps a native symbol name to one of the allowed recording callbacks.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "DefineMission" => Some(Self::DefineMission),
            "Task_DeclareParameters" => Some(Self::TaskDeclareParameters),
            "Task_New" => Some(Self::TaskNew),
            "CreateTerrainTileMap" => Some(Self::CreateTerrainTileMap),
            "CreateTerrainMaterial" => Some(Self::CreateTerrainMaterial),
            "DefineMagicObj" => Some(Self::DefineMagicObj),
            "DefineWeaponType" => Some(Self::DefineWeaponType),
            "DefineAmmoType" => Some(Self::DefineAmmoType),
            "DefineHumanPlayerGeneral" => Some(Self::DefineHumanPlayerGeneral),
            "DefineHumanPlayerWeaponCycle" => Some(Self::DefineHumanPlayerWeaponCycle),
            "DefineHumanPlayerWeaponCategory" => Some(Self::DefineHumanPlayerWeaponCategory),
            "DefineHumanPlayerAmmoLimit" => Some(Self::DefineHumanPlayerAmmoLimit),
            "SetActiveMaterial" => Some(Self::SetActiveMaterial),
            "DefineQMaterial" => Some(Self::DefineQMaterial),
            "DefineGameMaterial" => Some(Self::DefineGameMaterial),
            "DefineGroup" => Some(Self::DefineGroup),
            "DefineSound" => Some(Self::DefineSound),
            "DefineGraph" => Some(Self::DefineGraph),
            "DefineTriggerOnce" => Some(Self::DefineTriggerOnce),
            _ => None,
        }
    }

    /// Returns the exact callback symbol name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DefineMission => "DefineMission",
            Self::TaskDeclareParameters => "Task_DeclareParameters",
            Self::TaskNew => "Task_New",
            Self::CreateTerrainTileMap => "CreateTerrainTileMap",
            Self::CreateTerrainMaterial => "CreateTerrainMaterial",
            Self::DefineMagicObj => "DefineMagicObj",
            Self::DefineWeaponType => "DefineWeaponType",
            Self::DefineAmmoType => "DefineAmmoType",
            Self::DefineHumanPlayerGeneral => "DefineHumanPlayerGeneral",
            Self::DefineHumanPlayerWeaponCycle => "DefineHumanPlayerWeaponCycle",
            Self::DefineHumanPlayerWeaponCategory => "DefineHumanPlayerWeaponCategory",
            Self::DefineHumanPlayerAmmoLimit => "DefineHumanPlayerAmmoLimit",
            Self::SetActiveMaterial => "SetActiveMaterial",
            Self::DefineQMaterial => "DefineQMaterial",
            Self::DefineGameMaterial => "DefineGameMaterial",
            Self::DefineGroup => "DefineGroup",
            Self::DefineSound => "DefineSound",
            Self::DefineGraph => "DefineGraph",
            Self::DefineTriggerOnce => "DefineTriggerOnce",
        }
    }
}

/// One recorded native callback invocation with script path, PC and arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedCall {
    /// Logical script path supplied to the interpreter run.
    pub script: String,

    /// Code-relative program counter of the CALL instruction.
    pub pc: usize,

    /// Callback category resolved from the call target symbol.
    pub callback: CallbackKind,

    /// Evaluated argument values in declared argument-block order.
    pub arguments: Vec<Value>,
}

/// Native callback and script-symbol host used by the QVM interpreter.
///
/// Callback implementations receive a lazy argument cursor and may evaluate
/// argument blocks in whatever order the native callback requires. This is
/// required for live task creation, where trailing arguments may execute
/// nested callbacks under a newly-created task context.
pub trait VmHost {
    /// Invokes one native callback with lazy argument access.
    fn call(
        &mut self,
        script: &str,
        pc: usize,
        name: &str,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError>;

    /// Reads a script-visible symbol, returning `None` when it is unknown.
    fn read_symbol(&mut self, name: &str) -> Result<Option<Value>, BootstrapError>;

    /// Writes a script-visible symbol and returns the stored value.
    fn write_symbol(&mut self, name: &str, value: Value) -> Result<Value, BootstrapError>;

    /// Returns the host callback counter used in execution summaries.
    fn callback_count(&self) -> usize {
        0
    }
}

/// Recording host accumulating calls without native task lifecycle behavior.
#[derive(Debug, Clone, Default)]
pub struct RecordingHost {
    /// Calls captured in execution order.
    calls: Vec<RecordedCall>,

    /// Script variables written through ASSIGN during interpretation.
    symbols: HashMap<String, Value>,
}

impl RecordingHost {
    /// Creates an empty recording host.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all recorded calls in execution order.
    #[must_use]
    pub fn calls(&self) -> &[RecordedCall] {
        &self.calls
    }

    /// Discards all recorded calls and variables while keeping the host reusable.
    pub fn clear(&mut self) {
        self.calls.clear();
        self.symbols.clear();
    }

    /// Declares a script-visible symbol value for tests or simple loaders.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Value) {
        self.symbols.insert(name.into(), value);
    }

    /// Returns a script-visible symbol value when present.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<&Value> {
        self.symbols.get(name)
    }

    /// Records one callback invocation and returns a unit value.
    pub(crate) fn invoke(
        &mut self,
        script: &str,
        pc: usize,
        name: &str,
        arguments: Vec<Value>,
    ) -> Result<Value, BootstrapError> {
        let callback = CallbackKind::from_name(name).ok_or_else(|| {
            BootstrapError::new(
                BootstrapErrorKind::UnknownCallback,
                script,
                Some(pc),
                format!("unknown native callback '{name}'"),
            )
        })?;

        self.calls.push(RecordedCall {
            script: script.to_owned(),
            pc,
            callback,
            arguments,
        });

        Ok(Value::Unit)
    }
}

impl VmHost for RecordingHost {
    fn call(
        &mut self,
        script_path: &str,
        call_pc: usize,
        callback: &str,
        args: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let mut values = Vec::with_capacity(args.len());

        for index in 0..args.len() {
            values.push(args.evaluate(self, index)?);
        }

        self.invoke(script_path, call_pc, callback, values)
    }

    fn read_symbol(&mut self, name: &str) -> Result<Option<Value>, BootstrapError> {
        Ok(self.symbols.get(name).cloned())
    }

    fn write_symbol(&mut self, name: &str, value: Value) -> Result<Value, BootstrapError> {
        self.symbols.insert(name.to_owned(), value.clone());

        Ok(value)
    }

    fn callback_count(&self) -> usize {
        self.calls.len()
    }
}
