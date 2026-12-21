//! Native mission bootstrap callback evaluation and runtime helpers.

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, ScriptRuntime, Value, VmArguments};

use crate::builder::Builder;
use crate::error::{MissionError, MissionErrorKind};

/// Generic script runtime bound to incremental mission extraction state.
pub(crate) type MissionRuntime = ScriptRuntime<Builder>;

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
    let failure = BootstrapError::host_failure(error.input(), error.offset(), error.to_string());

    runtime.state_mut().record_failure(error);

    Err(failure)
}

/// Host state that can retain the first mission callback failure.
pub(crate) trait FailureState {
    /// Stores one domain failure without overwriting an earlier one.
    fn record_failure(&mut self, error: MissionError);
}

/// Builds the native callback runtime for mission bootstrap scripts.
pub(crate) fn mission_runtime() -> Result<MissionRuntime, BootstrapError> {
    let mut runtime = ScriptRuntime::new(Builder::new());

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

/// Executes one decoded/bootstrap script into a mission runtime.
pub(crate) fn run_script_bytes(
    runtime: &mut MissionRuntime,
    logical_path: &str,
    bytes: &[u8],
) -> Result<(), MissionError> {
    let script =
        QvmFile::parse(bytes).map_err(|error| MissionError::from_qvm(logical_path, &error))?;
    runtime
        .validate_calls(logical_path, &script)
        .map_err(|error| MissionError::from_bootstrap(&error))?;

    let execution = runtime.run(logical_path, &script);

    match runtime.state_mut().take_pending_failure() {
        Some(error) => Err(error),
        None => execution
            .map(|_| ())
            .map_err(|error| MissionError::from_bootstrap(&error)),
    }
}

/// Reads, parses and executes one mission bootstrap script file.
pub(crate) fn run_script_file(
    runtime: &mut MissionRuntime,
    root: &DataRoot,
    logical_path: &str,
) -> Result<(), MissionError> {
    let bytes = root
        .read_relative(logical_path)
        .map_err(|error| MissionError::from_asset(&error))?;

    run_script_bytes(runtime, logical_path, &bytes)
}

impl FailureState for Builder {
    fn record_failure(&mut self, error: MissionError) {
        Builder::record_failure(self, error);
    }
}
