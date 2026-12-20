//! Generic QVM script runtime host with persistent symbols and native bindings.

use std::fmt;

use igix_formats_qvm::QvmFile;

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::VmHost;
use crate::interpreter::{ExecutionLimits, ExecutionSummary, Interpreter};
use crate::runtime::binding::NativeRegistry;
use crate::runtime::symbols::{ScopeId, ScriptSymbols};
use crate::value::Value;
use crate::vm::VmArguments;

/// Reusable QVM script runtime with host state, symbol scopes and native bindings.
pub struct ScriptRuntime<S> {
    /// Host-owned subsystem state accessible from native callbacks.
    state: S,

    /// Persistent global and active task-local script symbols.
    symbols: ScriptSymbols,

    /// Script-visible native functions and constants.
    registry: NativeRegistry<S>,

    /// Native callback invocations completed by this runtime.
    callbacks: usize,
}

impl<S> ScriptRuntime<S> {
    /// Creates a runtime with the supplied host state and standard constants.
    #[must_use]
    pub fn new(state: S) -> Self {
        Self::with_registry(state, NativeRegistry::new())
    }

    /// Creates a runtime with an existing prepared native registry.
    #[must_use]
    pub fn with_registry(state: S, registry: NativeRegistry<S>) -> Self {
        Self {
            state,
            symbols: ScriptSymbols::new(),
            registry,
            callbacks: 0,
        }
    }

    /// Returns immutable host state.
    #[must_use]
    pub fn state(&self) -> &S {
        &self.state
    }

    /// Returns mutable host state for callback implementations and tests.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }

    /// Returns immutable script symbol storage.
    #[must_use]
    pub fn symbols(&self) -> &ScriptSymbols {
        &self.symbols
    }

    /// Returns mutable script symbol storage.
    pub fn symbols_mut(&mut self) -> &mut ScriptSymbols {
        &mut self.symbols
    }

    /// Returns the native binding registry.
    #[must_use]
    pub fn registry(&self) -> &NativeRegistry<S> {
        &self.registry
    }

    /// Returns the mutable native binding registry.
    pub fn registry_mut(&mut self) -> &mut NativeRegistry<S> {
        &mut self.registry
    }

    /// Sets one symbol through active scopes or globals.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Value) {
        self.symbols.write(&name.into(), value);
    }

    /// Sets one global symbol regardless of active scopes.
    pub fn set_global_symbol(&mut self, name: impl Into<String>, value: Value) {
        self.symbols.set_global(name, value);
    }

    /// Resolves a symbol through scopes and constants.
    #[must_use]
    pub fn symbol_value(&self, name: &str) -> Option<Value> {
        self.symbols
            .read(name)
            .or_else(|| self.registry.constant(name).cloned())
    }

    /// Resolves an identifier value through symbols and constants when known.
    #[must_use]
    pub fn resolve_value(&self, value: Value) -> Value {
        match value {
            Value::Identifier { name } => self
                .symbol_value(&name)
                .unwrap_or(Value::Identifier { name }),
            other => other,
        }
    }

    /// Allocates a persistent task-local symbol scope.
    pub fn create_scope(&mut self) -> ScopeId {
        self.symbols.create_scope()
    }

    /// Pushes an existing task scope onto the active lookup stack.
    pub fn push_scope(&mut self, id: ScopeId) -> Result<(), BootstrapError> {
        if self.symbols.push_scope(id) {
            return Ok(());
        }

        Err(BootstrapError::new(
            BootstrapErrorKind::HostFailure,
            "<runtime>",
            None,
            "cannot push an unknown symbol scope",
        ))
    }

    /// Pops the innermost active task scope.
    pub fn pop_scope(&mut self) -> Result<ScopeId, BootstrapError> {
        self.symbols.pop_scope().ok_or_else(|| {
            BootstrapError::new(
                BootstrapErrorKind::HostFailure,
                "<runtime>",
                None,
                "no active symbol scope to pop",
            )
        })
    }

    /// Executes one decoded script with default Rust-side budgets.
    pub fn run(
        &mut self,
        script_path: &str,
        file: &QvmFile<'_>,
    ) -> Result<ExecutionSummary, BootstrapError> {
        self.run_with_limits(script_path, file, ExecutionLimits::default())
    }

    /// Executes one decoded script with explicit instruction/depth/stack limits.
    pub fn run_with_limits(
        &mut self,
        script_path: &str,
        file: &QvmFile<'_>,
        limits: ExecutionLimits,
    ) -> Result<ExecutionSummary, BootstrapError> {
        Interpreter::with_limits(limits).run_with_host(script_path, file, self)
    }
}

impl<S> VmHost for ScriptRuntime<S> {
    fn call(
        &mut self,
        source: &str,
        call_offset: usize,
        native_name: &str,
        args: &mut VmArguments<'_>,
    ) -> Result<Value, BootstrapError> {
        let Some(function) = self.registry.function(native_name) else {
            return Err(BootstrapError::new(
                BootstrapErrorKind::UnknownCallback,
                source,
                Some(call_offset),
                format!("unknown native callback '{native_name}'"),
            ));
        };

        self.callbacks += 1;

        function(self, args)
    }

    fn read_symbol(&mut self, name: &str) -> Result<Option<Value>, BootstrapError> {
        Ok(self.symbol_value(name))
    }

    fn write_symbol(&mut self, name: &str, value: Value) -> Result<Value, BootstrapError> {
        if self.registry.contains_constant(name) {
            return Err(BootstrapError::new(
                BootstrapErrorKind::ImmutableSymbol,
                "<runtime>",
                None,
                format!("cannot assign read-only script constant '{name}'"),
            ));
        }

        Ok(self.symbols.write(name, value))
    }

    fn callback_count(&self) -> usize {
        self.callbacks
    }
}

impl<S: fmt::Debug> fmt::Debug for ScriptRuntime<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ScriptRuntime")
            .field("state", &self.state)
            .field("symbols", &self.symbols)
            .field("registry", &self.registry)
            .field("callbacks", &self.callbacks)
            .finish()
    }
}
