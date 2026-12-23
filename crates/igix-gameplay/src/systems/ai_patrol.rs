//! Authored patrol path step state attached to one AI agent.

use super::ai::AiAgent;
use super::navigation::NavigationPatrolStep;

impl AiAgent {
    /// Installs one authored patrol path step sequence.
    pub fn set_patrol_path(&mut self, steps: Vec<NavigationPatrolStep>) {
        self.patrol.patrol_path = steps;
        self.patrol.patrol_path_index = 0;
        self.patrol.patrol_wait_ticks = 0;
        self.patrol.patrol_crouched = false;
    }

    /// Returns the current patrol path step when one is active.
    #[must_use]
    pub fn current_patrol_step(&self) -> Option<NavigationPatrolStep> {
        self.patrol
            .patrol_path
            .get(self.patrol.patrol_path_index)
            .copied()
    }

    /// Advances to the next authored patrol step, wrapping at the end.
    pub fn advance_patrol_step(&mut self) {
        if !self.patrol.patrol_path.is_empty() {
            self.patrol.patrol_path_index =
                (self.patrol.patrol_path_index + 1) % self.patrol.patrol_path.len();
        }

        self.patrol.patrol_wait_ticks = 0;
    }

    /// Clears the active authored patrol path.
    pub fn clear_patrol_path(&mut self) {
        self.patrol.patrol_path.clear();
        self.patrol.patrol_path_index = 0;
        self.patrol.patrol_wait_ticks = 0;
        self.patrol.patrol_crouched = false;
    }
}
