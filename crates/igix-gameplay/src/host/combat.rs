//! Authored AI weapon damage application against the player.

use crate::systems::deterministic_unit;

use super::GameplaySession;

/// Resolves one AI shot's player damage from the loaded weapon and profile.
pub(super) fn ai_shot_damage(
    session: &GameplaySession,
    agent_index: usize,
    distance: f64,
    tick: u64,
) -> f32 {
    let Some(agent) = session.ai.get(agent_index) else {
        return 0.0;
    };
    let Some(weapon_id) = agent.combat.weapon_id else {
        return 0.0;
    };
    let Some(config) = agent.combat.config else {
        return 0.0;
    };
    let Some(weapon) = session
        .definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
    else {
        return 0.0;
    };
    let max_range = f64::from(weapon.effective_range).max(1.0);
    let range_factor = (distance / max_range).clamp(0.0, 1.0);
    let min_hit = f64::from(config.firing_hit_probability_min_range);
    let max_hit = f64::from(config.firing_hit_probability_max_range);
    let hit_probability = min_hit + (max_hit - min_hit) * range_factor;
    let roll = deterministic_unit(agent.id as u32, tick as u32, agent.combat.shot_sequence);

    if roll > hit_probability {
        return 0.0;
    }

    (weapon.damage_factor * config.damage_scale).max(0.0)
}
