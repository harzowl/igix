//! Schema-free recording host for the closed-set native callbacks.

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::value::Value;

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

/// Recording host accumulating calls without native task lifecycle behavior.
#[derive(Debug, Clone, Default)]
pub struct RecordingHost {
    /// Calls captured in execution order.
    calls: Vec<RecordedCall>,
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

    /// Discards all recorded calls while keeping the host reusable.
    pub fn clear(&mut self) {
        self.calls.clear();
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
