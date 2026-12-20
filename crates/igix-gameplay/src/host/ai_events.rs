//! Scripted AI damage and death event dispatch.

use crate::error::GameplayError;
use crate::player::WorldVector;
use crate::systems::{AiAgentState, AiScriptEventType, apply_agent_damage};

use super::GameplaySession;

/// Applies damage to one AI agent and dispatches scripted damage/death events.
pub(super) fn damage_ai_agent(
    session: &mut GameplaySession,
    index: usize,
    damage: f32,
    event_position: WorldVector,
) -> Result<bool, GameplayError> {
    let Some(agent) = session.ai.get_mut(index) else {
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

    if amount <= 0.0 || agent.script_invulnerability > 0 {
        return Ok(false);
    }

    let killed = apply_agent_damage(agent, amount);

    let _ = session.dispatch_ai_event(index, AiScriptEventType::TakingDamage, event_position)?;

    if killed {
        let _ = session.dispatch_ai_event(index, AiScriptEventType::Dead, event_position)?;
        let task_id = session.ai[index].soldier_task_id;

        if task_id >= 0 {
            session
                .flow
                .set_task_flag("HumanSoldier", task_id, "isDead", true)?;
        }
    }

    Ok(killed)
}

#[cfg(test)]
mod tests {
    use igix_test_support::corpus_root;

    use crate::player::WorldVector;
    use crate::systems::AiAgentState;

    use super::damage_ai_agent;
    use crate::GameplaySession;
    use igix_assets::DataRoot;
    use igix_core::MissionPath;

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_level14_ai_scripts_apply_invulnerability_to_agents() {
        let root = DataRoot::open(corpus_root()).expect("open corpus root");
        let mission = MissionPath::parse("location0/level14").expect("mission path");
        let mut session =
            GameplaySession::load(&root, &mission, WorldVector::new(0.0, 0.0, 0.0), 0.0)
                .expect("level14 session");
        let index = (0..session.mission().human_ai.len())
            .find(|index| {
                session
                    .ai_agent(*index)
                    .is_some_and(|agent| agent.script_invulnerability > 0)
            })
            .expect("scripted invulnerable agent");
        let position = session.ai[index].position;
        let before = session.ai[index].health;
        let killed =
            damage_ai_agent(&mut session, index, 2.0, position).expect("damage invulnerable agent");

        assert!(!killed);
        assert_eq!(session.ai[index].health, before);
        assert_ne!(session.ai[index].state, AiAgentState::Dead);
    }
}
