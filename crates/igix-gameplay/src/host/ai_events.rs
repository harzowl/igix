//! Scripted AI damage and death event dispatch.

use crate::error::GameplayError;
use crate::player::WorldVector;
use crate::systems::{AiAgentState, AiScriptEventType};

use super::GameplaySession;

impl GameplaySession {
    /// Applies damage to one AI agent and dispatches scripted damage/death events.
    pub(super) fn damage_ai_agent(
        &mut self,
        index: usize,
        damage: f32,
        event_position: WorldVector,
    ) -> Result<bool, GameplayError> {
        let Some(agent) = self.state.dynamic_state.ai.get_mut(index) else {
            return Ok(false);
        };

        if agent.state == AiAgentState::Dead {
            return Ok(true);
        }

        let amount = if damage.is_finite() {
            damage.max(0.0)
        } else {
            0.0
        };

        if amount <= 0.0 || agent.script.script_invulnerability > 0 {
            return Ok(false);
        }

        let killed = agent.apply_damage(amount);

        let _ = self.dispatch_ai_event(index, AiScriptEventType::TakingDamage, event_position)?;

        if killed {
            let _ = self.dispatch_ai_event(index, AiScriptEventType::Dead, event_position)?;
            let task_id = self.state.dynamic_state.ai[index].target.soldier_task_id;

            if task_id >= 0 {
                self.session_flow
                    .flow
                    .set_task_flag("HumanSoldier", task_id, "isDead", true)?;
            }
        }

        Ok(killed)
    }
}

#[cfg(test)]
mod tests {
    use crate::systems::AiAgentState;

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_level14_ai_scripts_apply_invulnerability_to_agents() {
        let mut session = crate::tests::fixtures::corpus_session("location0/level14");
        let index = (0..session.mission().model_state.human_ai.len())
            .find(|index| {
                session
                    .ai_agent(*index)
                    .is_some_and(|agent| agent.script.script_invulnerability > 0)
            })
            .expect("scripted invulnerable agent");
        let position = session.state.dynamic_state.ai[index].position;
        let before = session.state.dynamic_state.ai[index].core.health;
        let killed = session
            .damage_ai_agent(index, 2.0, position)
            .expect("damage invulnerable agent");

        assert!(!killed);
        assert_eq!(session.state.dynamic_state.ai[index].core.health, before);
        assert_ne!(
            session.state.dynamic_state.ai[index].state,
            AiAgentState::Dead
        );
    }
}
