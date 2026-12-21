//! Typed static placement and player-spawn projections from Task_New calls.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader};

/// Typed `Building` static placement.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Building], store = buildings)]
pub struct Building {
    /// Raw task index, id and script name for the defining Task_New call for `Building`.
    #[task(header)]
    pub header: TaskHeader,

    /// ObjectPos triple copied from the declared Position field for `Building`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Real32x9 triple copied from the declared Orientation field for `Building`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Model stem string copied from the declared Model field for `Building`.
    #[task(field = "Model", ty = String16)]
    pub model: String,
}

/// Typed `EditRigidObj` static prop placement.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [EditRigidObj], store = rigid_objects)]
pub struct EditRigidObj {
    /// Task_New position identifiers for this rigid prop instance for `EditRigidObj`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw world coordinates flattened from three ObjectPos values for `EditRigidObj`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Three raw Euler-angle values from the orientation field for `EditRigidObj`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// In-game model stem referenced by the MTP package for `EditRigidObj`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Dirlight angular effect RGB values for `EditRigidObj`.
    #[task(field = "Dirlight Angular Effect")]
    pub dirlight_angular_effect: ColorRgb,

    /// Dirlight ambient effect RGB values for `EditRigidObj`.
    #[task(field = "Dirlight Ambient Effect")]
    pub dirlight_ambient_effect: ColorRgb,
}

/// Typed `Door` placement and motion parameters.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Door], store = doors)]
pub struct Door {
    /// Raw task index, id and script name for `Door`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw start position triple for `Door`.
    #[task(field = "Position start")]
    pub position_start: ObjectPosition,

    /// Script stop-X value read from the Position stop X field for `Door`.
    #[task(field = "Position stop X")]
    pub stop_x: f32,

    /// Script stop-Y value read from the Position stop Y field for `Door`.
    #[task(field = "Position stop Y")]
    pub stop_y: f32,

    /// Script slider value read from the Position slider field for `Door`.
    #[task(field = "Position slider")]
    pub slider: f32,

    /// Raw three-angle orientation for `Door`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Model stem string for `Door`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Maximum opening angle value for `Door`.
    #[task(field = "Max angle")]
    pub max_angle: f32,

    /// Opening duration value for `Door`.
    #[task(field = "Open time")]
    pub open_time: f32,

    /// Whether the door can be picked for `Door`.
    #[task(field = "Pickable")]
    pub pickable: bool,

    /// Script seconds required to pick the door lock for `Door`.
    #[task(field = "Pick lock time (s)")]
    pub pick_lock_time: f32,

    /// Locked expression script string for `Door`.
    #[task(field = "Locked expression", ty = VarString)]
    pub locked_expression: String,

    /// Open-door expression script string for `Door`.
    #[task(field = "Open door expression", ty = VarString)]
    pub open_door_expression: String,

    /// Close-door expression script string for `Door`.
    #[task(field = "Close door expression", ty = VarString)]
    pub close_door_expression: String,

    /// Opening sound name for `Door`.
    #[task(field = "Open sound", ty = String16)]
    pub open_sound: String,

    /// Closing sound name for `Door`.
    #[task(field = "Close sound", ty = String16)]
    pub close_sound: String,

    /// Sliding sound name for `Door`.
    #[task(field = "Move sound", ty = String16)]
    pub move_sound: String,
}

/// Typed `HumanPlayer` spawn record used for camera origin anchoring.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [HumanPlayer], store = human_players)]
pub struct HumanPlayerSpawn {
    /// Raw task index, id and script name for `HumanPlayerSpawn`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw world spawn position for `HumanPlayerSpawn`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw spawn angle value for `HumanPlayerSpawn`.
    #[task(field = "Gamma", ty = Angle)]
    pub gamma: f32,

    /// Player model stem string for `HumanPlayerSpawn`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Script team identifier assigned to the player for `HumanPlayerSpawn`.
    #[task(field = "Team")]
    pub team: i32,
}
