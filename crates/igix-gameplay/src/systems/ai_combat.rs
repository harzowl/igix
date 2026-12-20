//! Authored AI combat configuration and firing cadence state.

use crate::definitions::AiConfigProfile;
use crate::player::WorldVector;

use super::ai::AiAgent;
use super::ai_types::{AiAgentState, AiEvasiveAction};

/// 30 Hz reference tick rate used to convert authored seconds.
const TICKS_PER_SECOND: f32 = 30.0;

/// Authored combat tuning copied from one AI type and difficulty profile.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatConfig {
    /// Authored damage scale factor applied to outgoing weapon damage.
    pub damage_scale: f32,

    /// Authored recoil threshold probability.
    pub recoil_threshold: f32,

    /// Authored delay before initial combat movement in seconds.
    pub combat_initial_movement_delay_seconds: f32,

    /// Authored delay between combat movement decisions in seconds.
    pub combat_movement_delay_seconds: f32,

    /// Authored target-tracking timeout in seconds.
    pub combat_targeting_timeout_seconds: f32,

    /// Authored maximum tracking radius for evasive cover selection in metres.
    pub combat_tracking_distance_metres: f32,

    /// Authored minimum target distance for lie-down evasive actions in metres.
    pub combat_lie_down_min_distance_metres: f32,

    /// Authored probability of choosing an evasive action.
    pub evasive_action_probability: f32,

    /// Authored probability of a standing roll or lie-down action.
    pub evasive_stand_roll_lie_down_probability: f32,

    /// Authored probability of a kneeling roll or lie-down action.
    pub evasive_kneel_roll_lie_down_probability: f32,

    /// Authored probability of a standing side-roll action.
    pub evasive_stand_roll_side_probability: f32,

    /// Authored probability of a kneeling side-roll action.
    pub evasive_kneel_roll_side_probability: f32,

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

    /// Authored firing aim precision factor.
    pub firing_aim_precision: f32,

    /// Authored grenade throw probability.
    pub grenade_throw_probability: f32,

    /// Authored grenade throw-when-reloading probability.
    pub grenade_throw_when_reload_probability: f32,

    /// Authored grenade minimum throw distance in metres.
    pub grenade_min_distance_metres: f32,

    /// Authored grenade maximum throw distance in metres.
    pub grenade_max_distance_metres: f32,

    /// Authored grenade minimum fly time in seconds.
    pub grenade_min_fly_time_seconds: f32,

    /// Authored grenade random fly time in seconds.
    pub grenade_random_fly_time_seconds: f32,

    /// Authored grenade minimum explode delay in seconds.
    pub grenade_min_explode_time_seconds: f32,

    /// Authored grenade random explode delay in seconds.
    pub grenade_random_explode_time_seconds: f32,

    /// Authored close-combat hit probability.
    pub close_combat_hit_probability: f32,

    /// Authored close-combat damage amount.
    pub close_combat_damage: f32,
}

impl AiCombatConfig {
    /// Copies combat tuning from one loaded AI configuration profile.
    #[must_use]
    pub fn from_profile(profile: &AiConfigProfile) -> Self {
        Self {
            damage_scale: profile.damage_scale,
            recoil_threshold: profile.recoil_threshold,
            combat_initial_movement_delay_seconds: profile.combat_initial_movement_delay_seconds,
            combat_movement_delay_seconds: profile.combat_movement_delay_seconds,
            combat_targeting_timeout_seconds: profile.combat_targeting_timeout_seconds,
            combat_tracking_distance_metres: profile.combat_tracking_distance_metres,
            combat_lie_down_min_distance_metres: profile.combat_lie_down_min_distance_metres,
            evasive_action_probability: profile.evasive_action_probability,
            evasive_stand_roll_lie_down_probability: profile
                .evasive_stand_roll_lie_down_probability,
            evasive_kneel_roll_lie_down_probability: profile
                .evasive_kneel_roll_lie_down_probability,
            evasive_stand_roll_side_probability: profile.evasive_stand_roll_side_probability,
            evasive_kneel_roll_side_probability: profile.evasive_kneel_roll_side_probability,
            firing_max_rounds_per_sequence: profile.firing_max_rounds_per_sequence,
            firing_minimum_delay_seconds: profile.firing_minimum_delay_seconds,
            firing_random_delay_seconds: profile.firing_random_delay_seconds,
            firing_minimum_shot_delay_seconds: profile.firing_minimum_shot_delay_seconds,
            firing_random_shot_delay_seconds: profile.firing_random_shot_delay_seconds,
            firing_hit_probability_min_range: profile.firing_hit_probability_min_range,
            firing_hit_probability_max_range: profile.firing_hit_probability_max_range,
            firing_aim_precision: profile.firing_aim_precision,
            grenade_throw_probability: profile.grenade_throw_probability,
            grenade_throw_when_reload_probability: profile.grenade_throw_when_reload_probability,
            grenade_min_distance_metres: profile.grenade_min_distance_metres,
            grenade_max_distance_metres: profile.grenade_max_distance_metres,
            grenade_min_fly_time_seconds: profile.grenade_min_fly_time_seconds,
            grenade_random_fly_time_seconds: profile.grenade_random_fly_time_seconds,
            grenade_min_explode_time_seconds: profile.grenade_min_explode_time_seconds,
            grenade_random_explode_time_seconds: profile.grenade_random_explode_time_seconds,
            close_combat_hit_probability: profile.close_combat_hit_probability,
            close_combat_damage: profile.close_combat_damage,
        }
    }
}

impl AiCombatConfig {
    /// Returns the aim-precision factor scaling authored hit probabilities.
    #[must_use]
    pub fn aim_precision_factor(&self) -> f64 {
        (0.5 + 0.5 * f64::from(self.firing_aim_precision.clamp(0.0, 1.0))).clamp(0.0, 1.0)
    }

    /// Interpolates authored hit probability across weapon range with precision.
    #[must_use]
    pub fn hit_probability_at(&self, distance: f64, max_range: f64) -> f64 {
        let range = max_range.max(1.0);
        let factor = (distance / range).clamp(0.0, 1.0);
        let min_hit = f64::from(self.firing_hit_probability_min_range);
        let max_hit = f64::from(self.firing_hit_probability_max_range);

        ((min_hit + (max_hit - min_hit) * factor) * self.aim_precision_factor()).clamp(0.0, 1.0)
    }

    /// Resolves close-combat damage when within authored melee range.
    #[must_use]
    pub fn close_combat_damage_at(&self, distance: f64, knife_range: f64, roll: f64) -> f32 {
        if distance > knife_range.max(0.0)
            || roll > f64::from(self.close_combat_hit_probability.clamp(0.0, 1.0))
        {
            return 0.0;
        }

        self.close_combat_damage.max(0.0)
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

/// Loaded walk and run movement speeds for one AI actor.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiMovementConfig {
    /// Walk speed in metres per second from loaded locomotion root motion.
    pub walk_speed: f64,

    /// Run speed in metres per second from loaded locomotion root motion.
    pub run_speed: f64,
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

    /// Loaded walk and run movement speeds for this actor.
    pub movement: AiMovementConfig,

    /// Active or most recent evasive action.
    pub evasive_action: AiEvasiveAction,

    /// Side sign for evasive roll movement, or zero when unused.
    pub evasive_direction: i8,

    /// Remaining ticks of the active evasive action.
    pub evasive_ticks_remaining: i32,

    /// Remaining ticks before the next evasive decision.
    pub evasive_cooldown_ticks: i32,

    /// Deterministic evasive decision counter.
    pub evasive_counter: u32,

    /// Count of authored recoil recovery pauses triggered.
    pub recoil_recoveries: u32,

    /// Count of scheduled grenade throws.
    pub grenades_thrown: u32,

    /// Deterministic grenade decision counter.
    pub grenade_counter: u32,

    /// Remaining fuse ticks for the in-flight grenade.
    pub grenade_fuse_ticks: i32,

    /// Remaining ticks before another grenade may be thrown.
    pub grenade_cooldown_ticks: i32,

    /// Target position of the in-flight grenade.
    pub grenade_target: Option<WorldVector>,

    /// Origin position where the in-flight grenade was thrown.
    pub grenade_origin: Option<WorldVector>,

    /// Total fuse ticks from throw to detonation.
    pub grenade_fuse_total_ticks: i32,

    /// Total flight ticks before the grenade reaches its target.
    pub grenade_flight_ticks: i32,

    /// Current render-local projectile position while in flight.
    pub grenade_position: Option<WorldVector>,

    /// Current projectile velocity in metres per second.
    pub grenade_velocity: Option<WorldVector>,

    /// Number of world surfaces hit since the throw.
    pub grenade_bounces: u32,
}

impl AiCombatState {
    /// Clears transient firing cadence state while retaining weapon config.
    pub fn reset_transient(&mut self) {
        self.shot_sequence = 0;
        self.shot_cooldown_ticks = 0;
        self.sequence_rounds = 0;
        self.sequence_cooldown_ticks = 0;
        self.evasive_action = AiEvasiveAction::None;
        self.evasive_direction = 0;
        self.evasive_ticks_remaining = 0;
        self.evasive_cooldown_ticks = 0;
        self.evasive_counter = 0;
        self.recoil_recoveries = 0;
        self.grenades_thrown = 0;
        self.grenade_counter = 0;
        self.grenade_fuse_ticks = 0;
        self.grenade_cooldown_ticks = 0;
        self.grenade_target = None;
        self.grenade_origin = None;
        self.grenade_fuse_total_ticks = 0;
        self.grenade_flight_ticks = 0;
        self.grenade_position = None;
        self.grenade_velocity = None;
        self.grenade_bounces = 0;
    }

    /// Applies the authored initial combat movement delay on engage entry.
    pub(super) fn begin_engage_delay(&mut self) {
        if let Some(config) = self.config {
            self.evasive_cooldown_ticks =
                delay_ticks(f64::from(config.combat_initial_movement_delay_seconds));
        }
    }
}

/// Advances evasive action timing and returns a newly chosen action.
pub fn advance_evasive(agent: &mut AiAgent) -> Option<AiEvasiveAction> {
    if agent.state == AiAgentState::Dead {
        return None;
    }

    if agent.combat.evasive_ticks_remaining > 0 {
        agent.combat.evasive_ticks_remaining -= 1;

        if agent.combat.evasive_ticks_remaining == 0 {
            agent.combat.evasive_action = AiEvasiveAction::None;
        }
    }

    if agent.combat.evasive_cooldown_ticks > 0 {
        agent.combat.evasive_cooldown_ticks -= 1;

        return None;
    }

    let config = agent.combat.config?;

    if agent.state != AiAgentState::Engage
        || config.evasive_action_probability <= 0.0
        || agent.combat.evasive_ticks_remaining > 0
    {
        return None;
    }

    let target = agent.target_position?;
    let counter = agent.combat.evasive_counter;

    agent.combat.evasive_counter = counter.wrapping_add(1);
    agent.combat.evasive_cooldown_ticks =
        delay_ticks(f64::from(config.combat_movement_delay_seconds)).max(1);

    let trigger_roll = deterministic_unit(agent.id as u32, counter, 0xE7A5);

    if trigger_roll > f64::from(config.evasive_action_probability.max(0.0)) {
        return None;
    }

    let distance = target.minus(agent.position).length();
    let variant_roll = deterministic_unit(agent.id as u32, counter, 0x51DE);
    let action = choose_evasive_action(&config, distance, variant_roll);
    let direction_roll = deterministic_unit(agent.id as u32, counter, 0xD1A);

    agent.combat.evasive_action = action;
    agent.combat.evasive_direction = if direction_roll < 0.5 { -1 } else { 1 };
    agent.combat.evasive_ticks_remaining =
        delay_ticks(f64::from(config.combat_movement_delay_seconds)).max(1);

    (action != AiEvasiveAction::None).then_some(action)
}

/// Chooses one evasive action from authored weights and target distance.
fn choose_evasive_action(config: &AiCombatConfig, distance: f64, roll: f64) -> AiEvasiveAction {
    let mut weights = [
        f64::from(config.evasive_stand_roll_lie_down_probability.max(0.0)),
        f64::from(config.evasive_kneel_roll_lie_down_probability.max(0.0)),
        f64::from(config.evasive_stand_roll_side_probability.max(0.0)),
        f64::from(config.evasive_kneel_roll_side_probability.max(0.0)),
    ];
    let total: f64 = weights.iter().sum();

    if total <= f64::EPSILON {
        return AiEvasiveAction::None;
    }

    let scaled = roll.clamp(0.0, 1.0) * total;
    let mut cumulative = 0.0;

    for (index, weight) in weights.iter_mut().enumerate() {
        cumulative += *weight;

        if scaled <= cumulative {
            return evasive_variant(
                index,
                distance >= f64::from(config.combat_lie_down_min_distance_metres),
            );
        }
    }

    AiEvasiveAction::StandLieDown
}

/// Maps one weighted evasive index to an action, downgrading close lie-down.
fn evasive_variant(index: usize, can_lie_down: bool) -> AiEvasiveAction {
    match (index, can_lie_down) {
        (0, true) => AiEvasiveAction::StandLieDown,
        (1, true) => AiEvasiveAction::KneelLieDown,
        (0, false) | (2, _) => AiEvasiveAction::StandSideRoll,
        _ => AiEvasiveAction::KneelSideRoll,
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

    apply_recoil_recovery(agent, &config);

    true
}

/// Applies one deterministic recoil recovery pause after a shot.
fn apply_recoil_recovery(agent: &mut AiAgent, config: &AiCombatConfig) {
    let threshold = f64::from(config.recoil_threshold.clamp(0.0, 1.0));

    if threshold <= 0.0 {
        return;
    }

    let roll = deterministic_unit(agent.id as u32, agent.combat.shot_sequence, 0x5EC0);

    if roll <= threshold {
        agent.combat.recoil_recoveries = agent.combat.recoil_recoveries.wrapping_add(1);

        let recovery = delay_ticks(f64::from(config.combat_movement_delay_seconds)).max(1);

        agent.combat.sequence_cooldown_ticks = agent.combat.sequence_cooldown_ticks.max(recovery);
    }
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
pub(super) fn delay_ticks(seconds: f64) -> i32 {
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
