//! Authored AI weapon damage application against the player.

use crate::systems::deterministic_unit;

use super::GameplaySession;

/// Returns loaded knife effective range in metres for close-combat actions.
fn knife_range(definitions: &crate::definitions::GameplayDefinitions) -> f64 {
    definitions
        .weapons
        .iter()
        .find(|weapon| {
            weapon
                .script_constant
                .eq_ignore_ascii_case("WEAPON_ID_KNIFE")
        })
        .map_or(0.0, |weapon| f64::from(weapon.effective_range.max(0.0)))
}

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
    let knife_range = knife_range(&session.definitions);
    let close_roll = deterministic_unit(agent.id as u32, tick as u32, 0xC105);
    let close_damage = config.close_combat_damage_at(distance, knife_range, close_roll);

    if close_damage > 0.0 {
        return close_damage;
    }

    let max_range = f64::from(weapon.effective_range).max(1.0);
    let hit_probability = config.hit_probability_at(distance, max_range);
    let roll = deterministic_unit(agent.id as u32, tick as u32, agent.combat.shot_sequence);

    if roll > hit_probability {
        return 0.0;
    }

    (weapon.damage_factor * config.damage_scale).max(0.0)
}
