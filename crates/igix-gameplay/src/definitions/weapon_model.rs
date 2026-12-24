//! Canonical weapon definition model and animation clip ids.

use crate::DataValue;
use crate::error::{GameplayError, GameplayErrorKind};

use super::types::TaskTypeRef;

/// Engine raw position units per metre used by detection-event ranges.
const ENGINE_RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Engine script constant for normal gunshot detection range (30 m).
const HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE_RAW: i32 = 0x1e000;

/// Engine script constant for silenced gunshot detection range (1 m).
const HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE_RAW: i32 = 0x1000;

/// Loaded knife fire-action clip durations in seconds for variants 1 through 3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponFireClipDurations {
    /// `FireAnim1` loaded HumanView clip duration in seconds.
    pub primary: f32,

    /// `FireAnim2` loaded HumanView clip duration in seconds.
    pub secondary: f32,

    /// `FireAnim3` loaded HumanView clip duration in seconds.
    pub tertiary: f32,
}

/// Primary, secondary and tertiary weapon fire animation clip ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponAnimationsFire {
    /// Primary firing animation clip id.
    pub fire_primary: i32,

    /// Secondary firing animation clip id.
    pub fire_secondary: i32,

    /// Tertiary firing animation clip id.
    pub fire_tertiary: i32,
}

/// Upper-body weapon animation clip ids for movement, firing and reloading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponAnimationsUpper {
    /// Upper-body standing animation id.
    pub upper_stand: i32,

    /// Upper-body walking animation id.
    pub upper_walk: i32,

    /// Upper-body crouched animation id.
    pub upper_crouch: i32,

    /// Upper-body crouch-run animation id.
    pub upper_crouch_run: i32,

    /// Upper-body run animation id.
    pub upper_run: i32,

    /// Upper-body firing animation id.
    pub upper_fire: i32,

    /// Upper-body reload animation id.
    pub upper_reload: i32,
}

/// Core weapon standing, moving and reload animation clip ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponAnimationsCore {
    /// Full-body standing clip id.
    pub stand: i32,

    /// Full-body movement clip id.
    pub moving: i32,

    /// Reload animation clip id.
    pub reload: i32,
}

/// Thirteen standard and upper-body animation clip ids attached to a weapon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponAnimations {
    /// Core weapon standing, moving and reload animation clip ids.
    pub core: WeaponAnimationsCore,

    /// Primary, secondary and tertiary weapon fire animation clip ids.
    pub fire: WeaponAnimationsFire,

    /// Upper-body weapon animation clip ids for movement, firing and reloading.
    pub upper: WeaponAnimationsUpper,
}

/// Recovered player action animation selection from `SetPlayerActionState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerActionAnimation {
    /// Standing, weapon switching or ready state (`StandAnim` + upper stand).
    Stand,

    /// Walking movement (`MoveAnim` + upper walk).
    Walk,

    /// Running movement (`MoveAnim` + upper run).
    Run,

    /// Stationary crouch (`StandAnim` + upper crouch).
    Crouch,

    /// Moving crouch (`StandAnim` + upper crouch-run).
    CrouchRun,

    /// Ordinary firing (`FireAnim1` + upper fire).
    Fire,

    /// Reload or weapon use (`ReloadAnim` + upper reload).
    Reload,

    /// Repeating action variant (`FireAnim1..3` + upper fire).
    Variant {
        /// Zero-based action variant index selecting primary/secondary/tertiary fire.
        index: u8,
    },
}

/// Resolved primary and upper-body clips for one player action animation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerAnimationClips {
    /// Weapon or first-person model track clip id when authored.
    pub weapon_clip: Option<i32>,

    /// Whether the weapon track repeats instead of holding at its end.
    pub weapon_clip_loops: bool,

    /// Upper-body or player-body secondary track clip id when authored.
    pub upper_body_clip: Option<i32>,
}

/// Converts one authored animation clip id into an optional valid clip.
fn valid_clip_id(clip_id: i32) -> Option<i32> {
    (clip_id >= 0).then_some(clip_id)
}

impl PlayerActionAnimation {
    /// Reports whether this action's full-body weapon clip loops in place.
    ///
    /// Recovered `SetPlayerActionState` uses looping playback for standing,
    /// moving and crouched locomotion states, and one-shot playback for fire,
    /// reload and repeating action variants.
    #[must_use]
    pub const fn loops_weapon_clip(self) -> bool {
        matches!(
            self,
            Self::Stand | Self::Walk | Self::Run | Self::Crouch | Self::CrouchRun
        )
    }
}

impl WeaponAnimations {
    /// Resolves authored clips for one recovered player action animation state.
    ///
    /// The state-to-field mapping comes from the recovered
    /// `SetPlayerActionState` switch: primary clips come from the
    /// `StandAnim`/`MoveAnim`/`FireAnim1..3`/`ReloadAnim` slots and secondary
    /// clips come from the seven `UpperBody*` slots.
    #[must_use]
    pub fn action_clips(&self, state: PlayerActionAnimation) -> PlayerAnimationClips {
        let (weapon_clip, upper_body_clip) = match state {
            PlayerActionAnimation::Stand => (self.core.stand, self.upper.upper_stand),
            PlayerActionAnimation::Walk => (self.core.moving, self.upper.upper_walk),
            PlayerActionAnimation::Run => (self.core.moving, self.upper.upper_run),
            PlayerActionAnimation::Crouch => (self.core.stand, self.upper.upper_crouch),
            PlayerActionAnimation::CrouchRun => (self.core.stand, self.upper.upper_crouch_run),
            PlayerActionAnimation::Fire => (self.fire.fire_primary, self.upper.upper_fire),
            PlayerActionAnimation::Reload => (self.core.reload, self.upper.upper_reload),
            PlayerActionAnimation::Variant { index: 0 } => {
                (self.fire.fire_primary, self.upper.upper_fire)
            }
            PlayerActionAnimation::Variant { index: 1 } => {
                (self.fire.fire_secondary, self.upper.upper_fire)
            }
            PlayerActionAnimation::Variant { index: _ } => {
                (self.fire.fire_tertiary, self.upper.upper_fire)
            }
        };

        PlayerAnimationClips {
            weapon_clip: valid_clip_id(weapon_clip),
            weapon_clip_loops: state.loops_weapon_clip(),
            upper_body_clip: valid_clip_id(upper_body_clip),
        }
    }

    /// Resolves the recovered M16A2 M203 alternate-fire body clip (`FireAnim2`).
    #[must_use]
    pub fn alternate_fire_clip(&self) -> Option<i32> {
        valid_clip_id(self.fire.fire_secondary)
    }
}

/// One named weapon configuration extra attached by a TagItem child task.
#[derive(Debug, Clone, PartialEq)]
pub enum WeaponExtra {
    /// Floating-point named parameter.
    Real {
        /// Tag parameter name.
        name: String,

        /// Floating-point tag value.
        value: f32,
    },

    /// Text named parameter.
    Text {
        /// Tag parameter name.
        name: String,

        /// String tag value.
        value: String,
    },

    /// Integer named parameter preserved from a TagItem child.
    Int {
        /// Tag parameter name.
        name: String,

        /// Integer tag value.
        value: i32,
    },
}

impl WeaponExtra {
    /// Returns the named tag key.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Real { name, .. } | Self::Text { name, .. } | Self::Int { name, .. } => name,
        }
    }
}

/// Loaded sight-widget mode from `Sight Display Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SightDisplayType {
    /// Draw no sight overlay.
    None,

    /// Draw the centered crosshair.
    Crosshair,
}

impl SightDisplayType {
    /// Converts one engine enum code into a validated sight display mode.
    #[must_use]
    pub const fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::None),
            1 => Some(Self::Crosshair),
            _ => None,
        }
    }
}

/// Loaded ammunition-widget mode from `Ammo Display Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmmoDisplayType {
    /// Draw no ammunition count.
    None,

    /// Draw a plain ammunition count.
    Normal,

    /// Draw the clip count with its progress indicator.
    Clip,

    /// Draw the barrel count with its bar indicator.
    Barrel,

    /// Draw the secondary shell count with its icon.
    Shell,

    /// Draw the alternate grenade count layout.
    Grenade,
}

impl AmmoDisplayType {
    /// Authored `AMMODISPLAYTYPE_*` values in numeric enum order.
    const MODES: [Self; 6] = [
        Self::None,
        Self::Normal,
        Self::Clip,
        Self::Barrel,
        Self::Shell,
        Self::Grenade,
    ];

    /// Converts an authored ammunition enum code without substituting a fallback.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        usize::try_from(code)
            .ok()
            .and_then(|index| Self::MODES.get(index).copied())
    }
}

/// Weapon id, script constant, naming, class and damage metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponIdentity {
    /// Numeric weapon id.
    pub weapon_id: i32,

    /// Script constant such as `WEAPON_ID_GLOCK`.
    pub script_constant: String,

    /// Display name token.
    pub name: String,

    /// Manufacturer credit string authored in the weapon script.
    ///
    /// Loaded presentation metadata; no recovered gameplay consumer reads it.
    pub manufacturer: String,

    /// Localized description token.
    ///
    /// Unused metadata: written at weapon record offset `+0x210` by
    /// `DefineWeaponTypeScript`; no recovered gameplay reader uses it and
    /// presentation UI is excluded.
    pub description: String,

    /// Weapon type enum code.
    pub weapon_type: i32,

    /// Loaded sight display mode.
    pub sight_display_type: SightDisplayType,

    /// Loaded ammunition display mode.
    pub ammo_display_type: AmmoDisplayType,

    /// Weapon mass in grams written at record offset `+0x004`.
    ///
    /// Unused metadata: no recovered runtime reader references weapon field
    /// `+0x004`; ballistics and projectile properties come from other fields.
    pub mass_grams: i32,

    /// Ammunition calibre key.
    pub calibre_id: i32,

    /// Per-hit damage factor.
    pub damage_factor: f32,

    /// Penetration power compared against surface material resistance.
    pub penetration_power: f32,
}

/// Weapon reload, muzzle, cadence, spread and view-kick ballistics.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponBallistics {
    /// Reload time script field in seconds.
    pub reload_time: f32,

    /// Projectile muzzle velocity.
    pub muzzle_velocity: f32,

    /// Bullets or shotgun pellets per round.
    pub bullets_per_round: i32,

    /// Firing cadence in rounds per minute.
    pub rounds_per_minute: i32,

    /// Magazine capacity.
    pub rounds_per_clip: i32,

    /// Upper bound on consecutive rounds before the burst is released.
    pub max_rounds_per_burst: i32,

    /// Minimum random spread in degrees.
    pub min_random_spread: f32,

    /// Maximum random spread in degrees.
    pub max_random_spread: f32,

    /// Fixed upward view recoil in degrees.
    pub fixed_view_change_x: f32,

    /// Fixed lateral view recoil in degrees.
    pub fixed_view_change_z: f32,

    /// Random upward view recoil in degrees.
    pub random_view_change_x: f32,

    /// Random lateral view recoil in degrees.
    pub random_view_change_z: f32,
}

/// Weapon models, sounds, range, user classes and presentation metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponPresentation {
    /// Script flavour token for the weapon type.
    ///
    /// Loaded presentation metadata with no recovered gameplay consumer.
    pub type_of_weapon: String,

    /// Effective range in metres.
    pub effective_range: f32,

    /// Script flavour token for weapon users.
    ///
    /// Loaded presentation metadata with no recovered gameplay consumer.
    pub weapon_users: String,

    /// Weapon length metadata written at record offset `+0x008`.
    ///
    /// Unused metadata: no recovered runtime reader references weapon field
    /// `+0x008`.
    pub weapon_length: i32,

    /// Barrel length metadata written at record offset `+0x00c`.
    ///
    /// Unused metadata: no recovered runtime reader references weapon field
    /// `+0x00c`.
    pub barrel_length: i32,

    /// Gun view-model resource stem.
    pub gun_model: String,

    /// Ejected casing model stem stored at record offset `+0x62c`.
    ///
    /// Blocked #293: the recovered player gunshot path (`UpdateGunHumanEventA`)
    /// checks the byte at `+0x62c` and passes the authored model name to
    /// `CreateGunCasingTask` only for player weapon slot 0. IGIX does not yet
    /// have a casing task/presentation, so no fixed model is substituted.
    pub casing_model: String,

    /// Looping/single fire sound definition name.
    pub fire_sound: String,

    /// Alternate single-shot or burst loop-end sound definition name.
    ///
    /// The recovered firing path randomly selects between `fire_sound` and
    /// this field for weapons below two rounds per burst, and uses this field
    /// as the loop-end sample for automatic weapons.
    pub fire_sound_loop_end: String,

    /// Whether the weapon can be selected with an empty magazine.
    pub selectable_when_empty: bool,

    /// Named TagItem extras applied from weapon configuration.
    pub extras: Vec<WeaponExtra>,

    /// Source seed script logical path.
    pub seed_script: String,
}

/// Final weapon script overrides and trailing fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeaponScripting {
    /// Final override script path when the record was configured.
    pub config_script: Option<String>,

    /// Raw flattened fields from the final source in declaration order.
    pub raw_fields: Vec<DataValue>,

    /// Trailing unconsumed raw callback arguments.
    pub trailing: Vec<DataValue>,
}

/// Canonical weapon record from seed and final configuration scripts.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponDefinition {
    /// Weapon id, script constant, naming, class and damage metadata.
    pub identity: WeaponIdentity,

    /// Weapon reload, muzzle, cadence, spread and view-kick ballistics.
    pub ballistics: WeaponBallistics,

    /// Weapon models, sounds, range, user classes and presentation metadata.
    pub presentation: WeaponPresentation,

    /// Thirteen animation clip ids.
    pub animations: WeaponAnimations,

    /// Raw AI detection event range value or symbol.
    pub ai_detection_event_range: DataValue,

    /// Projectile behavior task reference from the final configuration.
    pub projectile_task_type: TaskTypeRef,

    /// Weapon behavior task reference from the final configuration.
    pub weapon_task_type: TaskTypeRef,

    /// Final weapon script overrides and trailing fields.
    pub scripting: WeaponScripting,
}

impl WeaponDefinition {
    /// Resolves the authored AI detection-event range into metres.
    ///
    /// The weapon script stores either a `HUMANAI_DETECTIONEVENT_*_RANGE`
    /// symbol or its numeric raw-unit value. Unknown symbols, missing values
    /// and non-positive or non-finite ranges fail closed.
    pub fn ai_detection_event_range_metres(&self) -> Result<f64, GameplayError> {
        let raw = match &self.ai_detection_event_range {
            DataValue::Symbol { name }
                if name.eq_ignore_ascii_case("HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE") =>
            {
                f64::from(HUMANAI_DETECTIONEVENT_GUNSHOT_RANGE_RAW)
            }
            DataValue::Symbol { name }
                if name.eq_ignore_ascii_case("HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE") =>
            {
                f64::from(HUMANAI_DETECTIONEVENT_GUNSHOT_SILENCED_RANGE_RAW)
            }
            DataValue::Int { value } => f64::from(*value),
            DataValue::Float { value } => f64::from(*value),
            other => {
                let reason = match other {
                    DataValue::Symbol { name } => {
                        format!("unsupported AI Detection Event Range symbol '{name}'")
                    }
                    other => format!(
                        "invalid AI Detection Event Range value of kind {}",
                        other.kind_name()
                    ),
                };

                return Err(GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    self.identity.script_constant.as_str(),
                    reason,
                ));
            }
        };

        if !raw.is_finite() || raw <= 0.0 {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                self.identity.script_constant.as_str(),
                format!("AI Detection Event Range must be positive and finite, found {raw}"),
            ));
        }

        Ok(raw / ENGINE_RAW_UNITS_PER_METRE)
    }
}
