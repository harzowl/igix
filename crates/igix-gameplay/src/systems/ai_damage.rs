//! Data-driven AI agent health, script defense flags and death transitions.

use super::ai::AiAgent;
use super::ai_types::AiAgentState;

/// Applies one damage amount to an agent and returns whether it died.
pub fn apply_agent_damage(agent: &mut AiAgent, damage: f32) -> bool {
    if agent.state == AiAgentState::Dead {
        return true;
    }

    let amount = if damage.is_finite() {
        damage.max(0.0)
    } else {
        0.0
    };

    if amount <= 0.0 || agent.script_invulnerability > 0 {
        return false;
    }

    if agent.script_instant_death {
        agent.health = 0.0;
    } else {
        agent.health = (agent.health - amount).max(0.0);
    }

    if agent.health <= 0.0 {
        agent.enter_dead();

        return true;
    }

    agent.state = AiAgentState::Engage;

    false
}

impl AiAgent {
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
