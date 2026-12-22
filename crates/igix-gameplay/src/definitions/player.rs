//! Human-player tuning, weapon cycle, category and ammo-limit extraction.

use igix_qvm::BootstrapError;

use crate::error::{GameplayError, GameplayErrorKind};

use super::reader::ArgumentReader;
use super::script::{DefinitionRuntime, DefinitionRuntimeBindings, ScriptCall};

/// Converts recovered script speed scales to metres per second.
///
/// `DefineHumanPlayerGeneral` stores forward, vertical and side speed values
/// scaled by `4096000 * 9.259259059e-06` raw units per tick; multiplying by
/// 30 ticks/second and dividing by 4096 raw units/metre reduces to `5 / 18`.
const SCRIPT_SPEED_TO_METRES_PER_SECOND: f64 = 5.0 / 18.0;

/// Converts the recovered side-speed token to airborne acceleration.
///
/// The fall state adds the script side scale, stored as
/// `token * 4096000 * 9.259259059e-06` raw units per tick, to velocity on
/// every fall tick. Converting raw units per tick squared through 30
/// ticks/second and 4096 raw units/metre yields `token * 8.333333` m/s².
const SCRIPT_AIR_ACCELERATION_TO_METRES_PER_SECOND_SQUARED: f64 =
    4096000.0 * 9.259259059e-06 * 30.0 * 30.0 / 4096.0;

/// Converts script-authored player view-model aim-offset distances to metres.
///
/// `HumanPlayerDefineGeneralScript` multiplies the token by 4096 raw engine
/// units per metre, so the token itself is the distance in metres and dividing
/// the resulting raw-unit step by 4096 cancels the conversion.
const SCRIPT_DISTANCE_TO_METRES: f64 = 1.0;

/// Converts a script-authored seconds token to a 30 Hz tick count.
///
/// The recovered handler truncates `token * 30.0` to a signed integer.
const SCRIPT_SECONDS_TO_TICKS: f64 = 30.0;

/// Scalar player tuning values from `DefineHumanPlayerGeneral`.
#[derive(Debug, Clone, PartialEq)]
pub struct HumanPlayerGeneral {
    /// Global movement scale.
    pub movement_scale: f32,

    /// Forward speed scale applied to player movement input.
    pub forward_speed_scale: f32,

    /// Vertical speed scale applied to climbing or vertical motion input.
    pub vertical_speed_scale: f32,

    /// Sideways speed scale.
    pub side_speed_scale: f32,

    /// Low view-model aim-offset approach distance in script metres.
    ///
    /// `HumanPlayerDefineGeneralScript` multiplies this token by 4096 raw
    /// engine units per metre. Recovered action state `0x2c` moves the weapon
    /// lateral aim offset toward `-fall_scale_low` for left input and
    /// `+fall_scale_low` for right input, one tick division at a time.
    pub fall_scale_low: f32,

    /// High view-model aim-offset approach distance in script metres.
    ///
    /// Recovered action state `0x2c` moves the weapon vertical aim offset
    /// toward `+fall_scale_high` while crouched with forward input held, and
    /// back to zero while crouched without forward input.
    pub fall_scale_high: f32,

    /// View-model aim-offset approach duration in script seconds.
    ///
    /// Converted to a 30 Hz tick divisor by truncating `token * 30.0` during
    /// player definition loading. Non-positive converted tick counts fail
    /// closed so the recovered per-tick step cannot divide by zero.
    pub fall_tick_count: f32,

    /// Maximum damage threshold and fall-damage scale.
    ///
    /// Recovered player creation assigns this value to the damage threshold;
    /// landing damage and `player_fall_1..3` tiers use it directly.
    pub fall_sound_scale: f32,

    /// Fence-shock damage multiplier from the recovered game-event handler.
    ///
    /// Active `Fence` task volumes apply this authored scale when the player
    /// crosses the recovered shock box, then enforce the recovered 45-tick
    /// shock cooldown.
    pub fall_sound_limit: f32,

    /// Seventeen per-direction response scales in slot order.
    ///
    /// The recovered `DefineHumanPlayerGeneral` handler writes this table, and
    /// the recovered executable contains no read of `gPlayerMovementTuning`.
    /// IGIX preserves the authored values and exposes the table without
    /// inventing a gameplay factor; see audit issue #368 and #300.
    pub movement_tuning: Vec<f32>,

    /// Seventeen action-state tuning slots in declaration order.
    ///
    /// The recovered `DefineHumanPlayerGeneral` handler writes this table, and
    /// the recovered executable contains no read of `gPlayerActionTuning`.
    /// IGIX preserves the authored values unchanged; see #300.
    pub action_tuning: Vec<f32>,
}

impl HumanPlayerGeneral {
    /// Returns the authored maximum damage threshold used as player health.
    ///
    /// The recovered player creation assigns the fall-sound scale to the
    /// player's damage threshold field, so landing damage, sound tiers and
    /// healing share this loaded scale instead of a normalized constant.
    #[must_use]
    pub fn max_health(&self) -> f32 {
        self.fall_sound_scale
    }

    /// Returns the loaded fall-damage scale used with excess impact speed.
    #[must_use]
    pub fn fall_damage_scale(&self) -> f64 {
        f64::from(self.fall_sound_scale)
    }

    /// Selects the recovered `player_fall_1..3` tier from authored thresholds.
    #[must_use]
    pub fn fall_sound_tier(&self, raw_damage: f32) -> Option<u8> {
        let scale = self.fall_sound_scale;

        if !scale.is_finite() || scale <= 0.0 || raw_damage <= 0.0 {
            return None;
        }

        if raw_damage >= scale * 0.2 {
            Some(3)
        } else if raw_damage >= scale * 0.1 {
            Some(2)
        } else {
            Some(1)
        }
    }

    /// Returns the recovered fence-shock damage multiplier.
    #[must_use]
    pub fn fence_shock_damage_scale(&self) -> f32 {
        self.fall_sound_limit.max(0.0)
    }

    /// Returns the lateral view-model aim-offset approach distance in metres.
    ///
    /// The authored token is scaled by the recovered 4096 raw units per metre.
    #[must_use]
    pub fn view_model_lateral_offset_metres(&self) -> f64 {
        f64::from(self.fall_scale_low.max(0.0)) * SCRIPT_DISTANCE_TO_METRES
    }

    /// Returns the vertical view-model aim-offset approach distance in metres.
    ///
    /// The authored token is scaled by the recovered 4096 raw units per metre.
    #[must_use]
    pub fn view_model_vertical_offset_metres(&self) -> f64 {
        f64::from(self.fall_scale_high.max(0.0)) * SCRIPT_DISTANCE_TO_METRES
    }

    /// Returns the truncated 30 Hz tick divisor for view-model aim offsets.
    ///
    /// Definition loading rejects values that do not convert to at least one
    /// tick, so this helper always returns a positive count.
    #[must_use]
    pub fn view_model_offset_tick_count(&self) -> u32 {
        let ticks = (f64::from(self.fall_tick_count) * SCRIPT_SECONDS_TO_TICKS).trunc();

        if !ticks.is_finite() || ticks < 1.0 {
            1
        } else {
            ticks.min(f64::from(u32::MAX)) as u32
        }
    }

    /// Returns retail forward/back movement speed in metres per second.
    #[must_use]
    pub fn forward_speed_metres_per_second(&self) -> f64 {
        f64::from(self.forward_speed_scale) * SCRIPT_SPEED_TO_METRES_PER_SECOND
    }

    /// Returns retail sidestep speed in metres per second from the side scale.
    #[must_use]
    pub fn side_speed_metres_per_second(&self) -> f64 {
        self.forward_speed_metres_per_second() * f64::from(self.side_speed_scale)
    }

    /// Returns retail jump launch speed in metres per second.
    #[must_use]
    pub fn jump_speed_metres_per_second(&self) -> f64 {
        f64::from(self.vertical_speed_scale) * SCRIPT_SPEED_TO_METRES_PER_SECOND
    }

    /// Returns retail horizontal jump launch speed in metres per second.
    ///
    /// `EnterPlayerState1C` normalizes the current root-motion direction and
    /// scales it by the loaded forward speed scale.
    #[must_use]
    pub fn jump_horizontal_speed_metres_per_second(&self) -> f64 {
        self.forward_speed_metres_per_second()
    }

    /// Returns recovered airborne input acceleration in metres per second squared.
    ///
    /// `UpdateHumanPlayerFall` applies the loaded side-speed scale to both
    /// forward/back and side input on every airborne tick.
    #[must_use]
    pub fn air_acceleration_metres_per_second_squared(&self) -> f64 {
        f64::from(self.side_speed_scale) * SCRIPT_AIR_ACCELERATION_TO_METRES_PER_SECOND_SQUARED
    }
}

/// One player weapon-selection category group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerWeaponCategory {
    /// Zero-based category slot from zero through eight.
    pub group: usize,

    /// Weapon ids belonging to this category in selection order.
    pub weapon_ids: Vec<i32>,
}

/// One player reserve ammunition limit keyed by calibre or ammo id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAmmoLimit {
    /// Raw calibre or ammo key from the script.
    pub key: i32,

    /// Maximum reserve amount for this slot.
    pub limit: i32,
}

/// Complete player script configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDefinition {
    /// General movement and action tuning values.
    pub general: HumanPlayerGeneral,

    /// Ordered weapon cycle ids.
    pub weapon_cycle: Vec<i32>,

    /// Nine weapon selection categories.
    pub categories: Vec<PlayerWeaponCategory>,

    /// Reserve limits for configured calibres or ammo ids.
    pub ammo_limits: Vec<PlayerAmmoLimit>,
}

/// Partial player definition accumulated from native callbacks.
#[derive(Debug, Default)]
pub(crate) struct PlayerAccumulator {
    /// General movement and action tuning callback result.
    general: Option<HumanPlayerGeneral>,

    /// Ordered weapon selection cycle.
    cycle: Option<Vec<i32>>,

    /// Nine weapon selection categories.
    categories: Option<Vec<PlayerWeaponCategory>>,

    /// Reserve ammunition limits.
    limits: Option<Vec<PlayerAmmoLimit>>,
}

impl PlayerAccumulator {
    /// Stores the general tuning callback and rejects duplicate calls.
    fn set_general(
        &mut self,
        value: HumanPlayerGeneral,
        call: &ScriptCall,
    ) -> Result<(), GameplayError> {
        set_once(&mut self.general, value, call)
    }

    /// Stores the weapon cycle callback and rejects duplicate calls.
    fn set_cycle(&mut self, value: Vec<i32>, call: &ScriptCall) -> Result<(), GameplayError> {
        set_once(&mut self.cycle, value, call)
    }

    /// Stores the category callback and rejects duplicate calls.
    fn set_categories(
        &mut self,
        value: Vec<PlayerWeaponCategory>,
        call: &ScriptCall,
    ) -> Result<(), GameplayError> {
        set_once(&mut self.categories, value, call)
    }

    /// Stores the ammo-limit callback and rejects duplicate calls.
    fn set_limits(
        &mut self,
        value: Vec<PlayerAmmoLimit>,
        call: &ScriptCall,
    ) -> Result<(), GameplayError> {
        set_once(&mut self.limits, value, call)
    }

    /// Requires all four callbacks and returns the complete player definition.
    pub(crate) fn finish(self) -> Result<PlayerDefinition, GameplayError> {
        Ok(PlayerDefinition {
            general: require_part(self.general, "DefineHumanPlayerGeneral", "humanplayer")?,
            weapon_cycle: require_part(self.cycle, "DefineHumanPlayerWeaponCycle", "humanplayer")?,
            categories: require_part(
                self.categories,
                "DefineHumanPlayerWeaponCategory",
                "humanplayer",
            )?,
            ammo_limits: require_part(self.limits, "DefineHumanPlayerAmmoLimit", "humanplayer")?,
        })
    }
}

/// Binds human-player definition callbacks onto a definition runtime.
pub(crate) trait PlayerDefinitionBindings {
    /// Registers native human-player definition bindings.
    fn register_player_definitions(&mut self) -> Result<(), BootstrapError>;
}

impl PlayerDefinitionBindings for DefinitionRuntime {
    fn register_player_definitions(&mut self) -> Result<(), BootstrapError> {
        self.bind_call("DefineHumanPlayerGeneral", |state, call| {
            state
                .core_state
                .player
                .set_general(parse_general(call)?, call)
        })?;
        self.bind_call("DefineHumanPlayerWeaponCycle", |state, call| {
            state.core_state.player.set_cycle(parse_cycle(call)?, call)
        })?;
        self.bind_call("DefineHumanPlayerWeaponCategory", |state, call| {
            state
                .core_state
                .player
                .set_categories(parse_categories(call)?, call)
        })?;

        self.bind_call("DefineHumanPlayerAmmoLimit", |state, call| {
            state
                .core_state
                .player
                .set_limits(parse_limits(call)?, call)
        })
    }
}

/// Stores one parsed callback value and rejects duplicate callbacks.
fn set_once<T>(slot: &mut Option<T>, value: T, call: &ScriptCall) -> Result<(), GameplayError> {
    if slot.is_some() {
        return Err(GameplayError::at(
            GameplayErrorKind::DuplicateDefinition,
            &call.script,
            call.pc,
            format!("duplicate {} callback", call.name),
        ));
    }

    *slot = Some(value);

    Ok(())
}

/// Requires one callback part to be present.
fn require_part<T>(value: Option<T>, name: &str, input: &str) -> Result<T, GameplayError> {
    value.ok_or_else(|| {
        GameplayError::without_offset(
            GameplayErrorKind::UnknownDefinition,
            input,
            format!("missing {name} callback"),
        )
    })
}

/// Parses the 43-number `DefineHumanPlayerGeneral` callback.
fn parse_general(call: &ScriptCall) -> Result<HumanPlayerGeneral, GameplayError> {
    let values = call.values();

    if values.len() != 43 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            format!(
                "DefineHumanPlayerGeneral expects 43 arguments, found {}",
                values.len()
            ),
        ));
    }

    let mut reader = call.reader("HumanPlayerGeneral", 0);
    let general = HumanPlayerGeneral {
        movement_scale: reader.float("movement scale")?,
        forward_speed_scale: reader.float("forward speed scale")?,
        vertical_speed_scale: reader.float("vertical speed scale")?,
        side_speed_scale: reader.float("side speed scale")?,
        fall_scale_low: reader.float("fall scale low")?,
        fall_scale_high: reader.float("fall scale high")?,
        fall_tick_count: reader.float("fall tick count")?,
        fall_sound_scale: reader.float("fall sound scale")?,
        fall_sound_limit: reader.float("fall sound limit")?,
        movement_tuning: read_f32_array(&mut reader, 17, "movement tuning")?,
        action_tuning: read_f32_array(&mut reader, 17, "action tuning")?,
    };

    validate_general(call, &general)?;

    Ok(general)
}

/// Rejects recovered player tuning values that would produce invalid runtime steps.
fn validate_general(call: &ScriptCall, general: &HumanPlayerGeneral) -> Result<(), GameplayError> {
    if general.fall_scale_low < 0.0 || general.fall_scale_high < 0.0 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerGeneral fall scale distances must be non-negative",
        ));
    }

    let ticks = (f64::from(general.fall_tick_count) * SCRIPT_SECONDS_TO_TICKS).trunc();

    if !ticks.is_finite() || ticks < 1.0 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            format!(
                "DefineHumanPlayerGeneral fall tick count {} converts to no 30 Hz ticks",
                general.fall_tick_count
            ),
        ));
    }

    if general.fall_sound_limit < 0.0 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerGeneral fall sound limit must be non-negative",
        ));
    }

    if general.fall_sound_scale <= 0.0 {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerGeneral fall sound scale must be positive",
        ));
    }

    Ok(())
}

/// Reads a fixed-count list of real values from one reader.
fn read_f32_array(
    reader: &mut ArgumentReader<'_>,
    count: usize,
    prefix: &str,
) -> Result<Vec<f32>, GameplayError> {
    let mut values = Vec::with_capacity(count);

    for index in 0..count {
        values.push(reader.float(&format!("{prefix}[{index}]"))?);
    }

    Ok(values)
}

/// Parses the `DefineHumanPlayerWeaponCycle` callback.
fn parse_cycle(call: &ScriptCall) -> Result<Vec<i32>, GameplayError> {
    let values = call.values();

    if values.is_empty() {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerWeaponCycle requires at least one weapon id",
        ));
    }

    let mut reader = call.reader("HumanPlayerWeaponCycle", 0);
    let mut cycle = Vec::with_capacity(values.len());

    for index in 0..values.len() {
        cycle.push(reader.resolved_int(&format!("cycle[{index}]"))?);
    }

    Ok(cycle)
}

/// Parses nine count-prefixed weapon category groups.
fn parse_categories(call: &ScriptCall) -> Result<Vec<PlayerWeaponCategory>, GameplayError> {
    let mut reader = call.reader("HumanPlayerWeaponCategory", 0);
    let mut categories = Vec::with_capacity(9);

    for group in 0..9 {
        let count = reader.int(&format!("group[{group}].count"))?;

        if !(0..=128).contains(&count) {
            return Err(GameplayError::malformed(
                &call.script,
                call.pc,
                format!("weapon category {group} has invalid count {count}"),
            ));
        }

        let mut weapon_ids = Vec::with_capacity(count as usize);

        for index in 0..count {
            let label = format!("group[{group}].weapon[{index}]");
            weapon_ids.push(reader.resolved_int(&label)?);
        }

        categories.push(PlayerWeaponCategory { group, weapon_ids });
    }

    if !reader.remaining().is_empty() {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerWeaponCategory has trailing arguments after nine groups",
        ));
    }

    Ok(categories)
}

/// Parses the flat `(calibre-or-ammo-id, limit)` pair list.
fn parse_limits(call: &ScriptCall) -> Result<Vec<PlayerAmmoLimit>, GameplayError> {
    let values = call.values();

    if !values.len().is_multiple_of(2) {
        return Err(GameplayError::malformed(
            &call.script,
            call.pc,
            "DefineHumanPlayerAmmoLimit expects key/limit pairs",
        ));
    }

    let mut reader = call.reader("HumanPlayerAmmoLimit", 0);
    let mut limits = Vec::with_capacity(values.len() / 2);

    for index in 0..(values.len() / 2) {
        let key_label = format!("limit[{index}].key");
        let limit_label = format!("limit[{index}].limit");
        let key = reader.resolved_int(&key_label)?;
        let limit = reader.int(&limit_label)?;

        limits.push(PlayerAmmoLimit { key, limit });
    }

    Ok(limits)
}
