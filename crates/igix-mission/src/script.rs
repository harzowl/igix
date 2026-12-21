//! Native mission bootstrap callback evaluation and runtime helpers.

use std::ops::{Deref, DerefMut};

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, ScriptRuntime, Value, VmArguments};

use crate::builder::Builder;
use crate::error::{MissionError, MissionErrorKind};

/// Mission bootstrap runtime bound to incremental extraction state.
pub(crate) struct MissionRuntime {
    /// Underlying script runtime carrying the mission builder state.
    inner: ScriptRuntime<Builder>,
}

impl Deref for MissionRuntime {
    type Target = ScriptRuntime<Builder>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for MissionRuntime {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl MissionRuntime {
    /// Builds the native callback runtime for mission bootstrap scripts.
    pub(crate) fn new() -> Result<Self, BootstrapError> {
        let mut runtime = Self {
            inner: ScriptRuntime::new(Builder::new()),
        };

        bind_callback(&mut runtime, "DefineMission", Builder::set_manifest)?;
        bind_callback(
            &mut runtime,
            "Task_DeclareParameters",
            Builder::add_declaration,
        )?;
        bind_callback(&mut runtime, "Task_New", Builder::add_task)?;
        bind_callback(&mut runtime, "CreateTerrainTileMap", Builder::add_tile_map)?;
        bind_callback(&mut runtime, "CreateTerrainMaterial", Builder::add_material)?;

        Ok(runtime)
    }

    /// Consumes the runtime and returns its accumulated mission builder.
    pub(crate) fn into_state(self) -> Builder {
        self.inner.into_state()
    }

    /// Executes one decoded/bootstrap script into this mission runtime.
    pub(crate) fn run_script_bytes(
        &mut self,
        logical_path: &str,
        bytes: &[u8],
    ) -> Result<(), MissionError> {
        let script =
            QvmFile::parse(bytes).map_err(|error| MissionError::from_qvm(logical_path, &error))?;
        self.inner
            .validate_calls(logical_path, &script)
            .map_err(|error| MissionError::from_bootstrap(&error))?;

        let execution = self.inner.run(logical_path, &script);

        match self.inner.state_mut().take_pending_failure() {
            Some(error) => Err(error),
            None => execution
                .map(|_| ())
                .map_err(|error| MissionError::from_bootstrap(&error)),
        }
    }

    /// Reads, parses and executes one mission bootstrap script file.
    pub(crate) fn run_script_file(
        &mut self,
        root: &DataRoot,
        logical_path: &str,
    ) -> Result<(), MissionError> {
        let bytes = root
            .read_relative(logical_path)
            .map_err(|error| MissionError::from_asset(&error))?;

        self.run_script_bytes(logical_path, &bytes)
    }
}

/// Evaluates all lazy callback arguments into one raw script call record.
pub(crate) fn evaluate_call<S>(
    runtime: &mut ScriptRuntime<S>,
    arguments: &mut VmArguments<'_>,
) -> Result<igix_qvm::RecordedCall, MissionError> {
    let Some(current_call) = runtime.current_call() else {
        return Err(MissionError::without_offset(
            MissionErrorKind::Bootstrap,
            "<bootstrap>",
            "mission callback invoked outside a script call",
        ));
    };
    let count = arguments.len();
    let mut values = Vec::with_capacity(count);

    for index in 0..count {
        let value = arguments
            .evaluate(runtime, index)
            .map_err(|error| MissionError::from_bootstrap(&error))?;

        values.push(value);
    }

    Ok(igix_qvm::RecordedCall {
        script: current_call.script,
        pc: current_call.pc,
        name: current_call.name,
        arguments: values,
    })
}

/// Registers one mission callback that updates builder state directly.
fn bind_callback<F>(
    runtime: &mut MissionRuntime,
    name: &str,
    handler: F,
) -> Result<(), BootstrapError>
where
    F: Fn(&mut Builder, &igix_qvm::RecordedCall) -> Result<(), MissionError>
        + Send
        + Sync
        + 'static,
{
    runtime
        .registry_mut()
        .register_function(name, move |runtime, arguments| {
            let call = match evaluate_call(runtime, arguments) {
                Ok(call) => call,
                Err(error) => return fail_callback(runtime, error),
            };
            let result = handler(runtime.state_mut(), &call);

            match result {
                Ok(()) => Ok(Value::Unit),
                Err(error) => fail_callback(runtime, error),
            }
        })
}

/// Records one mission error and returns a bootstrap host failure.
pub(crate) fn fail_callback<S: FailureState>(
    runtime: &mut ScriptRuntime<S>,
    error: MissionError,
) -> Result<Value, BootstrapError> {
    let failure = BootstrapError::builder()
        .script(error.input())
        .pc(error.offset())
        .reason(error.to_string())
        .build();

    runtime.state_mut().record_failure(error);

    Err(failure)
}

/// Host state that can retain the first mission callback failure.
pub(crate) trait FailureState {
    /// Stores one domain failure without overwriting an earlier one.
    fn record_failure(&mut self, error: MissionError);
}

impl FailureState for Builder {
    fn record_failure(&mut self, error: MissionError) {
        Builder::record_failure(self, error);
    }
}
