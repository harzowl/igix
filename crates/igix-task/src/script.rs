//! Task lifecycle adapter that executes one QVM script in a persistent scope.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, ScopeId, ScriptRuntime};

use crate::expression::{ExpressionError, Scalar};
use crate::runtime::{EventPayload, EventSlot, TaskContext, TaskError, TaskState};

/// Task behavior that runs an attached QVM script on lifecycle callbacks.
pub struct ScriptTask<S> {
    /// Shared generic script runtime hosting symbols and native bindings.
    runtime: Rc<RefCell<ScriptRuntime<S>>>,

    /// Task-local symbol scope preserved across script invocations.
    scope: ScopeId,

    /// Logical script path used in diagnostics.
    logical_path: String,

    /// Original QVM bytes parsed for each invocation.
    bytes: Vec<u8>,

    /// Whether the script runs during `on_create`.
    on_create: bool,

    /// Whether the script runs during `on_update`.
    on_update: bool,

    /// Whether the script runs on every subscribed event.
    on_event: bool,
}

impl<S> ScriptTask<S> {
    /// Creates a script task whose script initially runs on every lifecycle callback.
    pub fn new(
        runtime: Rc<RefCell<ScriptRuntime<S>>>,
        logical_path: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Self {
        let scope = runtime.borrow_mut().create_scope();

        Self {
            runtime,
            scope,
            logical_path: logical_path.into(),
            bytes,
            on_create: true,
            on_update: true,
            on_event: true,
        }
    }

    /// Configures whether the attached script runs during task creation.
    #[must_use]
    pub fn with_create(mut self, enabled: bool) -> Self {
        self.on_create = enabled;

        self
    }

    /// Configures whether the attached script runs during task updates.
    #[must_use]
    pub fn with_update(mut self, enabled: bool) -> Self {
        self.on_update = enabled;

        self
    }

    /// Configures whether the attached script runs on task events.
    #[must_use]
    pub fn with_event(mut self, enabled: bool) -> Self {
        self.on_event = enabled;

        self
    }

    /// Returns the task-local script scope identifier.
    #[must_use]
    pub fn scope(&self) -> ScopeId {
        self.scope
    }

    /// Parses and executes the attached script inside the task scope.
    fn run_script(&self) -> Result<(), TaskError> {
        let file = QvmFile::parse(&self.bytes).map_err(|error| TaskError::Handler {
            message: format!("{}: {error}", self.logical_path),
        })?;
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| TaskError::Handler {
                message: "script runtime is already borrowed".to_owned(),
            })?;

        runtime.push_scope(self.scope).map_err(bootstrap_error)?;

        let result = runtime
            .run(&self.logical_path, &file)
            .map(|_| ())
            .map_err(bootstrap_error);
        let popped = runtime.pop_scope().map(|_| ()).map_err(bootstrap_error);

        result?;

        popped
    }
}

impl<S> fmt::Debug for ScriptTask<S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ScriptTask")
            .field("logical_path", &self.logical_path)
            .field("scope", &self.scope)
            .field("bytes", &self.bytes.len())
            .field("on_create", &self.on_create)
            .field("on_update", &self.on_update)
            .field("on_event", &self.on_event)
            .finish()
    }
}

impl<S: 'static> TaskState for ScriptTask<S> {
    fn on_create(&mut self, _context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        if self.on_create {
            self.run_script()?;
        }

        Ok(())
    }

    fn on_update(&mut self, _context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        if self.on_update {
            self.run_script()?;
        }

        Ok(())
    }

    fn on_event(
        &mut self,
        _context: &mut TaskContext<'_>,
        _slot: EventSlot,
        _payload: &mut EventPayload,
    ) -> Result<(), TaskError> {
        if self.on_event {
            self.run_script()?;
        }

        Ok(())
    }

    fn on_release(&mut self, _context: &mut TaskContext<'_>) -> Result<(), TaskError> {
        let mut runtime = self
            .runtime
            .try_borrow_mut()
            .map_err(|_| TaskError::Handler {
                message: "script runtime is already borrowed".to_owned(),
            })?;

        runtime.symbols_mut().remove_scope(self.scope);

        Ok(())
    }
}

/// Converts a bootstrap runtime failure into a task handler error.
fn bootstrap_error(error: BootstrapError) -> TaskError {
    TaskError::Handler {
        message: error.to_string(),
    }
}

/// Evaluates one expression against a shared runtime without changing task state.
pub fn evaluate_runtime_expression<S>(
    runtime: &Rc<RefCell<ScriptRuntime<S>>>,
    source: &str,
) -> Result<Scalar, ExpressionError> {
    let mut runtime = runtime
        .try_borrow_mut()
        .map_err(|_| ExpressionError::new("script runtime is already borrowed"))?;

    runtime.evaluate_expression(source)
}
