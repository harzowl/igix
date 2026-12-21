//! Shared synthetic script callback helpers for gameplay unit tests.

use crate::definitions::{DefinitionRuntime, DefinitionRuntimeBindings};
use crate::error::GameplayError;
use crate::tests::fixtures::{FixtureArg, ScriptCall, build_script};

/// Builds one named fixture callback call.
pub(crate) fn call(name: &'static str, args: Vec<FixtureArg>) -> ScriptCall {
    ScriptCall { name, args }
}

/// Executes synthetic definition callbacks through one runtime.
pub(crate) fn run_calls(
    runtime: &mut DefinitionRuntime,
    logical: &str,
    calls: &[ScriptCall],
) -> Result<(), GameplayError> {
    let bytes = build_script(calls);

    runtime.run_script_bytes(logical, &bytes)
}
