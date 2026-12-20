//! Authored AI grenade throw scheduling and fuse timing.

use crate::player::WorldVector;

use super::ai::AiAgent;
use super::ai_combat::{AiCombatConfig, delay_ticks, deterministic_unit};
use super::ai_types::AiAgentState;

/// Scheduled grenade explosion emitted when an authored fuse elapses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiGrenadeExplosion {
    /// Target world position chosen when the grenade was thrown.
    pub target: WorldVector,
}

/// Advances authored grenade throw and fuse timers for one agent tick.
pub fn advance_grenade(agent: &mut AiAgent, reloading: bool) -> Option<AiGrenadeExplosion> {
    if agent.state == AiAgentState::Dead {
        return None;
    }

    if agent.combat.grenade_cooldown_ticks > 0 {
        agent.combat.grenade_cooldown_ticks -= 1;
    }

    if agent.combat.grenade_fuse_ticks > 0 {
        agent.combat.grenade_fuse_ticks -= 1;

        if agent.combat.grenade_fuse_ticks == 0 {
            return agent
                .combat
                .grenade_target
                .take()
                .map(|target| AiGrenadeExplosion { target });
        }

        return None;
    }

    if agent.combat.grenade_cooldown_ticks > 0 {
        return None;
    }

    try_schedule_grenade(agent, reloading)
}

/// Rolls an authored grenade throw and starts its fuse when eligible.
fn try_schedule_grenade(agent: &mut AiAgent, reloading: bool) -> Option<AiGrenadeExplosion> {
    let config = agent.combat.config?;
    let target = agent.target_position?;
    let probability = throw_probability(&config, reloading);

    if probability <= 0.0 {
        return None;
    }

    let distance = target.minus(agent.position).length();
    let min_distance = f64::from(config.grenade_min_distance_metres.max(0.0));
    let max_distance = f64::from(config.grenade_max_distance_metres.max(0.0));

    if distance < min_distance || distance > max_distance {
        return None;
    }

    let counter = agent.combat.grenade_counter;

    agent.combat.grenade_counter = counter.wrapping_add(1);

    let roll = deterministic_unit(agent.id as u32, counter, 0x6EAD);

    if roll > f64::from(probability.clamp(0.0, 1.0)) {
        return None;
    }

    let fuse = grenade_fuse_ticks(&config, agent.id as u32, counter);

    agent.combat.grenades_thrown = agent.combat.grenades_thrown.wrapping_add(1);
    agent.combat.grenade_target = Some(target);
    agent.combat.grenade_fuse_ticks = fuse;
    agent.combat.grenade_cooldown_ticks = fuse;

    None
}

/// Selects throw or throw-while-reloading probability.
fn throw_probability(config: &AiCombatConfig, reloading: bool) -> f32 {
    if reloading {
        config.grenade_throw_when_reload_probability
    } else {
        config.grenade_throw_probability
    }
}

/// Computes the authored fly plus explode fuse duration in 30 Hz ticks.
fn grenade_fuse_ticks(config: &AiCombatConfig, agent_id: u32, counter: u32) -> i32 {
    let fly_roll = deterministic_unit(agent_id, counter, 0xF1E5);
    let explode_roll = deterministic_unit(agent_id, counter, 0xE1E5);
    let fly = f64::from(config.grenade_min_fly_time_seconds)
        + fly_roll * f64::from(config.grenade_random_fly_time_seconds.max(0.0));
    let explode = f64::from(config.grenade_min_explode_time_seconds.max(0.0))
        + explode_roll * f64::from(config.grenade_random_explode_time_seconds.max(0.0));

    delay_ticks(fly.max(0.0) + explode.max(0.0)).max(1)
}
