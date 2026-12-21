//! Native command side effects applied by the mission-flow runtime.

use super::runtime::MissionFlowRuntime;

impl MissionFlowRuntime {
    /// Applies status-message clearing requested by native flow commands.
    pub(super) fn consume_command_effects(&mut self) {
        let serial = self.script.state().flags.clear_messages_serial;

        if serial != self.execution.last_clear_serial {
            self.execution.last_clear_serial = serial;
            self.execution.message_clear_tick = Some(self.execution.tick);
            self.execution.messages.clear();
        }
    }
}
