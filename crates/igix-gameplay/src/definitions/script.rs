//! Lazy native-callback evaluation helpers for definition script bindings.

use igix_assets::DataRoot;
use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, ScriptRuntime, Value, VmArguments};

use crate::error::{GameplayError, GameplayErrorKind, read_script_bytes};
use crate::value::DataValue;

use super::reader::ArgumentReader;
use super::state::DefinitionState;

/// Generic script runtime bound to gameplay-definition state.
pub(crate) type DefinitionRuntime = ScriptRuntime<DefinitionState>;

/// One evaluated native callback with raw and symbol-resolved argument values.
pub(crate) struct ScriptCall {
    /// Logical script path containing the callback.
    pub(crate) script: String,

    /// Code-relative callback PC.
    pub(crate) pc: usize,

    /// Script-visible callback name.
    pub(crate) name: String,

    /// Raw evaluated argument values preserving authored symbols.
    pub(crate) raw: Vec<DataValue>,

    /// Argument values with registered symbols resolved to their values.
    pub(crate) resolved: Vec<DataValue>,
}

impl ScriptCall {
    /// Evaluates all lazy callback arguments in declared order.
    pub(crate) fn evaluate(
        runtime: &mut DefinitionRuntime,
        arguments: &mut VmArguments<'_>,
    ) -> Result<Self, GameplayError> {
        let Some(current_call) = runtime.current_call() else {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::Bootstrap,
                "<definitions>",
                "definition callback invoked outside a script call",
            ));
        };
        let count = arguments.len();
        let mut raw = Vec::with_capacity(count);
        let mut resolved = Vec::with_capacity(count);

        for index in 0..count {
            let value = arguments
                .evaluate(runtime, index)
                .map_err(|error| GameplayError::from_bootstrap(&error))?;

            raw.push(DataValue::from_qvm(&value));
            resolved.push(DataValue::from_qvm(&runtime.resolve_value(value)));
        }

        Ok(Self {
            script: current_call.script,
            pc: current_call.pc,
            name: current_call.name,
            raw,
            resolved,
        })
    }

    /// Returns raw callback argument values.
    pub(crate) fn values(&self) -> &[DataValue] {
        &self.raw
    }

    /// Builds an argument reader over this callback's raw and resolved values.
    pub(crate) fn reader<'a>(&'a self, context: &'a str, start: usize) -> ArgumentReader<'a> {
        ArgumentReader::with_resolved(
            &self.raw,
            &self.resolved,
            &self.script,
            self.pc,
            context,
            start,
        )
    }

    /// Requires an exact callback argument count.
    pub(crate) fn require_arity(
        &self,
        expected: usize,
        context: &str,
    ) -> Result<(), GameplayError> {
        let found = self.values().len();

        if found == expected {
            return Ok(());
        }

        Err(GameplayError::malformed(
            &self.script,
            self.pc,
            format!("{context} expects {expected} arguments, found {found}"),
        ))
    }

    /// Requires at least a minimum callback argument count.
    pub(crate) fn require_min_arity(
        &self,
        minimum: usize,
        context: &str,
    ) -> Result<(), GameplayError> {
        let found = self.values().len();

        if found >= minimum {
            return Ok(());
        }

        Err(GameplayError::malformed(
            &self.script,
            self.pc,
            format!("{context} expects at least {minimum} arguments, found {found}"),
        ))
    }
}

/// Callback shape returning one explicit QVM value.
pub(crate) trait RuntimeValueCallback:
    Fn(&mut DefinitionRuntime, &ScriptCall) -> Result<Value, GameplayError> + Send + Sync + 'static
{
}

impl<T> RuntimeValueCallback for T where
    T: Fn(&mut DefinitionRuntime, &ScriptCall) -> Result<Value, GameplayError>
        + Send
        + Sync
        + 'static
{
}

/// Callback shape mutating the definition runtime and returning unit.
pub(crate) trait RuntimeCallCallback:
    Fn(&mut DefinitionRuntime, &ScriptCall) -> Result<(), GameplayError> + Send + Sync + 'static
{
}

impl<T> RuntimeCallCallback for T where
    T: Fn(&mut DefinitionRuntime, &ScriptCall) -> Result<(), GameplayError> + Send + Sync + 'static
{
}

/// Callback shape receiving child frame ids for nested callbacks.
pub(crate) trait RuntimeFrameCallback:
    Fn(&mut DefinitionRuntime, Option<u64>, Option<u64>, &ScriptCall) -> Result<(), GameplayError>
    + Send
    + Sync
    + 'static
{
}

impl<T> RuntimeFrameCallback for T where
    T: Fn(
            &mut DefinitionRuntime,
            Option<u64>,
            Option<u64>,
            &ScriptCall,
        ) -> Result<(), GameplayError>
        + Send
        + Sync
        + 'static
{
}

/// Callback shape receiving only definition state.
pub(crate) trait StateCallCallback:
    Fn(&mut DefinitionState, &ScriptCall) -> Result<(), GameplayError> + Send + Sync + 'static
{
}

impl<T> StateCallCallback for T where
    T: Fn(&mut DefinitionState, &ScriptCall) -> Result<(), GameplayError> + Send + Sync + 'static
{
}

/// Definition runtime callback binding and script execution operations.
pub(crate) trait DefinitionRuntimeBindings {
    /// Registers one native callback whose handler returns an explicit value.
    fn bind_runtime_value<F>(
        &mut self,
        callback_name: &str,
        value_handler: F,
    ) -> Result<(), BootstrapError>
    where
        F: RuntimeValueCallback;

    /// Registers one native callback whose handler receives the definition runtime.
    fn bind_runtime_call<F>(
        &mut self,
        callback_name: &str,
        runtime_callback: F,
    ) -> Result<(), BootstrapError>
    where
        F: RuntimeCallCallback;

    /// Registers one native callback that may own nested child callbacks.
    fn bind_frame_call<F>(
        &mut self,
        callback_name: &str,
        frame_handler: F,
    ) -> Result<(), BootstrapError>
    where
        F: RuntimeFrameCallback;

    /// Registers one native callback whose handler only needs definition state.
    fn bind_call<F>(&mut self, callback_name: &str, state_handler: F) -> Result<(), BootstrapError>
    where
        F: StateCallCallback;

    /// Runs one definition script file through a bound definition runtime.
    fn run_definition_script(
        &mut self,
        root: &DataRoot,
        logical_path: &str,
    ) -> Result<(), GameplayError>;

    /// Decodes and runs one definition script byte buffer through a runtime.
    fn run_script_bytes(&mut self, logical_path: &str, bytes: &[u8]) -> Result<(), GameplayError>;
}

impl DefinitionRuntimeBindings for DefinitionRuntime {
    fn bind_runtime_value<F>(&mut self, name: &str, handler: F) -> Result<(), BootstrapError>
    where
        F: RuntimeValueCallback,
    {
        bind(self, name, move |runtime, arguments| {
            let call = ScriptCall::evaluate(runtime, arguments)?;

            handler(runtime, &call)
        })
    }

    fn bind_runtime_call<F>(&mut self, name: &str, callback: F) -> Result<(), BootstrapError>
    where
        F: RuntimeCallCallback,
    {
        self.bind_runtime_value(name, move |runtime, call| {
            callback(runtime, call)?;

            Ok(Value::Unit)
        })
    }

    fn bind_frame_call<F>(&mut self, name: &str, handler: F) -> Result<(), BootstrapError>
    where
        F: RuntimeFrameCallback,
    {
        bind(self, name, move |runtime, arguments| {
            let frame = runtime.current_call_id();
            let parent = runtime.parent_call_id();
            let call = ScriptCall::evaluate(runtime, arguments)?;

            handler(runtime, frame, parent, &call)?;

            Ok(Value::Unit)
        })
    }

    fn bind_call<F>(&mut self, name: &str, handler: F) -> Result<(), BootstrapError>
    where
        F: StateCallCallback,
    {
        self.bind_runtime_call(name, move |runtime, call| {
            handler(runtime.state_mut(), call)
        })
    }

    fn run_definition_script(
        &mut self,
        root: &DataRoot,
        logical_path: &str,
    ) -> Result<(), GameplayError> {
        let bytes = read_script_bytes(root, logical_path)?;

        self.run_script_bytes(logical_path, &bytes)
    }

    fn run_script_bytes(&mut self, logical_path: &str, bytes: &[u8]) -> Result<(), GameplayError> {
        let script =
            QvmFile::parse(bytes).map_err(|error| GameplayError::from_qvm(logical_path, &error))?;

        self.validate_calls(logical_path, &script)
            .map_err(|error| GameplayError::from_bootstrap(&error))?;

        let result = self.run(logical_path, &script);

        if let Some(error) = self.state_mut().take_failure() {
            return Err(error);
        }

        result
            .map(|_| ())
            .map_err(|error| GameplayError::from_bootstrap(&error))
    }
}

/// Registers one native definition callback with domain-error propagation.
fn bind<F>(runtime: &mut DefinitionRuntime, name: &str, handler: F) -> Result<(), BootstrapError>
where
    F: for<'a> Fn(&mut DefinitionRuntime, &mut VmArguments<'a>) -> Result<Value, GameplayError>
        + Send
        + Sync
        + 'static,
{
    runtime
        .registry_mut()
        .register_function(name, move |runtime, args| {
            let result = handler(runtime, args);

            match result {
                Ok(value) => Ok(value),
                Err(error) => fail_call(runtime, error),
            }
        })
}

/// Records one domain failure and returns a bootstrap host failure.
fn fail_call(
    runtime: &mut DefinitionRuntime,
    error: GameplayError,
) -> Result<Value, BootstrapError> {
    let script = error.input().to_owned();
    let pc = error.offset();
    let reason = error.to_string();

    runtime.state_mut().record_failure(error);

    Err(BootstrapError::builder()
        .script(&script)
        .pc(pc)
        .reason(reason)
        .build())
}

impl GameplayError {
    /// Builds a bootstrap host failure for a duplicate registration condition.
    pub(crate) fn duplicate_binding(script: &str, pc: usize, reason: String) -> Self {
        Self::at(GameplayErrorKind::DuplicateDefinition, script, pc, reason)
    }
}

/// Loads one definition script file and extracts its accumulated state.
pub(crate) fn load_definition_file<T>(
    root: &DataRoot,
    logical_path: &str,
    extract: impl FnOnce(&mut DefinitionState) -> T,
) -> Result<T, GameplayError> {
    let mut runtime = super::definition_runtime()?;

    runtime.run_definition_script(root, logical_path)?;

    Ok(extract(runtime.state_mut()))
}

/// Registers one script constant in the runtime binding registry.
pub(crate) fn register_constant<S>(
    runtime: &mut igix_qvm::ScriptRuntime<S>,
    call: &ScriptCall,
    name: &str,
    value: i32,
) -> Result<(), GameplayError> {
    if runtime.registry().contains_constant(name) {
        return Err(GameplayError::duplicate_binding(
            &call.script,
            call.pc,
            format!("duplicate script constant '{name}'"),
        ));
    }

    runtime
        .registry_mut()
        .register_constant(name, Value::Int { value })
        .map_err(|error| GameplayError::from_bootstrap(&error))
}

/// Lists QVM script logical paths beneath one data-root directory recursively.
pub(crate) fn list_script_files(
    root: &DataRoot,
    relative: &str,
) -> Result<Vec<String>, GameplayError> {
    let directory = root.path().join(relative);
    let mut files = Vec::new();

    if directory.is_dir() {
        collect_script_files(root, &directory, &mut files)?;
    }

    files.sort();

    Ok(files)
}

/// Recursively collects QVM files under one directory in logical-path form.
fn collect_script_files(
    root: &DataRoot,
    directory: &std::path::Path,
    output: &mut Vec<String>,
) -> Result<(), GameplayError> {
    let entries = std::fs::read_dir(directory).map_err(|error| {
        GameplayError::without_offset(
            GameplayErrorKind::Asset,
            "definitions",
            format!("cannot read script directory: {}", error.kind()),
        )
    })?;

    for entry in entries {
        let entry = entry.map_err(|error| {
            GameplayError::without_offset(
                GameplayErrorKind::Asset,
                "definitions",
                format!("cannot read script entry: {}", error.kind()),
            )
        })?;
        let path = entry.path();

        if path.is_dir() {
            collect_script_files(root, &path, output)?;
        } else if path.extension().and_then(|value| value.to_str()) == Some("qvm") {
            let relative = path.strip_prefix(root.path()).map_err(|_| {
                GameplayError::without_offset(
                    GameplayErrorKind::Asset,
                    "definitions",
                    "script path is outside the data root",
                )
            })?;

            output.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }

    Ok(())
}
