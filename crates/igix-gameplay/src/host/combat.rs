//! Authored AI weapon damage application against the player.

use crate::definitions::{GameplayDefinitions, WeaponDefinition, WeaponExtra};
use crate::systems::{blast_damage_at, deterministic_unit};

use super::GameplaySession;

/// Authored grenade explosion profile read from loaded weapon extras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GrenadeBlast {
    /// Explosion radius in metres.
    pub(super) radius: f64,

    /// Linear falloff distance beyond the radius in metres.
    pub(super) falloff: f64,

    /// Explosion damage factor.
    pub(super) damage_factor: f32,
}

/// Resolves the loaded grenade blast profile with recovered fallback values.
pub(super) fn grenade_blast(definitions: &GameplayDefinitions) -> GrenadeBlast {
    let weapon = definitions.weapons.iter().find(|weapon| {
        weapon
            .script_constant
            .eq_ignore_ascii_case("WEAPON_ID_GRENADE")
    });

    GrenadeBlast {
        radius: weapon_real_extra(weapon, "Grenade - Explosion radius (meters)")
            .map_or(5.0, f64::from),
        falloff: weapon_real_extra(weapon, "Grenade - Explosion falloff (meters)")
            .map_or(0.0, f64::from),
        damage_factor: weapon_real_extra(weapon, "Grenade - Explosion damage factor")
            .unwrap_or(1.0),
    }
}

/// Computes one grenade blast's player damage with falloff and AI damage scale.
pub(super) fn grenade_blast_damage(blast: GrenadeBlast, damage_scale: f32, distance: f64) -> f32 {
    blast_damage_at(
        distance,
        blast.radius,
        blast.falloff,
        blast.damage_factor * damage_scale.max(0.0),
    )
}

/// Reads one named real TagItem extra from a weapon definition.
fn weapon_real_extra(weapon: Option<&WeaponDefinition>, name: &str) -> Option<f32> {
    weapon?.extras.iter().find_map(|extra| match extra {
        WeaponExtra::Real { name: key, value } if key.eq_ignore_ascii_case(name) => Some(*value),
        _ => None,
    })
}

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
