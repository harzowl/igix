//! Additional directly placed static model task families.

use igix_qvm::RecordedCall;

use super::motion::StaticModelMotion;
use super::read_model_pair;
use crate::error::MissionError;
use crate::value::{FieldReader, ObjectPosition, OrientationAngles, TaskHeader, task_reader};

/// Additional static model task families placed from direct mission records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaticModelKind {
    /// `Generator` task family.
    Generator,

    /// `AlarmControl` task family.
    AlarmControl,

    /// `AlarmLight` task family.
    AlarmLight,

    /// `Cabinet` task family.
    Cabinet,

    /// `Elevator` task family.
    Elevator,

    /// `GenericPickup` task family.
    GenericPickup,

    /// `GenericTBA` task family.
    GenericTba,

    /// `PlaceExplosiveTBA` task family.
    PlaceExplosiveTba,

    /// `Radio` task family.
    Radio,

    /// `RotatingObject` task family.
    RotatingObject,

    /// `SCameraControl` task family.
    CameraControl,

    /// `Siren` task family.
    Siren,

    /// `StationaryGun` task family.
    StationaryGun,

    /// `AIStationaryGunHolder` task family.
    AiStationaryGunHolder,

    /// `HumanSoldier` task family.
    HumanSoldier,

    /// `HumanSoldierFemale` task family.
    HumanSoldierFemale,

    /// `HumanSoldierRPG` task family.
    HumanSoldierRpg,

    /// `Car` task family.
    Car,

    /// `Heli` task family.
    Heli,

    /// `Plane` task family.
    Plane,
}

/// Typed `Train` task projection resolved onto a railroad spline at world assembly.
#[derive(Debug, Clone, PartialEq)]
pub struct TrainRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Authored scalar distance along the railroad spline.
    pub track_position: f32,

    /// Initial throttle fraction for train travel.
    pub original_thrust: f32,

    /// Script task id of the `SplineObj` railroad.
    pub railroad_task_id: i32,

    /// Model stem for the locomotive or carriage.
    pub model: String,

    /// Throttle increment applied each game tick.
    pub thrust_step: f32,

    /// Maximum track speed in task speed units.
    pub max_speed: f32,

    /// Whether the car travels backwards along the rail.
    pub flip_direction: bool,

    /// Lateral displacement from the rail in metres.
    pub displacement_x: f32,

    /// Vertical displacement from the rail in metres.
    pub displacement_y: f32,
}

/// Skeleton and initial clip selected by one character task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharacterRig {
    /// Script skeleton identifier used to choose a skinned-model animation set.
    pub skeleton_id: i32,

    /// Initial stand clip identifier within that animation set.
    pub stand_animation: i32,

    /// Script team identifier assigned to the character.
    pub team: i32,
}

/// Typed static model placement from one additional task family.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticModelRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Source task family.
    pub kind: StaticModelKind,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Initial static model stem.
    pub model: String,

    /// Character skeleton and stand clip, present only for human character tasks.
    pub rig: Option<CharacterRig>,

    /// Runtime motion metadata for vehicles, rotating objects and turrets.
    pub motion: StaticModelMotion,
}

/// Builds one static model record from already decoded task fields.
pub(super) fn static_model_record(
    header: TaskHeader,
    kind: StaticModelKind,
    position: ObjectPosition,
    orientation: OrientationAngles,
    model: String,
    rig: Option<CharacterRig>,
    motion: StaticModelMotion,
) -> StaticModelRecord {
    StaticModelRecord {
        header,
        kind,
        position,
        orientation,
        model,
        rig,
        motion,
    }
}

/// Extracts one additional static model family sharing the position/model pair prefix.
pub(crate) fn extract_static_model_pair(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
    kind: StaticModelKind,
) -> Result<StaticModelRecord, MissionError> {
    let pair = read_model_pair(call, type_name)?;

    Ok(static_model_record(
        header,
        kind,
        pair.position,
        pair.orientation,
        pair.model,
        None,
        StaticModelMotion::None,
    ))
}

/// Decodes the shared Position and Orientation prefix of static model tasks.
pub(super) fn read_pose_prefix(
    reader: &mut FieldReader<'_>,
) -> Result<(ObjectPosition, OrientationAngles), MissionError> {
    Ok((
        reader.position("Position")?,
        reader.orientation("Orientation")?,
    ))
}

/// Extracts one additional static model family with standard position/orientation/model fields.
pub(crate) fn extract_simple_static_model(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
    kind: StaticModelKind,
    model_field: &str,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, type_name);
    let (position, orientation) = read_pose_prefix(&mut reader)?;
    let model = reader.string(model_field)?;

    Ok(static_model_record(
        header,
        kind,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::None,
    ))
}

/// Extracts one character placement carrying a vertical gamma angle and model.
pub(crate) fn extract_static_gamma_model(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
    kind: StaticModelKind,
) -> Result<StaticModelRecord, MissionError> {
    let mut fields = task_reader(call, type_name);
    let person_position = fields.position("Position")?;
    let heading = fields.float("Gamma")?;
    let model = fields.string("Model")?;

    let team = fields.int("Team")?;
    let skeleton_id = fields.int("Bone Heirachy")?;
    let stand_animation = fields.int("Stand Animation")?;

    Ok(static_model_record(
        header,
        kind,
        person_position,
        OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: heading,
        },
        model,
        Some(CharacterRig {
            skeleton_id,
            stand_animation,
            team,
        }),
        StaticModelMotion::None,
    ))
}

/// Extracts one `Train` task linked to its railroad spline task id.
pub(crate) fn extract_train(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<TrainRecord, MissionError> {
    let mut reader = task_reader(call, "Train");
    let track_position = reader.float("Position")?;
    let original_thrust = reader.float("Original thrust")?;
    let railroad_task_id = reader.int("RailroadQTaskID")?;
    let model = reader.string("Model")?;
    let thrust_step = reader.float("ThrustStep")?;
    let max_speed = reader.float("MaxSpeed")?;
    let flip_direction = reader.bool("Flip Direction")?;
    let displacement_x = reader.float("Displacement X")?;
    let displacement_y = reader.float("Displacement Y")?;

    reader.skip("Play Sound")?;

    Ok(TrainRecord {
        header,
        track_position,
        original_thrust,
        railroad_task_id,
        model,
        thrust_step,
        max_speed,
        flip_direction,
        displacement_x,
        displacement_y,
    })
}

/// Extracts one `AlarmLight` using its initial off-state model.
pub(crate) fn extract_static_alarm_light(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, "AlarmLight");
    let position = reader.position("Position")?;
    let orientation = reader.orientation("Orientation")?;
    let _expression = reader.string("On expression")?;
    let on_model = reader.string("On model")?;
    let off_model = reader.string("Off model")?;
    let model = if off_model.trim().is_empty() {
        on_model
    } else {
        off_model
    };

    Ok(static_model_record(
        header,
        StaticModelKind::AlarmLight,
        position,
        orientation,
        model,
        None,
        StaticModelMotion::None,
    ))
}

/// Extracts one `Cabinet` using its single vertical orientation angle.
pub(crate) fn extract_static_cabinet(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<StaticModelRecord, MissionError> {
    let mut reader = task_reader(call, "Cabinet");
    let position = reader.position("Position")?;
    let gamma = reader.float("Orientation")?;
    let model = reader.string("Model")?;

    Ok(static_model_record(
        header,
        StaticModelKind::Cabinet,
        position,
        OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: gamma,
        },
        model,
        None,
        StaticModelMotion::None,
    ))
}
