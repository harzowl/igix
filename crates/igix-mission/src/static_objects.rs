//! Typed static model-object and spline task projections.

mod explodable;
mod models;
mod models_tasks;
mod motion;
mod motion_types;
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
    #[task(field = "Gamma", ty = Angle)]
    pub gamma: f32,

    /// Fence model stem for `FenceRecord`.
    #[task(field = "Model", ty = String16)]
    pub model: String,

    /// Electric fence expression for `FenceRecord`.
    #[task(field = "Electric Expression", ty = VarString)]
    pub electric_expression: String,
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

    /// Damage scale field for `TerminalRecord`.
    #[task(field = "Damage scale", ty = Real32, skip)]
    _damage_scale: (),

    /// Explosion radius field for `TerminalRecord`.
    #[task(field = "Explosion radius", ty = Real32, skip)]
    _explosion_radius: (),

    /// Explosion falloff radius field for `TerminalRecord`.
    #[task(field = "Explosion falloff radius", ty = Real32, skip)]
    _explosion_falloff_radius: (),

    /// Explosion damage scale field for `TerminalRecord`.
    #[task(field = "Explosion damage scale", ty = Real32, skip)]
    _explosion_damage_scale: (),

    /// Explosion delay field for `TerminalRecord`.
    #[task(field = "Explosion delay", ty = Real32, skip)]
    _explosion_delay: (),

    /// Explosion fragments field for `TerminalRecord`.
    #[task(field = "Explosion fragments", ty = Int32, skip)]
    _explosion_fragments: (),

    /// Explosion fireballs field for `TerminalRecord`.
    #[task(field = "Explosion fireballs", ty = Int32, skip)]
    _explosion_fireballs: (),

    /// Explosion expression field for `TerminalRecord`.
    #[task(field = "Explosion expression", ty = VarString, skip)]
    _explosion_expression: (),

    /// Explosion sound field for `TerminalRecord`.
    #[task(field = "Explosion sound", ty = String16, skip)]
    _explosion_sound: (),

    /// On-expression field for `TerminalRecord`.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),

    /// Hack-time field for `TerminalRecord`.
    #[task(field = "Hack Time (s)", ty = Real32, skip)]
    _hack_time: (),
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

    /// Damage scale authored for the explodable object.
    #[task(field = "Damage scale")]
    pub damage_scale: f32,

    /// Explosion radius in metres.
    #[task(field = "Explosion radius")]
    pub explosion_radius: f32,

    /// Explosion falloff radius in metres.
    #[task(field = "Explosion falloff radius")]
    pub explosion_falloff_radius: f32,

    /// Explosion damage multiplier applied to blast damage.
    #[task(field = "Explosion damage scale")]
    pub explosion_damage_scale: f32,

    /// Explosion delay in seconds.
    #[task(field = "Explosion delay")]
    pub explosion_delay: f32,

    /// Explosion fragment count.
    #[task(field = "Explosion fragments")]
    pub explosion_fragments: i32,

    /// Explosion fireball count.
    #[task(field = "Explosion fireballs")]
    pub explosion_fireballs: i32,

    /// Script expression triggering the explosion.
    #[task(field = "Explosion expression", ty = VarString)]
    pub explosion_expression: String,

    /// Explosion sound definition/sample name.
    #[task(field = "Explosion sound", ty = String16)]
    pub explosion_sound: String,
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
    #[task(field = "Holder Gamma", ty = Angle)]
    pub holder_gamma: f32,

    /// Holder model stem for `SecurityCameraRecord`.
    #[task(field = "Holder Model", ty = String16)]
    pub holder_model: String,

    /// Raw camera alpha angle for `SecurityCameraRecord`.
    #[task(field = "Camera Alpha", ty = Angle)]
    pub camera_alpha: f32,

    /// Raw camera gamma angle for `SecurityCameraRecord`.
    #[task(field = "Camera Gamma", ty = Angle)]
    pub camera_gamma: f32,

    /// Camera model stem for `SecurityCameraRecord`.
    #[task(field = "Camera Model", ty = String16)]
    pub camera_model: String,

    /// Camera destroyed model stem for `SecurityCameraRecord`.
    #[task(field = "Camera Destroyed Model", ty = String16, skip)]
    _camera_destroyed_model: (),

    /// Right rotation limit for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Right (d)", ty = Int16, skip)]
    _rotate_right: (),

    /// Left rotation limit for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Left (d)", ty = Int16, skip)]
    _rotate_left: (),

    /// Rotation speed for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Speed (d/s)", ty = Int16, skip)]
    _rotate_speed: (),

    /// Gamma delay in seconds for `SecurityCameraRecord`.
    #[task(field = "Gamma Delay (s)", ty = Real32, skip)]
    _gamma_delay: (),

    /// View-cone alpha for `SecurityCameraRecord`.
    #[task(field = "Viewcone Alpha (d)", ty = Int16, skip)]
    _viewcone_alpha: (),

    /// View-cone gamma for `SecurityCameraRecord`.
    #[task(field = "Viewcone Gamma (d)", ty = Int16, skip)]
    _viewcone_gamma: (),

    /// View-cone length in metres for `SecurityCameraRecord`.
    #[task(field = "Viewcone length (m)", ty = Real32, skip)]
    _viewcone_length: (),

    /// On-expression field for `SecurityCameraRecord`.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),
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
    #[task(field = "Position", ty = Real32x3)]
    pub position: ObjectPosition,

    /// Owner gamma angle for `SplineObjRecord`.
    #[task(field = "Gamma Orientation", ty = Angle)]
    pub gamma: f32,

    /// Dirlight angular effect colour for `SplineObjRecord`.
    #[task(field = "Dirlight Angular Effect")]
    pub dirlight_angular_effect: crate::ColorRgb,

    /// Dirlight ambient effect colour for `SplineObjRecord`.
    #[task(field = "Dirlight Ambient Effect")]
    pub dirlight_ambient_effect: crate::ColorRgb,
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
