//! Task lifecycle adapter that executes one QVM script in a persistent scope.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use igix_formats_qvm::QvmFile;
use igix_qvm::{BootstrapError, ScopeId, ScriptRuntime};

use crate::expression::{ExpressionError, Scalar};
use crate::runtime::{EventPayload, EventSlot, TaskContext, TaskError, TaskState};

/// Task behavior that runs an attached QVM script on lifecycle callbacks.
///
/// By default the script runs once during `on_create`; per-tick updates and
/// subscribed events are opt-in through the builder.
#[derive(bon::Builder)]
#[builder(start_fn = new)]
pub struct ScriptTask<S> {
    /// Shared generic script runtime hosting symbols and native bindings.
    #[builder(start_fn)]
    runtime: Rc<RefCell<ScriptRuntime<S>>>,

    /// Logical script path used in diagnostics.
    #[builder(start_fn, into)]
    logical_path: String,

    /// Original QVM bytes parsed for each invocation.
    #[builder(start_fn)]
    bytes: Vec<u8>,

    /// Whether the script runs once during `on_create`. Defaults to `true`.
    #[builder(default = true)]
    on_create: bool,

    /// Whether the script runs on every `on_update` tick. Defaults to `false`.
    #[builder(default)]
    on_update: bool,

    /// Whether the script runs on every subscribed event. Defaults to `false`.
    #[builder(default)]
    on_event: bool,

    /// Task-local symbol scope preserved across script invocations.
    #[builder(skip = runtime.borrow_mut().create_scope())]
    scope: ScopeId,
}

impl<S> ScriptTask<S> {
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
