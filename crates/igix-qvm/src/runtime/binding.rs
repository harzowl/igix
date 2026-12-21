//! Native function and value binding registry for the generic script runtime.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::expression::Scalar;
use crate::host::RecordedCall;
use crate::runtime::ScriptRuntime;
use crate::value::Value;
use crate::vm::VmArguments;

/// Shared native function callback invoked by a QVM `CALL`.
type NativeCall<S> = Arc<
    dyn for<'a> Fn(&mut ScriptRuntime<S>, &mut VmArguments<'a>) -> Result<Value, BootstrapError>
        + Send
        + Sync,
>;

/// Shared native function callback invoked from a dynamic expression.
type NativeExpressionCall<S> =
    Arc<dyn Fn(&mut ScriptRuntime<S>, &[Scalar]) -> Result<Scalar, BootstrapError> + Send + Sync>;

/// Registry of script-visible native functions/commands and value constants.
pub struct NativeRegistry<S> {
    /// Native bytecode callable bindings keyed by script identifier.
    functions: BTreeMap<String, NativeCall<S>>,

    /// Native expression callable bindings keyed by script identifier.
    expression_functions: BTreeMap<String, NativeExpressionCall<S>>,

    /// Read-only script constants such as `TRUE` and `ON`.
    constants: BTreeMap<String, Value>,
}

impl<S> Default for NativeRegistry<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> NativeRegistry<S> {
    /// Creates a registry preloaded with the built-in script constants.
    #[must_use]
    pub fn new() -> Self {
        let mut registry = Self {
            functions: BTreeMap::new(),
            expression_functions: BTreeMap::new(),
            constants: BTreeMap::new(),
        };

        registry.seed_standard_constants();

        registry
    }

    /// Registers one native function or command under a script-visible name.
    pub fn register_function<F>(
        &mut self,
        name: impl Into<String>,
        handler: F,
    ) -> Result<(), BootstrapError>
    where
        F: for<'a> Fn(&mut ScriptRuntime<S>, &mut VmArguments<'a>) -> Result<Value, BootstrapError>
            + Send
            + Sync
            + 'static,
    {
        let name = name.into();
        let conflict = self.functions.contains_key(&name);

        self.ensure_name_available(&name, conflict)?;
        self.functions.insert(name, Arc::new(handler));

        Ok(())
    }

    /// Registers one callback that evaluates its arguments and records the call.
    pub fn register_recording_function(
        &mut self,
        name: impl Into<String>,
    ) -> Result<(), BootstrapError> {
        self.register_function(name, |runtime, arguments| {
            let Some(current_call) = runtime.current_call() else {
                return Err(BootstrapError::without_pc(
                    BootstrapErrorKind::HostFailure,
                    "<recording>",
                    "recording callback invoked outside a script call",
                ));
            };
            let mut values = Vec::with_capacity(arguments.len());

            for index in 0..arguments.len() {
                values.push(arguments.evaluate(runtime, index)?);
            }

            runtime.record_call(RecordedCall {
                script: current_call.script,
                pc: current_call.pc,
                name: current_call.name,
                arguments: values,
            });

            Ok(Value::Unit)
        })
    }

    /// Registers one native function callable from dynamic expressions.
    pub fn register_expression_function<F>(
        &mut self,
        name: impl Into<String>,
        handler: F,
    ) -> Result<(), BootstrapError>
    where
        F: Fn(&mut ScriptRuntime<S>, &[Scalar]) -> Result<Scalar, BootstrapError>
            + Send
            + Sync
            + 'static,
    {
        let name = name.into();
        let conflict = self.expression_functions.contains_key(&name);

        self.ensure_name_available(&name, conflict)?;
        self.expression_functions.insert(name, Arc::new(handler));

        Ok(())
    }

    /// Registers one read-only value constant under a script-visible name.
    pub fn register_constant(
        &mut self,
        name: impl Into<String>,
        value: Value,
    ) -> Result<(), BootstrapError> {
        let name = name.into();
        let conflict = self.constants.contains_key(&name)
            || self.functions.contains_key(&name)
            || self.expression_functions.contains_key(&name);

        self.ensure_name_available(&name, conflict)?;
        self.constants.insert(name, value);

        Ok(())
    }

    /// Rejects duplicate or constant-colliding script-visible binding names.
    fn ensure_name_available(&self, name: &str, conflict: bool) -> Result<(), BootstrapError> {
        if conflict || self.constants.contains_key(name) {
            return Err(duplicate_binding(name));
        }

        Ok(())
    }

    /// Reports whether a native function binding exists.
    #[must_use]
    pub fn contains_function(&self, name: &str) -> bool {
        self.functions.contains_key(name)
    }

    /// Reports whether an expression function binding exists.
    #[must_use]
    pub fn contains_expression_function(&self, name: &str) -> bool {
        self.expression_functions.contains_key(name)
    }

    /// Reports whether a read-only constant exists.
    #[must_use]
    pub fn contains_constant(&self, name: &str) -> bool {
        self.constants.contains_key(name)
    }

    /// Returns the registered native function names in deterministic order.
    pub fn function_names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    /// Returns the registered value constant names in deterministic order.
    pub fn constant_names(&self) -> impl Iterator<Item = &str> {
        self.constants.keys().map(String::as_str)
    }

    /// Clones one native callable for invocation outside the registry borrow.
    pub(crate) fn function(&self, name: &str) -> Option<NativeCall<S>> {
        self.functions.get(name).cloned()
    }

    /// Clones one expression callable for invocation outside the registry borrow.
    pub(crate) fn expression_function(&self, name: &str) -> Option<NativeExpressionCall<S>> {
        self.expression_functions.get(name).cloned()
    }

    /// Reads one read-only constant value from the registry.
    pub(crate) fn constant(&self, name: &str) -> Option<&Value> {
        self.constants.get(name)
    }

    /// Installs the built-in retail script constants shared by all scripts.
    fn seed_standard_constants(&mut self) {
        let entries = [
            ("TRUE", 1),
            ("ON", 1),
            ("FALSE", 0),
            ("OFF", 0),
            ("SCRIPT_WARNINGLEVEL_NO_WARNINGS", 0),
            ("SCRIPT_WARNINGLEVEL_NORMAL", 1),
            ("SCRIPT_WARNINGLEVEL_HIGH", 2),
            ("GAME_FREQUENCY", 30),
            ("WORLD_METER", 4096),
        ];

        for (name, value) in entries {
            self.constants.insert(name.to_owned(), Value::Int { value });
        }

        self.constants.insert(
            "MATH_PI".to_owned(),
            Value::Float {
                value: std::f32::consts::PI,
            },
        );
    }
}

impl<S> fmt::Debug for NativeRegistry<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NativeRegistry")
            .field("functions", &self.functions.keys().collect::<Vec<_>>())
            .field(
                "expression_functions",
                &self.expression_functions.keys().collect::<Vec<_>>(),
            )
            .field("constants", &self.constants.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// Builds a duplicate native binding diagnostic.
fn duplicate_binding(name: &str) -> BootstrapError {
    BootstrapError::without_pc(
        BootstrapErrorKind::DuplicateNativeBinding,
        name,
        format!("native script binding '{name}' is already registered"),
    )
}
