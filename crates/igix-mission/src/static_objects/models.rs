//! Additional directly placed static model task families.

use igix_qvm::RecordedCall;

use super::read_model_pair;
use crate::error::MissionError;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader, task_reader};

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
}

/// Extracts one additional static model family sharing the position/model pair prefix.
pub(crate) fn extract_static_model_pair(
    call: &RecordedCall,
    type_name: &str,
    header: TaskHeader,
    kind: StaticModelKind,
) -> Result<StaticModelRecord, MissionError> {
    let pair = read_model_pair(call, type_name)?;

    Ok(StaticModelRecord {
        header,
        kind,
        position: pair.position,
        orientation: pair.orientation,
        model: pair.model,
    })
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
    let position = reader.position("Position")?;
    let orientation = reader.orientation("Orientation")?;
    let model = reader.string(model_field)?;

    Ok(StaticModelRecord {
        header,
        kind,
        position,
        orientation,
        model,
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

    Ok(StaticModelRecord {
        header,
        kind: StaticModelKind::AlarmLight,
        position,
        orientation,
        model,
    })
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

    Ok(StaticModelRecord {
        header,
        kind: StaticModelKind::Cabinet,
        position,
        orientation: OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: gamma,
        },
        model,
    })
}
