//! Typed static placement and player-spawn projections from Task_New calls.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{ColorRgb, ObjectPosition, OrientationAngles, TaskHeader, task_reader};

/// Typed `Building` static placement.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    /// Raw task index, id and script name for the defining Task_New call.
    pub header: TaskHeader,

    /// ObjectPos triple copied from the declared Position field.
    pub position: ObjectPosition,

    /// Real32x9 triple copied from the declared Orientation field.
    pub orientation: OrientationAngles,

    /// Model stem string copied from the declared Model field.
    pub model: String,
}

/// Typed `EditRigidObj` static prop placement.
#[derive(Debug, Clone, PartialEq)]
pub struct EditRigidObj {
    /// Task_New position identifiers for this rigid prop instance.
    pub header: TaskHeader,

    /// Raw world coordinates flattened from three ObjectPos values.
    pub position: ObjectPosition,

    /// Three raw Euler-angle values from the orientation field.
    pub orientation: OrientationAngles,

    /// In-game model stem referenced by the MTP package.
    pub model: String,

    /// Dirlight angular effect RGB values.
    pub dirlight_angular_effect: ColorRgb,

    /// Dirlight ambient effect RGB values.
    pub dirlight_ambient_effect: ColorRgb,
}

/// Typed `Door` placement and motion parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Door {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw start position triple.
    pub position_start: ObjectPosition,

    /// Script stop-X value read from the Position stop X field.
    pub stop_x: f32,

    /// Script stop-Y value read from the Position stop Y field.
    pub stop_y: f32,

    /// Script slider value read from the Position slider field.
    pub slider: f32,

    /// Raw three-angle orientation.
    pub orientation: OrientationAngles,

    /// Model stem string.
    pub model: String,

    /// Maximum opening angle value.
    pub max_angle: f32,

    /// Opening duration value.
    pub open_time: f32,

    /// Whether the door can be picked.
    pub pickable: bool,

    /// Script seconds required to pick the door lock.
    pub pick_lock_time: f32,

    /// Locked expression script string.
    pub locked_expression: String,

    /// Open-door expression script string.
    pub open_door_expression: String,

    /// Close-door expression script string.
    pub close_door_expression: String,

    /// Opening sound name.
    pub open_sound: String,

    /// Closing sound name.
    pub close_sound: String,

    /// Sliding sound name.
    pub move_sound: String,
}

/// Typed `HumanPlayer` spawn record used for camera origin anchoring.
#[derive(Debug, Clone, PartialEq)]
pub struct HumanPlayerSpawn {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw world spawn position.
    pub position: ObjectPosition,

    /// Raw spawn angle value.
    pub gamma: f32,

    /// Player model stem string.
    pub model: String,

    /// Script team identifier assigned to the player.
    pub team: i32,
}

/// Extracts one `Building` projection using its explicit schema order.
pub(crate) fn extract_building(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<Building, MissionError> {
    let mut reader = task_reader(call, "Building");

    Ok(Building {
        header,
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        model: reader.string("Model")?,
    })
}

/// Extracts one `EditRigidObj` projection using its explicit schema order.
pub(crate) fn extract_edit_rigid(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<EditRigidObj, MissionError> {
    let mut reader = task_reader(call, "EditRigidObj");

    Ok(EditRigidObj {
        header,
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        model: reader.string("Model")?,
        dirlight_angular_effect: reader.color("Dirlight Angular Effect")?,
        dirlight_ambient_effect: reader.color("Dirlight Ambient Effect")?,
    })
}

/// Extracts one `Door` projection using its explicit schema order.
pub(crate) fn extract_door(call: &RecordedCall, header: TaskHeader) -> Result<Door, MissionError> {
    let mut reader = task_reader(call, "Door");

    Ok(Door {
        header,
        position_start: reader.position("Position start")?,
        stop_x: reader.float("Position stop X")?,
        stop_y: reader.float("Position stop Y")?,
        slider: reader.float("Position slider")?,
        orientation: reader.orientation("Orientation")?,
        model: reader.string("Model")?,
        max_angle: reader.float("Max angle")?,
        open_time: reader.float("Open time")?,
        pickable: reader.bool("Pickable")?,
        pick_lock_time: reader.float("Pick lock time (s)")?,
        locked_expression: reader.string("Locked expression")?,
        open_door_expression: reader.string("Open door expression")?,
        close_door_expression: reader.string("Close door expression")?,
        open_sound: reader.string("Open sound")?,
        close_sound: reader.string("Close sound")?,
        move_sound: reader.string("Move sound")?,
    })
}

/// Extracts the `HumanPlayer` spawn projection using its explicit schema order.
pub(crate) fn extract_human_player(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<HumanPlayerSpawn, MissionError> {
    let mut reader = task_reader(call, "HumanPlayer");

    Ok(HumanPlayerSpawn {
        header,
        position: reader.position("Position")?,
        gamma: reader.float("Gamma")?,
        model: reader.string("Model")?,
        team: reader.int("Team")?,
    })
}
