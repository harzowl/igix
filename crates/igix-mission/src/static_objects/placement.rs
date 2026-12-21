//! Shared world placement metadata for additional static model families.

use super::models::StaticModelKind;
use crate::TaskPlacement;

impl StaticModelKind {
    /// Returns the shared placement metadata for this static model family.
    #[must_use]
    pub const fn placement(self) -> TaskPlacement {
        match self {
            Self::Generator => TaskPlacement::Generator,
            Self::AlarmControl => TaskPlacement::AlarmControl,
            Self::AlarmLight => TaskPlacement::AlarmLight,
            Self::Cabinet => TaskPlacement::Cabinet,
            Self::Elevator => TaskPlacement::Elevator,
            Self::GenericPickup => TaskPlacement::GenericPickup,
            Self::GenericTba => TaskPlacement::GenericTba,
            Self::PlaceExplosiveTba => TaskPlacement::PlaceExplosiveTba,
            Self::Radio => TaskPlacement::Radio,
            Self::RotatingObject => TaskPlacement::RotatingObject,
            Self::CameraControl => TaskPlacement::CameraControl,
            Self::Siren => TaskPlacement::Siren,
            Self::StationaryGun => TaskPlacement::StationaryGun,
            Self::AiStationaryGunHolder => TaskPlacement::AiStationaryGunHolder,
            Self::HumanSoldier => TaskPlacement::HumanSoldier,
            Self::HumanSoldierFemale => TaskPlacement::HumanSoldierFemale,
            Self::HumanSoldierRpg => TaskPlacement::HumanSoldierRpg,
            Self::Car => TaskPlacement::Car,
            Self::Heli => TaskPlacement::Heli,
            Self::Plane => TaskPlacement::Plane,
        }
    }
}
