//! Public mission-flow state and script-symbol accessors.

use igix_qvm::ScriptGlobals;
use igix_task::Scalar;

use super::runtime::MissionFlowRuntime;
use super::types::MissionFlowOutcome;

impl MissionFlowRuntime {
    /// Returns the current mission outcome.
    #[must_use]
    pub fn outcome(&self) -> MissionFlowOutcome {
        self.outcome
    }

    /// Returns the global mission tick derived from elapsed time.
    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Sets one external script symbol such as player health or a key flag.
    pub fn set_symbol(&mut self, name: impl Into<String>, value: Scalar) {
        self.script
            .set_global_symbol(name, value.to_runtime_value());
    }

    /// Reads one script-visible symbol value.
    #[must_use]
    pub fn symbol(&self, name: &str) -> Option<Scalar> {
        self.script
            .symbol_value(name)
            .and_then(Scalar::from_runtime_value)
    }

    /// Returns the manifest next-mission id for completion chaining.
    #[must_use]
    pub fn next_mission_id(&self) -> i32 {
        self.manifest.next_mission_id
    }

    /// Returns the shared global symbol table handle for cooperating runtimes.
    #[must_use]
    pub fn globals_handle(&self) -> ScriptGlobals {
        self.script.globals_handle()
    }
}
