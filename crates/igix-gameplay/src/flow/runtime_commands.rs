//! Native command side effects applied by the mission-flow runtime.

use super::runtime::MissionFlowRuntime;

impl MissionFlowRuntime {
    /// Applies status-message clearing requested by native flow commands.
    pub(super) fn consume_command_effects(&mut self) {
        let serial = self.script.state().clear_messages_serial;

        if serial != self.last_clear_serial {
            self.last_clear_serial = serial;
            self.message_clear_tick = Some(self.tick);
            self.messages.clear();
        }
    }
}
