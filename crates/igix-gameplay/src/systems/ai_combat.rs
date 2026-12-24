//! Authored AI combat configuration and firing cadence state.

use crate::player::WorldVector;

use super::ai::AiAgent;
use super::ai_types::{AiAgentState, AiEvasiveAction};

pub(crate) mod config;

pub use config::AiCombatConfig;

/// 30 Hz reference tick rate used to convert authored seconds.
const TICKS_PER_SECOND: f32 = 30.0;

/// Loaded walk and run movement speeds for one AI actor.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiMovementConfig {
    /// Walk speed in metres per second from loaded locomotion root motion.
    pub walk_speed: f64,

    /// Run speed in metres per second from loaded locomotion root motion.
    pub run_speed: f64,
}

/// Recovered gun-flame visibility window in 30 Hz screen ticks.
const MUZZLE_FLASH_TICKS: i32 = 2;

/// AI combat active shot sequence and cooldown state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatShot {
    /// Deterministic shot sequence counter for authored firing rolls.
    pub shot_sequence: u32,

    /// Remaining ticks before the next shot is allowed.
    pub shot_cooldown_ticks: i32,

    /// Remaining 30 Hz combat ticks showing the recovered muzzle flash.
    pub muzzle_flash_ticks: i32,
}

/// AI combat burst sequence rounds and cooldown state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatSequence {
    /// Rounds fired in the current firing sequence.
    pub sequence_rounds: i32,

    /// Rounds selected for the current firing sequence, or zero before sizing.
    pub sequence_round_limit: i32,

    /// Remaining ticks before the next firing sequence may start.
    pub sequence_cooldown_ticks: i32,
}

/// AI combat evasive direction, cooldown and counter state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatEvasiveState {
    /// Side sign for evasive roll movement, or zero when unused.
    pub evasive_direction: i8,

    /// Remaining ticks of the active evasive action.
    pub evasive_ticks_remaining: i32,

    /// Remaining ticks before the next evasive decision.
    pub evasive_cooldown_ticks: i32,

    /// Deterministic evasive decision counter.
    pub evasive_counter: u32,
}

/// AI combat thrown-grenade fuse, flight, position and bounce state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatGrenadeState {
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

    /// Recovered oriented rigid-body state for the in-flight grenade.
    pub(crate) grenade_body: Option<super::grenade_body::GrenadeBodyState>,
}

/// AI combat bound weapon, configuration, prone and recoil state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatWeaponState {
    /// Authored primary weapon id resolved from a child gun task.
    pub weapon_id: Option<i32>,

    /// Loaded magazine capacity for the bound weapon, or zero when unknown.
    pub clip_capacity: i32,

    /// Rounds remaining in the AI weapon magazine.
    pub clip_remaining: i32,

    /// Authored reload duration in 30 Hz ticks.
    pub reload_duration_ticks: i32,

    /// Remaining ticks of an active authored magazine reload.
    pub reload_ticks_remaining: i32,

    /// Authored AI type and difficulty combat configuration.
    pub config: Option<AiCombatConfig>,

    /// Remaining ticks of the scripted prone posture from `AIAction_FallFlat`.
    pub prone_ticks_remaining: i32,

    /// Whether the active route was installed by `AIAction_RunPanicking`.
    pub panic_active: bool,

    /// Count of authored recoil recovery pauses triggered.
    pub recoil_recoveries: u32,

    /// Count of scheduled grenade throws.
    pub grenades_thrown: u32,
}

/// Authored weapon binding and mutable firing cadence state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiCombatState {
    /// AI combat bound weapon, configuration, prone and recoil state.
    pub weapon_state: AiCombatWeaponState,

    /// AI combat active shot sequence and cooldown state.
    pub ai_combat_shot: AiCombatShot,

    /// AI combat burst sequence rounds and cooldown state.
    pub ai_combat_sequence: AiCombatSequence,

    /// Loaded walk and run movement speeds for this actor.
    pub movement: AiMovementConfig,

    /// Active or most recent evasive action.
    pub evasive_action: AiEvasiveAction,

    /// AI combat evasive direction, cooldown and counter state.
    pub evasive_state: AiCombatEvasiveState,

    /// AI combat thrown-grenade fuse, flight, position and bounce state.
    pub grenade_state: AiCombatGrenadeState,
}

impl AiCombatState {
    /// Clears transient firing cadence state while retaining weapon config.
    pub fn reset_transient(&mut self) {
        self.ai_combat_shot.shot_sequence = 0;
        self.ai_combat_shot.shot_cooldown_ticks = 0;
        self.ai_combat_shot.muzzle_flash_ticks = 0;
        self.ai_combat_sequence.sequence_rounds = 0;
        self.ai_combat_sequence.sequence_round_limit = 0;
        self.ai_combat_sequence.sequence_cooldown_ticks = 0;
        self.weapon_state.clip_remaining = self.weapon_state.clip_capacity;
        self.weapon_state.reload_ticks_remaining = 0;
        self.evasive_action = AiEvasiveAction::None;
        self.evasive_state.evasive_direction = 0;
        self.evasive_state.evasive_ticks_remaining = 0;
        self.weapon_state.prone_ticks_remaining = 0;
        self.weapon_state.panic_active = false;
        self.evasive_state.evasive_cooldown_ticks = 0;
        self.evasive_state.evasive_counter = 0;
        self.weapon_state.recoil_recoveries = 0;
        self.weapon_state.grenades_thrown = 0;
        self.grenade_state.grenade_counter = 0;
        self.grenade_state.grenade_fuse_ticks = 0;
        self.grenade_state.grenade_cooldown_ticks = 0;
        self.grenade_state.grenade_target = None;
        self.grenade_state.grenade_origin = None;
        self.grenade_state.grenade_fuse_total_ticks = 0;
        self.grenade_state.grenade_flight_ticks = 0;
        self.grenade_state.grenade_position = None;
        self.grenade_state.grenade_velocity = None;
        self.grenade_state.grenade_body = None;
        self.grenade_state.grenade_bounces = 0;
    }

    /// Applies the authored initial combat movement delay on engage entry.
    pub(super) fn begin_engage_delay(&mut self) {
        if let Some(config) = self.weapon_state.config {
            self.evasive_state.evasive_cooldown_ticks = delay_ticks(f64::from(
                config
                    .ai_combat_combat
                    .combat_initial_movement_delay_seconds,
            ));
        }
    }
}

impl AiAgent {
    /// Advances evasive action timing and returns a newly chosen action.
    pub fn advance_evasive(&mut self) -> Option<AiEvasiveAction> {
        if self.state == AiAgentState::Dead {
            return None;
        }

        if self.combat.evasive_state.evasive_ticks_remaining > 0 {
            self.combat.evasive_state.evasive_ticks_remaining -= 1;

            if self.combat.evasive_state.evasive_ticks_remaining == 0 {
                self.combat.evasive_action = AiEvasiveAction::None;
            }
        }

        if self.combat.evasive_state.evasive_cooldown_ticks > 0 {
            self.combat.evasive_state.evasive_cooldown_ticks -= 1;

            return None;
        }

        let config = self.combat.weapon_state.config?;

        if self.state != AiAgentState::Engage
            || config.ai_combat_evasive.evasive_action_probability <= 0.0
            || self.combat.evasive_state.evasive_ticks_remaining > 0
        {
            return None;
        }

        let target = self.target.target_position?;
        let counter = self.combat.evasive_state.evasive_counter;

        self.combat.evasive_state.evasive_counter = counter.wrapping_add(1);
        self.combat.evasive_state.evasive_cooldown_ticks = delay_ticks(f64::from(
            config.ai_combat_combat.combat_movement_delay_seconds,
        ))
        .max(1);

        let trigger_roll = deterministic_unit(self.core.id as u32, counter, 0xE7A5);

        if trigger_roll > f64::from(config.ai_combat_evasive.evasive_action_probability.max(0.0)) {
            return None;
        }

        let distance = target.minus(self.position).length();
        let variant_roll = deterministic_unit(self.core.id as u32, counter, 0x51DE);
        let action = choose_evasive_action(&config, distance, variant_roll);
        let direction_roll = deterministic_unit(self.core.id as u32, counter, 0xD1A);

        self.combat.evasive_action = action;
        self.combat.evasive_state.evasive_direction = if direction_roll < 0.5 { -1 } else { 1 };
        self.combat.evasive_state.evasive_ticks_remaining = delay_ticks(f64::from(
            config.ai_combat_combat.combat_movement_delay_seconds,
        ))
        .max(1);

        (action != AiEvasiveAction::None).then_some(action)
    }
}

/// Chooses one evasive action from authored weights and target distance.
fn choose_evasive_action(config: &AiCombatConfig, distance: f64, roll: f64) -> AiEvasiveAction {
    let mut weights = [
        f64::from(
            config
                .ai_combat_evasive
                .evasive_stand_roll_lie_down_probability
                .max(0.0),
        ),
        f64::from(
            config
                .ai_combat_evasive
                .evasive_kneel_roll_lie_down_probability
                .max(0.0),
        ),
        f64::from(
            config
                .ai_combat_evasive
                .evasive_stand_roll_side_probability
                .max(0.0),
        ),
        f64::from(
            config
                .ai_combat_evasive
                .evasive_kneel_roll_side_probability
                .max(0.0),
        ),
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
                distance >= f64::from(config.ai_combat_combat.combat_lie_down_min_distance_metres),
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

impl AiAgent {
    /// Consumes one 30 Hz combat tick of muzzle-flash visibility.
    pub(super) fn tick_muzzle_flash(&mut self) {
        self.combat.ai_combat_shot.muzzle_flash_ticks = self
            .combat
            .ai_combat_shot
            .muzzle_flash_ticks
            .saturating_sub(1);
    }

    /// Restarts the recovered muzzle-flash visibility window for one shot.
    pub(super) fn trigger_muzzle_flash(&mut self) {
        self.combat.ai_combat_shot.muzzle_flash_ticks = MUZZLE_FLASH_TICKS;
    }

    /// Reports whether the living agent's muzzle flash is visible this tick.
    #[must_use]
    pub fn muzzle_flash_visible(&self) -> bool {
        self.state != AiAgentState::Dead && self.combat.ai_combat_shot.muzzle_flash_ticks > 0
    }

    /// Advances aim timing and authored firing cadence for one agent tick.
    pub(super) fn advance_fire_order(&mut self) -> bool {
        if self.fire.fire_aim_ticks > 0 {
            self.fire.fire_aim_ticks -= 1;

            return false;
        }

        if self.advance_weapon_reload() {
            return false;
        }

        let Some(config) = self.combat.weapon_state.config else {
            return true;
        };

        if self.combat.ai_combat_sequence.sequence_cooldown_ticks > 0 {
            self.combat.ai_combat_sequence.sequence_cooldown_ticks -= 1;

            return false;
        }

        if self.combat.ai_combat_shot.shot_cooldown_ticks > 0 {
            self.combat.ai_combat_shot.shot_cooldown_ticks -= 1;

            return false;
        }

        if self.combat.weapon_state.clip_capacity > 0
            && self.combat.weapon_state.clip_remaining <= 0
        {
            self.start_weapon_reload();
            begin_sequence_delay(self, &config);

            return false;
        }

        if self.combat.ai_combat_sequence.sequence_round_limit <= 0 {
            self.combat.ai_combat_sequence.sequence_round_limit =
                sequence_round_limit(self, &config);
        }

        let sequence_limit = self.combat.ai_combat_sequence.sequence_round_limit;

        if sequence_limit > 0 && self.combat.ai_combat_sequence.sequence_rounds >= sequence_limit {
            begin_sequence_delay(self, &config);

            return false;
        }

        self.combat.ai_combat_shot.shot_sequence =
            self.combat.ai_combat_shot.shot_sequence.wrapping_add(1);
        self.combat.ai_combat_sequence.sequence_rounds += 1;

        if self.combat.weapon_state.clip_capacity > 0 {
            self.combat.weapon_state.clip_remaining -= 1;
        }

        let shot_roll = deterministic_unit(
            self.core.id as u32,
            self.combat.ai_combat_shot.shot_sequence,
            0x51A7,
        );
        let shot_delay = f64::from(config.ai_combat_firing.firing_minimum_shot_delay_seconds)
            + shot_roll * f64::from(config.ai_combat_firing.firing_random_shot_delay_seconds);

        self.combat.ai_combat_shot.shot_cooldown_ticks = delay_ticks(shot_delay);

        if sequence_limit > 0 && self.combat.ai_combat_sequence.sequence_rounds >= sequence_limit {
            begin_sequence_delay(self, &config);
        }

        apply_recoil_recovery(self, &config);

        true
    }

    /// Advances an active magazine reload and refills on completion.
    fn advance_weapon_reload(&mut self) -> bool {
        let state = &mut self.combat.weapon_state;

        if state.reload_ticks_remaining <= 0 {
            return false;
        }

        state.reload_ticks_remaining -= 1;

        if state.reload_ticks_remaining == 0 {
            state.clip_remaining = state.clip_capacity;
        }

        true
    }

    /// Starts a configured reload or refills immediately when no duration is authored.
    fn start_weapon_reload(&mut self) {
        let state = &mut self.combat.weapon_state;

        if state.reload_duration_ticks > 0 {
            state.reload_ticks_remaining = state.reload_duration_ticks;
        } else {
            state.clip_remaining = state.clip_capacity;
        }
    }
}

/// Applies one deterministic recoil recovery pause after a shot.
fn apply_recoil_recovery(agent: &mut AiAgent, config: &AiCombatConfig) {
    let threshold = f64::from(config.ai_combat_core.recoil_threshold.clamp(0.0, 1.0));

    if threshold <= 0.0 {
        return;
    }

    let roll = deterministic_unit(
        agent.core.id as u32,
        agent.combat.ai_combat_shot.shot_sequence,
        0x5EC0,
    );

    if roll <= threshold {
        agent.combat.weapon_state.recoil_recoveries =
            agent.combat.weapon_state.recoil_recoveries.wrapping_add(1);

        let recovery = delay_ticks(f64::from(
            config.ai_combat_combat.combat_movement_delay_seconds,
        ))
        .max(1);

        agent.combat.ai_combat_sequence.sequence_cooldown_ticks = agent
            .combat
            .ai_combat_sequence
            .sequence_cooldown_ticks
            .max(recovery);
    }
}

/// Resolves the authored clip-fraction burst limit for one firing sequence.
fn sequence_round_limit(agent: &AiAgent, config: &AiCombatConfig) -> i32 {
    let capacity = agent.combat.weapon_state.clip_capacity;
    let max_rounds = config.ai_combat_firing.firing_max_rounds_per_sequence;

    if capacity <= 0 {
        return max_rounds;
    }

    let remaining = agent.combat.weapon_state.clip_remaining;
    let selected = if remaining == capacity || remaining < 2 {
        let roll = deterministic_unit(
            agent.core.id as u32,
            agent.combat.ai_combat_shot.shot_sequence,
            0x3D70,
        );
        let minimum = f64::from(
            config
                .ai_combat_firing
                .firing_min_clip_percentage
                .clamp(0.0, 1.0),
        );
        let random = f64::from(
            config
                .ai_combat_firing
                .firing_random_clip_percentage
                .clamp(0.0, 1.0),
        );
        let computed = (f64::from(capacity) * (roll * random + minimum) + 0.5).floor() as i32;

        computed.max(1)
    } else {
        remaining.max(1)
    };

    if max_rounds > 0 {
        selected.min(max_rounds)
    } else {
        selected
    }
}

/// Starts the authored inter-sequence delay and resets the burst count.
fn begin_sequence_delay(agent: &mut AiAgent, config: &AiCombatConfig) {
    let roll = deterministic_unit(
        agent.core.id as u32,
        agent.combat.ai_combat_shot.shot_sequence,
        0x9E37,
    );
    let delay = f64::from(config.ai_combat_firing.firing_minimum_delay_seconds)
        + roll * f64::from(config.ai_combat_firing.firing_random_delay_seconds);

    agent.combat.ai_combat_sequence.sequence_rounds = 0;
    agent.combat.ai_combat_sequence.sequence_round_limit = 0;
    agent.combat.ai_combat_sequence.sequence_cooldown_ticks = delay_ticks(delay);
}

/// Converts one authored delay in seconds into rounded 30 Hz ticks.
pub(crate) fn delay_ticks(seconds: f64) -> i32 {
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
