//! Authored AI combat configuration and firing cadence state.

use crate::definitions::AiConfigProfile;

use super::ai::{AiAgent, AiAgentState};

/// 30 Hz reference tick rate used to convert authored seconds.
const TICKS_PER_SECOND: f32 = 30.0;

/// Authored combat tuning copied from one AI type and difficulty profile.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatConfig {
    /// Authored Outgoing damage scale factor.
    pub damage_scale: f32,

    /// Authored Maximum rounds per firing sequence.
    pub firing_max_rounds_per_sequence: i32,

    /// Authored Minimum firing sequence delay in seconds.
    pub firing_minimum_delay_seconds: f32,

    /// Authored Random firing sequence delay in seconds.
    pub firing_random_delay_seconds: f32,

    /// Authored Minimum shot delay in seconds.
    pub firing_minimum_shot_delay_seconds: f32,

    /// Authored Random shot delay in seconds.
    pub firing_random_shot_delay_seconds: f32,

    /// Authored Hit probability at minimum weapon range.
    pub firing_hit_probability_min_range: f32,

    /// Authored Hit probability at maximum weapon range.
    pub firing_hit_probability_max_range: f32,
}

impl AiCombatConfig {
    /// Copies combat tuning from one loaded AI configuration profile.
    #[must_use]
    pub fn from_profile(profile: &AiConfigProfile) -> Self {
        Self {
            damage_scale: profile.damage_scale,
            firing_max_rounds_per_sequence: profile.firing_max_rounds_per_sequence,
            firing_minimum_delay_seconds: profile.firing_minimum_delay_seconds,
            firing_random_delay_seconds: profile.firing_random_delay_seconds,
            firing_minimum_shot_delay_seconds: profile.firing_minimum_shot_delay_seconds,
            firing_random_shot_delay_seconds: profile.firing_random_shot_delay_seconds,
            firing_hit_probability_min_range: profile.firing_hit_probability_min_range,
            firing_hit_probability_max_range: profile.firing_hit_probability_max_range,
        }
    }
}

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

    agent.health = (agent.health - amount).max(0.0);

    if agent.health <= 0.0 {
        agent.state = AiAgentState::Dead;
        agent.ready_to_fire = false;
        agent.clear_route();

        return true;
    }

    agent.state = AiAgentState::Engage;

    false
}

/// Authored weapon binding and mutable firing cadence state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatState {
    /// Authored primary weapon id resolved from a child gun task.
    pub weapon_id: Option<i32>,

    /// Authored AI type and difficulty combat configuration.
    pub config: Option<AiCombatConfig>,

    /// Deterministic shot sequence counter for authored firing rolls.
    pub shot_sequence: u32,

    /// Remaining ticks before the next shot is allowed.
    pub shot_cooldown_ticks: i32,

    /// Rounds fired in the current firing sequence.
    pub sequence_rounds: i32,

    /// Remaining ticks before the next firing sequence may start.
    pub sequence_cooldown_ticks: i32,
}

impl AiCombatState {
    /// Clears transient firing cadence state while retaining weapon config.
    pub fn reset_transient(&mut self) {
        self.shot_sequence = 0;
        self.shot_cooldown_ticks = 0;
        self.sequence_rounds = 0;
        self.sequence_cooldown_ticks = 0;
    }
}

/// Advances aim timing and authored firing cadence for one agent tick.
pub(super) fn advance_fire_order(agent: &mut AiAgent) -> bool {
    if agent.fire_aim_ticks > 0 {
        agent.fire_aim_ticks -= 1;

        return false;
    }

    let Some(config) = agent.combat.config else {
        return true;
    };

    if agent.combat.sequence_cooldown_ticks > 0 {
        agent.combat.sequence_cooldown_ticks -= 1;

        return false;
    }

    if agent.combat.shot_cooldown_ticks > 0 {
        agent.combat.shot_cooldown_ticks -= 1;

        return false;
    }

    let max_rounds = config.firing_max_rounds_per_sequence;

    if max_rounds > 0 && agent.combat.sequence_rounds >= max_rounds {
        begin_sequence_delay(agent, &config);

        return false;
    }

    agent.combat.shot_sequence = agent.combat.shot_sequence.wrapping_add(1);
    agent.combat.sequence_rounds += 1;

    let shot_roll = deterministic_unit(agent.id as u32, agent.combat.shot_sequence, 0x51A7);
    let shot_delay = f64::from(config.firing_minimum_shot_delay_seconds)
        + shot_roll * f64::from(config.firing_random_shot_delay_seconds);

    agent.combat.shot_cooldown_ticks = delay_ticks(shot_delay);

    if max_rounds > 0 && agent.combat.sequence_rounds >= max_rounds {
        begin_sequence_delay(agent, &config);
    }

    true
}

/// Starts the authored inter-sequence delay and resets the burst count.
fn begin_sequence_delay(agent: &mut AiAgent, config: &AiCombatConfig) {
    let roll = deterministic_unit(agent.id as u32, agent.combat.shot_sequence, 0x9E37);
    let delay = f64::from(config.firing_minimum_delay_seconds)
        + roll * f64::from(config.firing_random_delay_seconds);

    agent.combat.sequence_rounds = 0;
    agent.combat.sequence_cooldown_ticks = delay_ticks(delay);
}

/// Converts one authored delay in seconds into rounded 30 Hz ticks.
fn delay_ticks(seconds: f64) -> i32 {
    (seconds.max(0.0) * f64::from(TICKS_PER_SECOND)).round() as i32
}

/// Produces a deterministic unit roll from stable gameplay inputs.
#[must_use]
pub fn deterministic_unit(first: u32, second: u32, third: u32) -> f64 {
    let mut value = first
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(second.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(third.wrapping_mul(0xC2B2_AE35));

    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846C_A68B);
    value ^= value >> 16;

    f64::from(value & 0x00FF_FFFF) / f64::from(0x0100_0000)
}
