//! Canonical weapon definition model and animation clip ids.

use crate::DataValue;

use super::types::TaskTypeRef;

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
    pub manufacturer: String,

    /// Localized description token.
    pub description: String,

    /// Weapon type enum code.
    pub weapon_type: i32,

    /// Loaded sight display mode.
    pub sight_display_type: SightDisplayType,

    /// Loaded ammunition display mode.
    pub ammo_display_type: AmmoDisplayType,

    /// Weapon mass in grams.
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
    pub type_of_weapon: String,

    /// Effective range in metres.
    pub effective_range: f32,

    /// Script flavour token for weapon users.
    pub weapon_users: String,

    /// Weapon length metadata field.
    pub weapon_length: i32,

    /// Barrel length metadata field.
    pub barrel_length: i32,

    /// Gun view-model resource stem.
    pub gun_model: String,

    /// Ejected casing model stem.
    pub casing_model: String,

    /// Looping/single fire sound definition name.
    pub fire_sound: String,

    /// Fire loop-end sound definition name.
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
