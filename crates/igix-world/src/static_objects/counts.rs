//! Additional static placement kind counters.

use crate::model::PlacementKind;

/// Counts of additional static object, spline segment and wire placements.
pub(crate) struct PlacementKindCounts {
    /// Number of regular non-primary static object placements.
    pub(crate) static_objects: usize,

    /// Number of generated spline segment placements.
    pub(crate) spline_segments: usize,

    /// Number of generated linear wire placements.
    pub(crate) wires: usize,
}

impl PlacementKindCounts {
    /// Counts additional static object, spline segment and wire placements.
    pub(crate) fn from_model_load(model_load: &crate::model::ModelLoad) -> Self {
        let mut static_objects = 0;
        let mut spline_segments = 0;
        let mut wires = 0;

        for placement in &model_load.placements {
            match placement.kind {
                PlacementKind::Fence
                | PlacementKind::Switch
                | PlacementKind::Terminal
                | PlacementKind::ExplodeObject
                | PlacementKind::SecurityCamera
                | PlacementKind::Attachment
                | PlacementKind::Generator
                | PlacementKind::AlarmControl
                | PlacementKind::AlarmLight
                | PlacementKind::Cabinet
                | PlacementKind::Elevator
                | PlacementKind::GenericPickup
                | PlacementKind::GunPickup
                | PlacementKind::AmmoPickup
                | PlacementKind::GenericTba
                | PlacementKind::PlaceExplosiveTba
                | PlacementKind::Radio
                | PlacementKind::RotatingObject
                | PlacementKind::CameraControl
                | PlacementKind::Siren
                | PlacementKind::StationaryGun
                | PlacementKind::AiStationaryGunHolder
                | PlacementKind::HumanSoldier
                | PlacementKind::HumanSoldierFemale
                | PlacementKind::HumanSoldierRpg
                | PlacementKind::Car
                | PlacementKind::Heli
                | PlacementKind::Plane
                | PlacementKind::Train => static_objects += 1,
                PlacementKind::SplineSegment => spline_segments += 1,
                PlacementKind::Wire => wires += 1,
                PlacementKind::Building
                | PlacementKind::RigidObject
                | PlacementKind::Door
                | PlacementKind::EnemyWeapon => {}
            }
        }

        Self {
            static_objects,
            spline_segments,
            wires,
        }
    }
}
