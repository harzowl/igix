//! Remappable viewer input bindings owned by the settings schema.

use repo_tools::config::SettingsSchema;

/// Remappable viewer input bindings owned by IGIX.
///
/// Each action accepts a comma-separated list of key or mouse tokens.
/// `"profile"` inherits the loaded `GOInRemap` binding for that action, and
/// `"none"` or an empty value unbinds it.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Inputs {
    /// Forward gameplay and free-fly movement.
    #[config(default = "W".to_string(), default_text = "W")]
    pub move_up: String,

    /// Backward gameplay and free-fly movement.
    #[config(default = "S".to_string(), default_text = "S")]
    pub move_down: String,

    /// Left gameplay and free-fly strafing.
    #[config(default = "A".to_string(), default_text = "A")]
    pub move_left: String,

    /// Right gameplay and free-fly strafing.
    #[config(default = "D".to_string(), default_text = "D")]
    pub move_right: String,

    /// Jump or free-fly ascent.
    #[config(default = "Space".to_string(), default_text = "Space")]
    pub jump: String,

    /// Crouch or free-fly descent.
    #[config(default = "LeftCtrl,C".to_string(), default_text = "LeftCtrl,C")]
    pub crouch: String,

    /// Interaction with the world.
    #[config(default = "E".to_string(), default_text = "E")]
    pub interact: String,

    /// Primary weapon fire.
    #[config(default = "MouseLeft".to_string(), default_text = "MouseLeft")]
    pub fire: String,

    /// Weapon reload.
    #[config(default = "R".to_string(), default_text = "R")]
    pub reload: String,

    /// Selects the next owned weapon.
    #[config(default = "Tab".to_string(), default_text = "Tab")]
    pub next_weapon: String,

    /// Selects the previous owned weapon.
    #[config(default = "O".to_string(), default_text = "O")]
    pub prev_weapon: String,

    /// Weapon category input bindings.
    #[config(section)]
    pub weapon_categories: WeaponCategories,
}

/// Weapon category input bindings owned by IGIX.
///
/// Each field accepts a comma-separated list of key or mouse tokens. `"profile"`
/// inherits the loaded `GOInRemap` binding for that category, and `"none"` or an
/// empty value unbinds it.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct WeaponCategories {
    /// Selects weapon category one.
    #[config(default = "1".to_string(), default_text = "1")]
    pub slot_1: String,

    /// Selects weapon category two.
    #[config(default = "2".to_string(), default_text = "2")]
    pub slot_2: String,

    /// Selects weapon category three.
    #[config(default = "3".to_string(), default_text = "3")]
    pub slot_3: String,

    /// Selects weapon category four.
    #[config(default = "4".to_string(), default_text = "4")]
    pub slot_4: String,

    /// Selects weapon category five.
    #[config(default = "5".to_string(), default_text = "5")]
    pub slot_5: String,

    /// Selects weapon category six.
    #[config(default = "6".to_string(), default_text = "6")]
    pub slot_6: String,

    /// Selects weapon category seven.
    #[config(default = "7".to_string(), default_text = "7")]
    pub slot_7: String,

    /// Selects weapon category eight.
    #[config(default = "8".to_string(), default_text = "8")]
    pub slot_8: String,

    /// Selects weapon category nine.
    #[config(default = "9".to_string(), default_text = "9")]
    pub slot_9: String,
}
