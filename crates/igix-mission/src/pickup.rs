//! Typed `GunPickup` and `AmmoPickup` mission task projections.

use igix_mission_derive::TaskExtractor;

use crate::value::{ObjectPosition, OrientationAngles, TaskHeader};

/// Typed `GunPickup` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [GunPickup], store = weapons::gun_pickups)]
pub struct GunPickupRecord {
    /// Raw task metadata for `GunPickupRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `GunPickupRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw placement orientation angles for `GunPickupRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Authored weapon script constant such as `WEAPON_ID_UZI` for `GunPickupRecord`.
    #[task(field = "ID", ty = MediumStringEnum)]
    pub weapon_id: String,
}

/// Typed `AmmoPickup` task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [AmmoPickup], store = weapons::ammo_pickups)]
pub struct AmmoPickupRecord {
    /// Raw task metadata for `AmmoPickupRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `AmmoPickupRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Raw placement orientation angles for `AmmoPickupRecord`.
    #[task(field = "Orientation")]
    pub orientation: OrientationAngles,

    /// Authored ammunition script constant such as `AMMO_ID_919` for `AmmoPickupRecord`.
    #[task(field = "ID", ty = MediumStringEnum)]
    pub ammo_id: String,

    /// Authored amount added to the collector's reserve for `AmmoPickupRecord`.
    #[task(field = "Ammo", ty = IntHalfword)]
    pub amount: i32,
}
