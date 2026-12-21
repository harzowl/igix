//! Typed static model-object and spline task projections.

mod models;
mod motion;
mod placement;

use igix_mission_derive::TaskExtractor;

use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

pub use models::{CharacterRig, StaticModelKind, StaticModelRecord, TrainRecord};
pub use motion::{
    MotionAxes, RotatingObjectMotion, StaticModelMotion, TurretMotion, VehicleMotion,
};

/// Typed `Fence` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Fence], store = fences)]
pub struct FenceRecord {
    /// Raw task metadata for `FenceRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `FenceRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw rotation angle around the vertical axis for `FenceRecord`.
    #[task(field = "Gamma")]
    pub gamma: f32,

    /// Fence model stem for `FenceRecord`.
    #[task(field = "Model", ty = String16)]
    pub model: String,
}

/// Typed linear `Wire` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Wire], store = wires)]
pub struct WireRecord {
    /// Raw task metadata for `WireRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// First raw endpoint for `WireRecord`.
    #[task(field = "Start position")]
    pub start: ObjectPosition,

    /// Second raw endpoint for `WireRecord`.
    #[task(field = "Stop position")]
    pub stop: ObjectPosition,

    /// Wire model stem for `WireRecord`.
    #[task(field = "Model", ty = String16)]
    pub model: String,
}

/// Typed `Switch` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Switch], store = switches)]
pub struct SwitchRecord {
    /// Raw task metadata for `SwitchRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `SwitchRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw placement orientation angles for `SwitchRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Script expression controlling the switch state for `SwitchRecord`.
    #[task(field = "On", ty = VarString)]
    pub on_expression: String,

    /// Whether the initial switch state is on for `SwitchRecord`.
    #[task(field = "Initial on")]
    pub initial_on: bool,

    /// Model for the unpressed on state for `SwitchRecord`.
    #[task(field = "On model", ty = String16)]
    pub on_model: String,

    /// Model swapped in while the switch is on and pressed for `SwitchRecord`.
    #[task(field = "On pressed model", ty = String16)]
    pub on_pressed_model: String,

    /// Model shown while the switch is off and released for `SwitchRecord`.
    #[task(field = "Off model", ty = String16)]
    pub off_model: String,

    /// Model swapped in while the switch is off and pressed for `SwitchRecord`.
    #[task(field = "Off pressed model", ty = String16)]
    pub off_pressed_model: String,

    /// Model swapped in after the switch is destroyed for `SwitchRecord`.
    #[task(field = "Destroyed model", ty = String16)]
    pub destroyed_model: String,

    /// Whether the switch can be destroyed for `SwitchRecord`.
    #[task(field = "Destructable")]
    pub destructable: bool,
}

impl SwitchRecord {
    /// Returns the model stem selected by the initial switch state.
    #[must_use]
    pub fn initial_model(&self) -> &str {
        let preferred = if self.initial_on {
            &self.on_model
        } else {
            &self.off_model
        };

        if preferred.is_empty() {
            if self.initial_on {
                &self.off_model
            } else {
                &self.on_model
            }
        } else {
            preferred
        }
    }
}

/// Typed `Terminal` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Terminal], store = terminals)]
pub struct TerminalRecord {
    /// Raw task metadata for `TerminalRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `TerminalRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw placement orientation angles for `TerminalRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Initial terminal model stem for `TerminalRecord`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Destroyed terminal model stem for `TerminalRecord`.
    #[task(field = "Destroyed model", ty = String16)]
    pub destroyed_model: String,
}

/// Typed `ExplodeObject` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [ExplodeObject], store = explode_objects)]
pub struct ExplodeObjectRecord {
    /// Raw task metadata for `ExplodeObjectRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `ExplodeObjectRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw placement orientation angles for `ExplodeObjectRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Initial object model stem for `ExplodeObjectRecord`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Destroyed object model stem for `ExplodeObjectRecord`.
    #[task(field = "Destroyed model", ty = String16)]
    pub destroyed_model: String,
}

/// Typed `SCamera` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SecurityCamera], store = security_cameras)]
pub struct SecurityCameraRecord {
    /// Raw task metadata for `SecurityCameraRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw anchor position of the camera holder for `SecurityCameraRecord`.
    #[task(field = "Holder Position")]
    pub holder_position: ObjectPosition,

    /// Raw holder gamma angle for `SecurityCameraRecord`.
    #[task(field = "Holder Gamma")]
    pub holder_gamma: f32,

    /// Holder model stem for `SecurityCameraRecord`.
    #[task(field = "Holder Model", ty = String16)]
    pub holder_model: String,

    /// Raw camera alpha angle for `SecurityCameraRecord`.
    #[task(field = "Camera Alpha")]
    pub camera_alpha: f32,

    /// Raw camera gamma angle for `SecurityCameraRecord`.
    #[task(field = "Camera Gamma")]
    pub camera_gamma: f32,

    /// Camera model stem for `SecurityCameraRecord`.
    #[task(field = "Camera Model", ty = String16)]
    pub camera_model: String,
}

/// Typed `SplineObj` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SplineObj], store = spline_objects)]
pub struct SplineObjRecord {
    /// Raw task metadata for `SplineObjRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Whether segments use linear interpolation for `SplineObjRecord`.
    #[task(field = "Linear Segments")]
    pub linear_segments: bool,

    /// Whether editor waypoint markers are displayed for `SplineObjRecord`.
    #[task(field = "Display waypoints")]
    pub display_waypoints: bool,

    /// Whether waypoint transforms snap to the path for `SplineObjRecord`.
    #[task(field = "Snap Length")]
    pub snap_length: bool,

    /// Whether waypoint orientation follows the path automatically for `SplineObjRecord`.
    #[task(field = "Automatic Orientation")]
    pub automatic_orientation: bool,

    /// Requested matrices per segment for `SplineObjRecord`.
    #[task(field = "Number of Matrices / Segment")]
    pub matrices_per_segment: i32,

    /// Collision LOD selector stored by the spline owner task for `SplineObjRecord`.
    #[task(field = "Collision LOD")]
    pub collision_lod: i32,

    /// Owner position anchor for `SplineObjRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Owner gamma angle for `SplineObjRecord`.
    #[task(field = "Gamma Orientation")]
    pub gamma: f32,
}

/// Typed `SplineObjWaypoint` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SplineObjWaypoint], store = spline_waypoints)]
pub struct SplineObjWaypointRecord {
    /// Raw task metadata for `SplineObjWaypointRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw waypoint orientation angles for `SplineObjWaypointRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Raw waypoint position for `SplineObjWaypointRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Optional waypoint marker model stem for `SplineObjWaypointRecord`.
    #[task(field = "Waypoint Model", ty = String16)]
    pub waypoint_model: String,

    /// Segment model stem ending at this waypoint for `SplineObjWaypointRecord`.
    #[task(field = "Segment Model", ty = String16)]
    pub segment_model: String,

    /// Requested segment sample count for `SplineObjWaypointRecord`.
    #[task(field = "NumAreas")]
    pub sample_count: i32,

    /// Whether segment endpoints align to the path for `SplineObjWaypointRecord`.
    #[task(field = "Align")]
    pub align: bool,

    /// Whether segment direction is flipped for `SplineObjWaypointRecord`.
    #[task(field = "Flip")]
    pub flip: bool,

    /// Whether orientation follows the path automatically for `SplineObjWaypointRecord`.
    #[task(field = "Automatic Orientation")]
    pub automatic_orientation: bool,
}
