//! Generic QVM script runtime host with persistent symbols and native bindings.

use std::fmt;

use igix_formats_qvm::{Opcode, QvmFile};

use crate::error::{BootstrapError, BootstrapErrorKind};
use crate::host::{RecordedCall, VmHost};
use crate::interpreter::{ExecutionLimits, ExecutionSummary, Interpreter};
use crate::runtime::binding::NativeRegistry;
use crate::runtime::symbols::{ScopeId, ScriptGlobals, ScriptSymbols};
use crate::value::Value;
use crate::vm::VmArguments;

/// Script path, program counter and callback name of one active native call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentCall {
    /// Logical script path containing the active callback.
    pub script: String,

    /// Code-relative program counter of the callback call instruction.
    pub pc: usize,

    /// Script-visible native callback name.
    pub name: String,
}

/// One active native callback frame on the runtime call stack.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CallFrame {
    /// Monotonic callback frame identifier.
    id: u64,

    /// Logical script path of the active call.
    script: String,

    /// Code-relative program counter of the active call.
    pc: usize,

    /// Script-visible native callback name.
    name: String,
}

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

    /// Native callback invocations recorded by recording bindings.
    recorded_calls: Vec<RecordedCall>,

    /// Active native callback frames from outermost to innermost.
    call_stack: Vec<CallFrame>,

    /// Next callback frame identifier to allocate.
    next_call_id: u64,
}

#[bon::bon]
impl<S> ScriptRuntime<S> {
    /// Creates a runtime with the supplied host state and standard constants.
    #[must_use]
    pub fn new(state: S) -> Self {
        Self::with_registry(state, NativeRegistry::new())
    }

    /// Creates a runtime, optionally binding recording callbacks and globals.
    ///
    /// Omitting `names` binds no recording callbacks, omitting `globals` creates
    /// an isolated global table, and omitting `registry` uses standard constants.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn configured(
        state: S,

        #[builder(default = &[])] names: &[&str],

        #[builder(default = ScriptGlobals::new())] globals: ScriptGlobals,

        #[builder(default = NativeRegistry::new())] registry: NativeRegistry<S>,
    ) -> Result<Self, BootstrapError> {
        let mut runtime = Self {
            state,
            symbols: ScriptSymbols::with_globals(globals),
            registry,
            callbacks: 0,
            recorded_calls: Vec::new(),
            call_stack: Vec::new(),
            next_call_id: 0,
        };

        for name in names {
            runtime.registry_mut().register_recording_function(*name)?;
        }

        Ok(runtime)
    }

    /// Returns the shareable handle for this runtime's global symbol table.
    #[must_use]
    pub fn globals_handle(&self) -> ScriptGlobals {
        self.symbols.shared_globals()
    }

    /// Creates a runtime with an existing prepared native registry.
    #[must_use]
    fn with_registry(state: S, registry: NativeRegistry<S>) -> Self {
        Self {
            state,
            symbols: ScriptSymbols::new(),
            registry,
            callbacks: 0,
            recorded_calls: Vec::new(),
            call_stack: Vec::new(),
            next_call_id: 0,
        }
    }

    /// Consumes the runtime and returns its host state.
    #[must_use]
    pub fn into_state(self) -> S {
        self.state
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

    /// Sets one global symbol using a borrowed name, reusing its key when present.
    pub fn set_global_symbol_ref(&mut self, name: &str, value: Value) {
        self.symbols.set_global_ref(name, value);
    }

    /// Sets one task-scoped symbol using borrowed names, reusing existing keys.
    pub fn set_scope_symbol_ref(&mut self, scope: ScopeId, name: &str, value: Value) -> bool {
        self.symbols.set_scope_ref(scope, name, value)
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

    /// Returns all calls captured by recording native bindings in order.
    #[must_use]
    pub fn recorded_calls(&self) -> &[RecordedCall] {
        &self.recorded_calls
    }

    /// Discards all recorded native calls.
    pub fn clear_recorded_calls(&mut self) {
        self.recorded_calls.clear();
    }

    /// Stores one recorded native call captured by a binding handler.
    pub fn record_call(&mut self, call: RecordedCall) {
        self.recorded_calls.push(call);
    }

    /// Returns the script path, PC and name of the active native call.
    #[must_use]
    pub fn current_call(&self) -> Option<CurrentCall> {
        self.call_stack.last().map(|frame| CurrentCall {
            script: frame.script.clone(),
            pc: frame.pc,
            name: frame.name.clone(),
        })
    }

    /// Returns the unique identifier of the innermost active native call.
    #[must_use]
    pub fn current_call_id(&self) -> Option<u64> {
        self.call_stack.last().map(|frame| frame.id)
    }

    /// Returns the identifier of the native call that invoked the current one.
    #[must_use]
    pub fn parent_call_id(&self) -> Option<u64> {
        self.call_stack
            .len()
            .checked_sub(2)
            .and_then(|index| self.call_stack.get(index))
            .map(|frame| frame.id)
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

        Err(BootstrapError::without_pc(
            BootstrapErrorKind::HostFailure,
            "<runtime>",
            "cannot push an unknown symbol scope",
        ))
    }

    /// Pops the innermost active task scope.
    pub fn pop_scope(&mut self) -> Result<ScopeId, BootstrapError> {
        self.symbols.pop_scope().ok_or_else(|| {
            BootstrapError::without_pc(
                BootstrapErrorKind::HostFailure,
                "<runtime>",
                "no active symbol scope to pop",
            )
        })
    }

    /// Statically validates that every QVM `CALL` targets a bound native function.
    ///
    /// The compiler emits a literal callback-name push immediately before each
    /// `CALL`, including calls inside lazy argument blocks. This checks every
    /// call site in a decoded file even when a branch is not executed.
    pub fn validate_calls(
        &self,
        script_path: &str,
        file: &QvmFile<'_>,
    ) -> Result<(), BootstrapError> {
        let instructions = file.instructions();

        for (index, instruction) in instructions.iter().enumerate() {
            if instruction.opcode() != Opcode::Call {
                continue;
            }

            let pc = instruction.pc();
            let Some(previous) = index
                .checked_sub(1)
                .and_then(|prior| instructions.get(prior))
            else {
                return Err(BootstrapError::type_mismatch(
                    script_path,
                    Some(pc),
                    "CALL has no preceding callback name push",
                ));
            };

            if !crate::values::is_literal_push(previous.opcode()) {
                return Err(BootstrapError::type_mismatch(
                    script_path,
                    Some(pc),
                    "CALL target is not a literal pushed callback name",
                ));
            }

            let value = Value::pushed_value(previous, script_path, pc)?;
            let name = value.callable_name(script_path, pc)?;

            if !self.registry.contains_function(&name) {
                return Err(BootstrapError::new(
                    BootstrapErrorKind::UnknownCallback,
                    script_path,
                    Some(pc),
                    format!("unknown native callback '{name}'"),
                ));
            }
        }

        Ok(())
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
        self.next_call_id += 1;

        let frame = CallFrame {
            id: self.next_call_id,
            script: source.to_owned(),
            pc: call_offset,
            name: native_name.to_owned(),
        };

        self.call_stack.push(frame);

        let result = function(self, args);

        self.call_stack.pop();

        result
    }

    fn read_symbol(&mut self, name: &str) -> Result<Option<Value>, BootstrapError> {
        Ok(self.symbol_value(name))
    }

    fn write_symbol(&mut self, name: &str, value: Value) -> Result<Value, BootstrapError> {
        if self.registry.contains_constant(name) {
            return Err(BootstrapError::without_pc(
                BootstrapErrorKind::ImmutableSymbol,
                "<runtime>",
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
            .field("recorded_calls", &self.recorded_calls.len())
            .finish()
    }
}
