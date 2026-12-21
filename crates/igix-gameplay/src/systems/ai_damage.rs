//! Data-driven AI agent health, script defense flags and death transitions.

use super::ai::AiAgent;
use super::ai_types::AiAgentState;

impl AiAgent {
    /// Applies one damage amount to an agent and returns whether it died.
    pub fn apply_damage(&mut self, damage: f32) -> bool {
        if self.state == AiAgentState::Dead {
            return true;
        }

        let amount = if damage.is_finite() {
            damage.max(0.0)
        } else {
            0.0
        };

        if amount <= 0.0 || self.script_invulnerability > 0 {
            return false;
        }

        if self.script_instant_death {
            self.health = 0.0;
        } else {
            self.health = (self.health - amount).max(0.0);
        }

        if self.health <= 0.0 {
            self.enter_dead();

            return true;
        }

        self.state = AiAgentState::Engage;

        false
    }

    /// Marks the agent dead and applies any scripted death animation clip.
    pub fn enter_dead(&mut self) {
        self.state = AiAgentState::Dead;
        self.ready_to_fire = false;
        self.combat.prone_ticks_remaining = 0;
        self.combat.panic_active = false;
        self.clear_route();

        if self.death_animation_id >= 0 {
            self.animation_clip_id = self.death_animation_id;
        }
    }
}
