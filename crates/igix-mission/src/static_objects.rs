//! Typed static model-object and spline task projections.

mod models;
mod motion;

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader, task_reader};

pub use models::{CharacterRig, StaticModelKind, StaticModelRecord, TrainRecord};
pub(crate) use models::{
    extract_simple_static_model, extract_static_alarm_light, extract_static_cabinet,
    extract_static_gamma_model, extract_static_model_pair, extract_train,
};
pub use motion::{
    MotionAxes, RotatingObjectMotion, StaticModelMotion, TurretMotion, VehicleMotion,
};
pub(crate) use motion::{
    extract_ai_gun_holder, extract_rotating_object, extract_static_vehicle, extract_stationary_gun,
};

/// Typed `Fence` static task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct FenceRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw rotation angle around the vertical axis.
    pub gamma: f32,

    /// Fence model stem.
    pub model: String,
}

/// Typed linear `Wire` task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// First raw endpoint.
    pub start: ObjectPosition,

    /// Second raw endpoint.
    pub stop: ObjectPosition,

    /// Wire model stem.
    pub model: String,
}

/// Typed `Switch` static task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Script expression controlling the switch state.
    pub on_expression: String,

    /// Whether the initial switch state is on.
    pub initial_on: bool,

    /// Model for the unpressed on state.
    pub on_model: String,

    /// Model swapped in while the switch is on and pressed.
    pub on_pressed_model: String,

    /// Model shown while the switch is off and released.
    pub off_model: String,

    /// Model swapped in while the switch is off and pressed.
    pub off_pressed_model: String,

    /// Model swapped in after the switch is destroyed.
    pub destroyed_model: String,

    /// Whether the switch can be destroyed.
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
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Initial terminal model stem.
    pub model: String,

    /// Destroyed terminal model stem.
    pub destroyed_model: String,
}

/// Typed `ExplodeObject` static task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplodeObjectRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Initial object model stem.
    pub model: String,

    /// Destroyed object model stem.
    pub destroyed_model: String,
}

/// Typed `SCamera` static task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SecurityCameraRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw anchor position of the camera holder.
    pub holder_position: ObjectPosition,

    /// Raw holder gamma angle.
    pub holder_gamma: f32,

    /// Holder model stem.
    pub holder_model: String,

    /// Raw camera alpha angle.
    pub camera_alpha: f32,

    /// Raw camera gamma angle.
    pub camera_gamma: f32,

    /// Camera model stem.
    pub camera_model: String,
}

/// Typed `SplineObj` task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SplineObjRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Whether segments use linear interpolation.
    pub linear_segments: bool,

    /// Whether editor waypoint markers are displayed.
    pub display_waypoints: bool,

    /// Whether waypoint transforms snap to the path.
    pub snap_length: bool,

    /// Whether waypoint orientation follows the path automatically.
    pub automatic_orientation: bool,

    /// Requested matrices per segment.
    pub matrices_per_segment: i32,

    /// Collision LOD selector stored by the spline owner task.
    pub collision_lod: i32,

    /// Owner position anchor.
    pub position: ObjectPosition,

    /// Owner gamma angle.
    pub gamma: f32,
}

/// Typed `SplineObjWaypoint` task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SplineObjWaypointRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw waypoint orientation angles.
    pub orientation: OrientationAngles,

    /// Raw waypoint position.
    pub position: ObjectPosition,

    /// Optional waypoint marker model stem.
    pub waypoint_model: String,

    /// Segment model stem ending at this waypoint.
    pub segment_model: String,

    /// Requested segment sample count.
    pub sample_count: i32,

    /// Whether segment endpoints align to the path.
    pub align: bool,

    /// Whether segment direction is flipped.
    pub flip: bool,

    /// Whether orientation follows the path automatically.
    pub automatic_orientation: bool,
}

/// Extracts one `Fence` projection.
pub(crate) fn extract_fence(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<FenceRecord, MissionError> {
    let mut reader = task_reader(call, "Fence");

    Ok(FenceRecord {
        header,
        position: reader.position("Position")?,
        gamma: reader.float("Gamma")?,
        model: reader.string("Model")?,
    })
}

/// Extracts one `Wire` projection.
pub(crate) fn extract_wire(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<WireRecord, MissionError> {
    let mut reader = task_reader(call, "Wire");

    Ok(WireRecord {
        header,
        start: reader.position("Start position")?,
        stop: reader.position("Stop position")?,
        model: reader.string("Model")?,
    })
}

/// Extracts one `Switch` projection.
pub(crate) fn extract_switch(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<SwitchRecord, MissionError> {
    let mut reader = task_reader(call, "Switch");

    Ok(SwitchRecord {
        header,
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        on_expression: reader.string("On")?,
        initial_on: reader.bool("Initial on")?,
        on_model: reader.string("On model")?,
        on_pressed_model: reader.string("On pressed model")?,
        off_model: reader.string("Off model")?,
        off_pressed_model: reader.string("Off pressed model")?,
        destroyed_model: reader.string("Destroyed model")?,
        destructable: reader.bool("Destructable")?,
    })
}

/// Shared prefix fields for tasks carrying a model and destroyed model.
struct ModelPair {
    /// Raw placement position.
    position: ObjectPosition,

    /// Raw placement orientation angles.
    orientation: OrientationAngles,

    /// Initial model stem.
    model: String,

    /// Destroyed model stem.
    destroyed_model: String,
}

/// Reads the common position/orientation/model/destroyed prefix.
fn read_model_pair(call: &RecordedCall, type_name: &str) -> Result<ModelPair, MissionError> {
    let mut reader = task_reader(call, type_name);

    Ok(ModelPair {
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        model: reader.string("Model")?,
        destroyed_model: reader.string("Destroyed model")?,
    })
}

/// Extracts one `Terminal` projection.
pub(crate) fn extract_terminal(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<TerminalRecord, MissionError> {
    let pair = read_model_pair(call, "Terminal")?;

    Ok(TerminalRecord {
        header,
        position: pair.position,
        orientation: pair.orientation,
        model: pair.model,
        destroyed_model: pair.destroyed_model,
    })
}

/// Extracts one `ExplodeObject` projection.
pub(crate) fn extract_explode_object(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<ExplodeObjectRecord, MissionError> {
    let pair = read_model_pair(call, "ExplodeObject")?;

    Ok(ExplodeObjectRecord {
        header,
        position: pair.position,
        orientation: pair.orientation,
        model: pair.model,
        destroyed_model: pair.destroyed_model,
    })
}

/// Extracts one `SCamera` projection.
pub(crate) fn extract_security_camera(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<SecurityCameraRecord, MissionError> {
    let mut reader = task_reader(call, "SCamera");
    let holder_position = reader.position("Holder Position")?;
    let holder_gamma = reader.float("Holder Gamma")?;
    let holder_model = reader.string("Holder Model")?;
    let camera_alpha = reader.float("Camera Alpha")?;
    let camera_gamma = reader.float("Camera Gamma")?;
    let camera_model = reader.string("Camera Model")?;

    Ok(SecurityCameraRecord {
        header,
        holder_position,
        holder_gamma,
        holder_model,
        camera_alpha,
        camera_gamma,
        camera_model,
    })
}

/// Extracts one `SplineObj` projection.
pub(crate) fn extract_spline_obj(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<SplineObjRecord, MissionError> {
    let mut reader = task_reader(call, "SplineObj");

    Ok(SplineObjRecord {
        header,
        linear_segments: reader.bool("Linear Segments")?,
        display_waypoints: reader.bool("Display waypoints")?,
        snap_length: reader.bool("Snap Length")?,
        automatic_orientation: reader.bool("Automatic Orientation")?,
        matrices_per_segment: reader.int("Number of Matrices / Segment")?,
        collision_lod: reader.int("Collision LOD")?,
        position: reader.position("Position")?,
        gamma: reader.float("Gamma Orientation")?,
    })
}

/// Extracts one `SplineObjWaypoint` projection.
pub(crate) fn extract_spline_waypoint(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<SplineObjWaypointRecord, MissionError> {
    let mut reader = task_reader(call, "SplineObjWaypoint");

    Ok(SplineObjWaypointRecord {
        header,
        orientation: reader.orientation("Orientation")?,
        position: reader.position("Position")?,
        waypoint_model: reader.string("Waypoint Model")?,
        segment_model: reader.string("Segment Model")?,
        sample_count: reader.int("NumAreas")?,
        align: reader.bool("Align")?,
        flip: reader.bool("Flip")?,
        automatic_orientation: reader.bool("Automatic Orientation")?,
    })
}
