//! Authored AI combat tuning configuration records.

use crate::definitions::AiConfigProfile;

/// AI combat movement delays, targeting timeout and tracking distances.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatCombat {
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
}

/// AI combat evasive action and roll probability tuning.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatEvasive {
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
}

/// AI combat firing cadence, spread and hit-probability tuning.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatFiring {
    /// Authored Maximum rounds per firing sequence.
    pub firing_max_rounds_per_sequence: i32,

    /// Authored minimum fraction of the magazine consumed by one sequence.
    pub firing_min_clip_percentage: f32,

    /// Authored random fraction added to the minimum clip percentage.
    pub firing_random_clip_percentage: f32,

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
}

/// AI combat grenade throw probabilities, distances and flight timing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatGrenade {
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
}

/// AI close-combat damage and hit-probability tuning.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatClose {
    /// Authored close-combat hit probability.
    pub close_combat_hit_probability: f32,

    /// Authored close-combat damage amount.
    pub close_combat_damage: f32,
}

/// AI combat damage scale and recoil threshold tuning.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatCore {
    /// Authored damage scale factor applied to outgoing weapon damage.
    pub damage_scale: f32,

    /// Authored recoil threshold probability.
    pub recoil_threshold: f32,
}

/// Authored combat tuning copied from one AI type and difficulty profile.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AiCombatConfig {
    /// AI combat damage scale and recoil threshold tuning.
    pub ai_combat_core: AiCombatCore,

    /// AI combat movement delays, targeting timeout and tracking distances.
    pub ai_combat_combat: AiCombatCombat,

    /// AI combat evasive action and roll probability tuning.
    pub ai_combat_evasive: AiCombatEvasive,

    /// AI combat firing cadence, spread and hit-probability tuning.
    pub ai_combat_firing: AiCombatFiring,

    /// AI combat grenade throw probabilities, distances and flight timing.
    pub ai_combat_grenade: AiCombatGrenade,

    /// AI close-combat damage and hit-probability tuning.
    pub ai_combat_close: AiCombatClose,
}

impl AiCombatConfig {
    /// Copies combat tuning from one loaded AI configuration profile.
    #[must_use]
    pub fn from_profile(profile: &AiConfigProfile) -> Self {
        let mut combat = profile.combat;

        combat.ai_combat_firing.firing_min_clip_percentage = profile.firing_min_clip_percentage;
        combat.ai_combat_firing.firing_random_clip_percentage =
            profile.firing_random_clip_percentage;

        combat
    }
}

impl AiCombatConfig {
    /// Returns the aim-precision factor scaling authored hit probabilities.
    #[must_use]
    pub fn aim_precision_factor(&self) -> f64 {
        (0.5 + 0.5 * f64::from(self.ai_combat_firing.firing_aim_precision.clamp(0.0, 1.0)))
            .clamp(0.0, 1.0)
    }

    /// Interpolates authored hit probability across weapon range with precision.
    #[must_use]
    pub fn hit_probability_at(&self, distance: f64, max_range: f64) -> f64 {
        let range = max_range.max(1.0);
        let factor = (distance / range).clamp(0.0, 1.0);
        let min_hit = f64::from(self.ai_combat_firing.firing_hit_probability_min_range);
        let max_hit = f64::from(self.ai_combat_firing.firing_hit_probability_max_range);

        ((min_hit + (max_hit - min_hit) * factor) * self.aim_precision_factor()).clamp(0.0, 1.0)
    }

    /// Resolves close-combat damage when within authored melee range.
    #[must_use]
    pub fn close_combat_damage_at(&self, distance: f64, knife_range: f64, roll: f64) -> f32 {
        if distance > knife_range.max(0.0)
            || roll
                > f64::from(
                    self.ai_combat_close
                        .close_combat_hit_probability
                        .clamp(0.0, 1.0),
                )
        {
            return 0.0;
        }

        self.ai_combat_close.close_combat_damage.max(0.0)
    }
}
