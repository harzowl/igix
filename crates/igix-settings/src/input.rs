//! Remappable viewer input bindings owned by the settings schema.

use repo_tools::config::SettingsSchema;

use crate::BindingList;

/// Remappable viewer input bindings owned by IGIX.
///
/// Each action accepts either one string or a list of key or mouse tokens, so
/// `crouch = "LeftCtrl,C"` and `crouch = ["LeftCtrl", "C"]` are equivalent.
/// `"profile"` inherits the loaded `GOInRemap` binding for that action, and
/// `"none"` or an empty list unbinds it. One key or mouse token can bind only
/// one action; conflicts fail before window launch.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct Inputs {
    /// Forward gameplay and free-fly movement.
    #[config(default = BindingList::from_tokens(["W"]), default_text = "W")]
    pub move_up: BindingList,

    /// Backward gameplay and free-fly movement.
    #[config(default = BindingList::from_tokens(["S"]), default_text = "S")]
    pub move_down: BindingList,

    /// Left gameplay and free-fly strafing.
    #[config(default = BindingList::from_tokens(["A"]), default_text = "A")]
    pub move_left: BindingList,

    /// Right gameplay and free-fly strafing.
    #[config(default = BindingList::from_tokens(["D"]), default_text = "D")]
    pub move_right: BindingList,

    /// Jump or free-fly ascent.
    #[config(default = BindingList::from_tokens(["Space"]), default_text = "Space")]
    pub jump: BindingList,

    /// Crouch or free-fly descent.
    #[config(
        default = BindingList::from_tokens(["LeftCtrl", "C"]),
        default_text = "[\"LeftCtrl\", \"C\"]"
    )]
    pub crouch: BindingList,

    /// Interaction with the world.
    #[config(default = BindingList::from_tokens(["E"]), default_text = "E")]
    pub interact: BindingList,

    /// Primary weapon fire.
    #[config(default = BindingList::from_tokens(["MouseLeft"]), default_text = "MouseLeft")]
    pub fire: BindingList,

    /// Weapon reload.
    #[config(default = BindingList::from_tokens(["R"]), default_text = "R")]
    pub reload: BindingList,

    /// Selects the next owned weapon.
    #[config(default = BindingList::from_tokens(["Tab"]), default_text = "Tab")]
    pub next_weapon: BindingList,

    /// Selects the previous owned weapon.
    #[config(default = BindingList::from_tokens(["O"]), default_text = "O")]
    pub prev_weapon: BindingList,

    /// Weapon category input bindings.
    ///
    /// One key or mouse token can bind only one action; conflicts with other
    /// input bindings fail before window launch.
    #[config(section)]
    pub weapon_categories: WeaponCategories,
}

/// Weapon category input bindings owned by IGIX.
///
/// Each field accepts either one string or a list of key or mouse tokens.
/// `"profile"` inherits the loaded `GOInRemap` binding for that category, and
/// `"none"` or an empty list unbinds it. One key or mouse token can bind only
/// one action; conflicts with other input bindings fail before window launch.
#[derive(Debug, Clone, PartialEq, SettingsSchema)]
pub struct WeaponCategories {
    /// Selects weapon category one.
    #[config(default = BindingList::from_tokens(["1"]), default_text = "1")]
    pub slot_1: BindingList,

    /// Selects weapon category two.
    #[config(default = BindingList::from_tokens(["2"]), default_text = "2")]
    pub slot_2: BindingList,

    /// Selects weapon category three.
    #[config(default = BindingList::from_tokens(["3"]), default_text = "3")]
    pub slot_3: BindingList,

    /// Selects weapon category four.
    #[config(default = BindingList::from_tokens(["4"]), default_text = "4")]
    pub slot_4: BindingList,

    /// Selects weapon category five.
    #[config(default = BindingList::from_tokens(["5"]), default_text = "5")]
    pub slot_5: BindingList,

    /// Selects weapon category six.
    #[config(default = BindingList::from_tokens(["6"]), default_text = "6")]
    pub slot_6: BindingList,

    /// Selects weapon category seven.
    #[config(default = BindingList::from_tokens(["7"]), default_text = "7")]
    pub slot_7: BindingList,

    /// Selects weapon category eight.
    #[config(default = BindingList::from_tokens(["8"]), default_text = "8")]
    pub slot_8: BindingList,

    /// Selects weapon category nine.
    #[config(default = BindingList::from_tokens(["9"]), default_text = "9")]
    pub slot_9: BindingList,
}
