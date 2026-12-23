//! Typed static model-object and spline task projections.

pub(crate) mod explodable;
pub(crate) mod models;
pub(crate) mod models_tasks;
pub(crate) mod motion;
pub(crate) mod motion_types;
pub(crate) mod placement;

use igix_mission_derive::TaskExtractor;

use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

mod fence_wire;

pub use fence_wire::{FenceRecord, WireRecord};
pub use models::{CharacterRig, StaticModelKind, StaticModelRecord, TrainParameters, TrainRecord};
pub use motion::{
    MotionAxes, RotatingObjectMotion, StaticModelMotion, TurretMotion, VehicleMotion,
};
pub use motion_types::{TbaActivation, VehicleOptions};

/// Typed `Switch` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Switch], store = static_objects::switches)]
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
    #[task(field = "On model", ty = StringShort)]
    pub on_model: String,

    /// Model swapped in while the switch is on and pressed for `SwitchRecord`.
    #[task(field = "On pressed model", ty = StringShort)]
    pub on_pressed_model: String,

    /// Model shown while the switch is off and released for `SwitchRecord`.
    #[task(field = "Off model", ty = StringShort)]
    pub off_model: String,

    /// Model swapped in while the switch is off and pressed for `SwitchRecord`.
    #[task(field = "Off pressed model", ty = StringShort)]
    pub off_pressed_model: String,

    /// Model swapped in after the switch is destroyed for `SwitchRecord`.
    #[task(field = "Destroyed model", ty = StringShort)]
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

/// Terminal model, destruction and explosion configuration fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct TerminalBody {
    /// Initial terminal model stem for `TerminalRecord`.
    #[task(field = "Model", ty = StringShort)]
    pub model: String,

    /// Destroyed terminal model stem for `TerminalRecord`.
    #[task(field = "Destroyed model", ty = StringShort)]
    pub destroyed_model: String,

    /// Damage scale field for `TerminalRecord`.
    #[task(field = "Damage scale", ty = RealSingle, skip)]
    _damage_scale: (),

    /// Explosion radius field for `TerminalRecord`.
    #[task(field = "Explosion radius", ty = RealSingle, skip)]
    _explosion_radius: (),

    /// Explosion falloff radius field for `TerminalRecord`.
    #[task(field = "Explosion falloff radius", ty = RealSingle, skip)]
    _explosion_falloff_radius: (),

    /// Explosion damage scale field for `TerminalRecord`.
    #[task(field = "Explosion damage scale", ty = RealSingle, skip)]
    _explosion_damage_scale: (),

    /// Explosion delay field for `TerminalRecord`.
    #[task(field = "Explosion delay", ty = RealSingle, skip)]
    _explosion_delay: (),

    /// Explosion fragments field for `TerminalRecord`.
    #[task(field = "Explosion fragments", ty = IntWord, skip)]
    _explosion_fragments: (),

    /// Explosion fireballs field for `TerminalRecord`.
    #[task(field = "Explosion fireballs", ty = IntWord, skip)]
    _explosion_fireballs: (),

    /// Explosion expression field for `TerminalRecord`.
    #[task(field = "Explosion expression", ty = VarString, skip)]
    _explosion_expression: (),

    /// Explosion sound field for `TerminalRecord`.
    #[task(field = "Explosion sound", ty = StringShort, skip)]
    _explosion_sound: (),

    /// On-expression field for `TerminalRecord`.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),
}

/// Terminal hack timing field.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct TerminalHack {
    /// Hack-time field for `TerminalRecord`.
    #[task(field = "Hack Time (s)", ty = RealSingle, skip)]
    _hack_time: (),
}

/// Typed `Terminal` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Terminal], store = static_objects::terminals)]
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

    /// Terminal model, destruction and explosion configuration fields.
    #[task(component)]
    pub body: TerminalBody,

    /// Terminal hack timing field.
    #[task(component)]
    hack: TerminalHack,
}

/// Explodable object model, destruction and blast configuration fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct ExplodeObjectConfig {
    /// Initial object model stem for `ExplodeObjectRecord`.
    #[task(field = "Model", ty = StringShort)]
    pub model: String,

    /// Destroyed object model stem for `ExplodeObjectRecord`.
    #[task(field = "Destroyed model", ty = StringShort)]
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
    #[task(field = "Explosion sound", ty = StringShort)]
    pub explosion_sound: String,
}

/// Typed `ExplodeObject` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [ExplodeObject], store = static_objects::explode_objects)]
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

    /// Explodable object model, destruction and blast configuration fields.
    #[task(component)]
    pub destruction: ExplodeObjectConfig,
}

/// Security camera holder, model, rotation and view-cone authored fields.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct SecurityCameraBody {
    /// Raw holder gamma angle for `SecurityCameraRecord`.
    #[task(field = "Holder Gamma", ty = Angle)]
    pub holder_gamma: f32,

    /// Holder model stem for `SecurityCameraRecord`.
    #[task(field = "Holder Model", ty = StringShort)]
    pub holder_model: String,

    /// Raw camera alpha angle for `SecurityCameraRecord`.
    #[task(field = "Camera Alpha", ty = Angle)]
    pub camera_alpha: f32,

    /// Raw camera gamma angle for `SecurityCameraRecord`.
    #[task(field = "Camera Gamma", ty = Angle)]
    pub camera_gamma: f32,

    /// Camera model stem for `SecurityCameraRecord`.
    #[task(field = "Camera Model", ty = StringShort)]
    pub camera_model: String,

    /// Camera destroyed model stem for `SecurityCameraRecord`.
    #[task(field = "Camera Destroyed Model", ty = StringShort)]
    pub camera_destroyed_model: String,

    /// Right rotation limit for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Right (d)", ty = IntHalfword, skip)]
    _rotate_right: (),

    /// Left rotation limit for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Left (d)", ty = IntHalfword, skip)]
    _rotate_left: (),

    /// Rotation speed for `SecurityCameraRecord`.
    #[task(field = "Rotate Gamma Speed (d/s)", ty = IntHalfword, skip)]
    _rotate_speed: (),

    /// Gamma delay in seconds for `SecurityCameraRecord`.
    #[task(field = "Gamma Delay (s)", ty = RealSingle, skip)]
    _gamma_delay: (),

    /// View-cone alpha for `SecurityCameraRecord`.
    #[task(field = "Viewcone Alpha (d)", ty = IntHalfword, skip)]
    _viewcone_alpha: (),

    /// View-cone gamma for `SecurityCameraRecord`.
    #[task(field = "Viewcone Gamma (d)", ty = IntHalfword, skip)]
    _viewcone_gamma: (),
}

/// Security camera view-cone length and expression field.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct SecurityCameraViewcone {
    /// View-cone length in metres for `SecurityCameraRecord`.
    #[task(field = "Viewcone length (m)", ty = RealSingle, skip)]
    _viewcone_length: (),

    /// On-expression field for `SecurityCameraRecord`.
    #[task(field = "On Expression", ty = VarString, skip)]
    _on_expression: (),
}

/// Typed `SCamera` static task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SecurityCamera], store = effects::security_cameras)]
pub struct SecurityCameraRecord {
    /// Raw task metadata for `SecurityCameraRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw anchor position of the camera holder for `SecurityCameraRecord`.
    #[task(field = "Holder Position")]
    pub holder_position: ObjectPosition,

    /// Security camera holder, model, rotation and view-cone authored fields.
    #[task(component)]
    pub camera_body: SecurityCameraBody,

    /// Security camera view-cone length and expression field.
    #[task(component)]
    viewcone: SecurityCameraViewcone,
}

/// Typed `SplineObj` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SplineObj], store = effects::spline_objects)]
pub struct SplineObjRecord {
    /// Raw task metadata for `SplineObjRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Whether segments use linear interpolation for `SplineObjRecord`.
    #[task(field = "Linear Segments")]
    pub linear_segments: bool,

    /// Whether editor waypoint markers are displayed for `SplineObjRecord`.
    ///
    /// Unused metadata: recovered `SplineObjWaypointParameterHandler` gates
    /// attaching the `Waypoint Model` marker to the scene on this flag; the
    /// marker is an editor display helper and no gameplay path reads it.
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
    ///
    /// Recovered `SplineObjWaypointParameterHandler` forwards task `+0x20` as
    /// the `modelIndex` argument of `InitializeSplineObjSegment`; world spline
    /// deformation resolves that LOD model's collision parts onto the segment.
    #[task(field = "Collision LOD")]
    pub collision_lod: i32,

    /// Owner position anchor for `SplineObjRecord`.
    ///
    /// Unused metadata in the IGIX runtime: recovered
    /// `SplineObjScriptWriteHandler` consumes task `+0x2c..+0x34` only when a
    /// QVM script-write event targets the spline owner and translates waypoint
    /// children by the target delta. IGIX mission flow has no spline-owner
    /// script-write path and uses the authored world-space waypoint positions;
    /// the value is preserved losslessly for follow-up #295.
    #[task(field = "Position", ty = RealSingleTriple)]
    pub position: ObjectPosition,

    /// Owner gamma angle for `SplineObjRecord`.
    ///
    /// Unused metadata in the IGIX runtime: recovered
    /// `SplineObjScriptWriteHandler` consumes task `+0x44` as `targetAngle` and
    /// rotates waypoint children by its delta only on a QVM script write;
    /// IGIX has no script-driven spline-owner update path, so the value is
    /// preserved losslessly for follow-up #295.
    #[task(field = "Gamma Orientation", ty = Angle)]
    pub gamma: f32,

    /// Dirlight angular effect colour for `SplineObjRecord`.
    ///
    /// Recovered waypoint handling copies task `+0x50` into segment task
    /// `+0xa8`; world assembly forwards this authored response into every
    /// generated segment placement and the renderer scales directional light.
    #[task(field = "Dirlight Angular Effect")]
    pub dirlight_angular_effect: crate::ColorRgb,

    /// Dirlight ambient effect colour for `SplineObjRecord`.
    ///
    /// Recovered waypoint handling copies task `+0x5c` into segment task
    /// `+0xb4`; world assembly forwards this authored response into every
    /// generated segment placement and the renderer scales ambient light.
    #[task(field = "Dirlight Ambient Effect")]
    pub dirlight_ambient_effect: crate::ColorRgb,
}

/// Typed `SplineObjWaypoint` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [SplineObjWaypoint], store = effects::spline_waypoints)]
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
    ///
    /// Unused metadata: recovered `SplineObjWaypointParameterHandler` resolves
    /// task `+0x178` only as the editor marker model attached when `Display
    /// waypoints` is enabled; generated segment geometry uses `Segment Model`.
    #[task(field = "Waypoint Model", ty = StringShort)]
    pub waypoint_model: String,

    /// Segment model stem ending at this waypoint for `SplineObjWaypointRecord`.
    #[task(field = "Segment Model", ty = StringShort)]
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
