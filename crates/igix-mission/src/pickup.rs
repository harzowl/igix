//! Typed `GunPickup` and `AmmoPickup` mission task projections.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{ObjectPosition, OrientationAngles, TaskHeader, task_reader};

/// Typed `GunPickup` task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct GunPickupRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Authored weapon script constant such as `WEAPON_ID_UZI`.
    pub weapon_id: String,
}

/// Typed `AmmoPickup` task projection.
#[derive(Debug, Clone, PartialEq)]
pub struct AmmoPickupRecord {
    /// Raw task metadata.
    pub header: TaskHeader,

    /// Raw placement position.
    pub position: ObjectPosition,

    /// Raw placement orientation angles.
    pub orientation: OrientationAngles,

    /// Authored ammunition script constant such as `AMMO_ID_919`.
    pub ammo_id: String,

    /// Authored amount added to the collector's reserve.
    pub amount: i32,
}

/// Extracts one `GunPickup` task from its authored fields.
pub(crate) fn extract_gun_pickup(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<GunPickupRecord, MissionError> {
    let mut reader = task_reader(call, "GunPickup");

    Ok(GunPickupRecord {
        header,
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        weapon_id: reader.string("ID")?,
    })
}

/// Extracts one `AmmoPickup` task from its authored fields.
pub(crate) fn extract_ammo_pickup(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<AmmoPickupRecord, MissionError> {
    let mut reader = task_reader(call, "AmmoPickup");

    Ok(AmmoPickupRecord {
        header,
        position: reader.position("Position")?,
        orientation: reader.orientation("Orientation")?,
        ammo_id: reader.string("ID")?,
        amount: reader.int("Ammo")?,
    })
}
