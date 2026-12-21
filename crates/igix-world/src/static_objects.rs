//! Static mission model instances not covered by the primary placement kinds.

mod presentation;
mod spline;
mod spline_math;
mod train;

#[cfg(test)]
mod tests;

use igix_core::RawPosition;
use igix_gameplay::definitions::GameplayDefinitions;
use igix_mission::{
    MissionData, ObjectPosition, OrientationAngles, TaskPlacement, TaskTree,
    ordered_spline_waypoints,
};

use crate::model::PlacementKind;

pub(crate) use presentation::PresentationVariantGroup;
pub(crate) use spline::{DeformedMesh, SplineSegmentSpec, WireSpec};
pub(crate) use train::{TrainConsistPlan, TrainGeometry, TrainInstances};

/// One regular static model instance extracted from a non-primary task family.
pub(crate) struct StaticObjectInstance {
    /// Placement category recorded on the scene placement.
    pub kind: PlacementKind,

    /// Raw task index owning this model or task family.
    pub raw_task_index: usize,

    /// Model stem resolved through the MTP catalog.
    pub model_name: String,

    /// Raw task position.
    pub position: ObjectPosition,

    /// Raw task orientation angles.
    pub orientation: OrientationAngles,
}

impl StaticObjectInstance {
    /// Collects regular static model instances from typed mission records.
    pub(crate) fn collect(mission: &MissionData) -> Vec<Self> {
        let tree = TaskTree::build(&mission.raw_tasks);
        let mut instances = Vec::new();

        collect_fences(mission, &mut instances);
        collect_switches(mission, &mut instances);
        collect_terminals(mission, &mut instances);
        collect_explode_objects(mission, &mut instances);
        collect_security_cameras(mission, &mut instances);
        collect_static_models(mission, &tree, &mut instances);

        instances
    }
}

/// Collects additional static model-family placements with usable model stems.
fn collect_static_models(
    mission: &MissionData,
    tree: &TaskTree,
    instances: &mut Vec<StaticObjectInstance>,
) {
    for record in &mission.static_models {
        if !usable_model(&record.model)
            || tree.has_ancestor_type(
                &mission.raw_tasks,
                record.header.raw_task_index,
                igix_mission::TaskType::GuardGenerator.as_str(),
            )
        {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::from_task_placement(record.kind.placement()),
            raw_task_index: record.header.raw_task_index,
            model_name: record.model.clone(),
            position: record.position,
            orientation: record.orientation,
        });
    }
}

impl PlacementKind {
    /// Converts shared mission placement metadata into a world placement kind.
    pub(crate) fn from_task_placement(placement: TaskPlacement) -> Self {
        match placement {
            TaskPlacement::Building => PlacementKind::Building,
            TaskPlacement::RigidObject => PlacementKind::RigidObject,
            TaskPlacement::Door => PlacementKind::Door,
            TaskPlacement::Fence => PlacementKind::Fence,
            TaskPlacement::Wire => PlacementKind::Wire,
            TaskPlacement::Switch => PlacementKind::Switch,
            TaskPlacement::Terminal => PlacementKind::Terminal,
            TaskPlacement::ExplodeObject => PlacementKind::ExplodeObject,
            TaskPlacement::SecurityCamera => PlacementKind::SecurityCamera,
            TaskPlacement::SplineSegment => PlacementKind::SplineSegment,
            TaskPlacement::Generator => PlacementKind::Generator,
            TaskPlacement::AlarmControl => PlacementKind::AlarmControl,
            TaskPlacement::AlarmLight => PlacementKind::AlarmLight,
            TaskPlacement::Cabinet => PlacementKind::Cabinet,
            TaskPlacement::Elevator => PlacementKind::Elevator,
            TaskPlacement::GenericPickup => PlacementKind::GenericPickup,
            TaskPlacement::GunPickup => PlacementKind::GunPickup,
            TaskPlacement::AmmoPickup => PlacementKind::AmmoPickup,
            TaskPlacement::GenericTba => PlacementKind::GenericTba,
            TaskPlacement::PlaceExplosiveTba => PlacementKind::PlaceExplosiveTba,
            TaskPlacement::Radio => PlacementKind::Radio,
            TaskPlacement::RotatingObject => PlacementKind::RotatingObject,
            TaskPlacement::CameraControl => PlacementKind::CameraControl,
            TaskPlacement::Siren => PlacementKind::Siren,
            TaskPlacement::StationaryGun => PlacementKind::StationaryGun,
            TaskPlacement::AiStationaryGunHolder => PlacementKind::AiStationaryGunHolder,
            TaskPlacement::HumanSoldier => PlacementKind::HumanSoldier,
            TaskPlacement::HumanSoldierFemale => PlacementKind::HumanSoldierFemale,
            TaskPlacement::HumanSoldierRpg => PlacementKind::HumanSoldierRpg,
            TaskPlacement::Car => PlacementKind::Car,
            TaskPlacement::Heli => PlacementKind::Heli,
            TaskPlacement::Plane => PlacementKind::Plane,
            TaskPlacement::Train => PlacementKind::Train,
        }
    }
}

/// Collects `Fence` placements with vertical gamma rotations.
fn collect_fences(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for fence in &mission.fences {
        if !usable_model(&fence.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Fence,
            raw_task_index: fence.header.raw_task_index,
            model_name: fence.model.clone(),
            position: fence.position,
            orientation: OrientationAngles::yaw(fence.gamma),
        });
    }
}

/// Collects `Switch` placements using the initial state model.
fn collect_switches(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for switch in &mission.switches {
        let model = switch.initial_model();

        if !usable_model(model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Switch,
            raw_task_index: switch.header.raw_task_index,
            model_name: model.to_owned(),
            position: switch.position,
            orientation: switch.orientation,
        });
    }
}

/// Collects `Terminal` placements that carry a real model.
fn collect_terminals(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for terminal in &mission.terminals {
        if !usable_model(&terminal.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Terminal,
            raw_task_index: terminal.header.raw_task_index,
            model_name: terminal.model.clone(),
            position: terminal.position,
            orientation: terminal.orientation,
        });
    }
}

/// Collects `ExplodeObject` placements using their intact initial model.
fn collect_explode_objects(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for object in &mission.explode_objects {
        if !usable_model(&object.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::ExplodeObject,
            raw_task_index: object.header.raw_task_index,
            model_name: object.model.clone(),
            position: object.position,
            orientation: object.orientation,
        });
    }
}

/// Collects `SCamera` holder and camera model placements.
fn collect_security_cameras(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for camera in &mission.security_cameras {
        let raw_task_index = camera.header.raw_task_index;
        let holder_orientation = OrientationAngles::yaw(camera.holder_gamma);
        let camera_orientation = OrientationAngles {
            first: camera.camera_alpha,
            second: 0.0,
            third: camera.holder_gamma + camera.camera_gamma,
        };

        push_model(
            instances,
            PlacementKind::SecurityCamera,
            raw_task_index,
            &camera.holder_model,
            camera.holder_position,
            holder_orientation,
        );
        push_model(
            instances,
            PlacementKind::SecurityCamera,
            raw_task_index,
            &camera.camera_model,
            camera.holder_position,
            camera_orientation,
        );
    }
}

/// Pushes one model instance when the model stem is not a placeholder.
fn push_model(
    instances: &mut Vec<StaticObjectInstance>,
    kind: PlacementKind,
    raw_task_index: usize,
    model_name: &str,
    position: ObjectPosition,
    orientation: OrientationAngles,
) {
    if usable_model(model_name) {
        instances.push(StaticObjectInstance {
            kind,
            raw_task_index,
            model_name: model_name.to_owned(),
            position,
            orientation,
        });
    }
}

impl StaticObjectInstance {
    /// Collects gun and ammo pickup placements resolved from loaded definitions.
    pub(crate) fn collect_pickups(
        mission: &MissionData,
        definitions: Option<&GameplayDefinitions>,
    ) -> Vec<Self> {
        let Some(definitions) = definitions else {
            return Vec::new();
        };
        let mut instances = Vec::new();

        for pickup in &mission.gun_pickups {
            let Some(weapon) = definitions.weapon_by_script_constant(&pickup.weapon_id) else {
                continue;
            };

            push_model(
                &mut instances,
                PlacementKind::GunPickup,
                pickup.header.raw_task_index,
                weapon.gun_model.trim(),
                pickup.position,
                pickup.orientation,
            );
        }

        for pickup in &mission.ammo_pickups {
            let Some(ammo) = definitions.ammo_by_script_constant(&pickup.ammo_id) else {
                continue;
            };

            push_model(
                &mut instances,
                PlacementKind::AmmoPickup,
                pickup.header.raw_task_index,
                ammo.pickup_model.trim(),
                pickup.position,
                pickup.orientation,
            );
        }

        instances
    }
}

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

/// Reports whether a model stem names renderable geometry rather than a placeholder.
pub(crate) fn usable_model(model: &str) -> bool {
    let trimmed = model.trim();

    !trimmed.is_empty()
        && !trimmed.eq_ignore_ascii_case("waypoint")
        && !trimmed.eq_ignore_ascii_case("none")
}

/// Collects linear `Wire` segment specifications.
pub(crate) fn collect_wires(mission: &MissionData) -> Vec<WireSpec> {
    let mut wires = Vec::new();

    for wire in &mission.wires {
        if !usable_model(&wire.model) {
            continue;
        }

        let start = raw_position(wire.start);
        let stop = raw_position(wire.stop);

        if start.x == stop.x && start.y == stop.y && start.z == stop.z {
            continue;
        }

        wires.push(WireSpec {
            raw_task_index: wire.header.raw_task_index,
            model_name: wire.model.clone(),
            start,
            stop,
        });
    }

    wires
}

/// Collects spline segment specifications from waypoint children in task order.
pub(crate) fn collect_spline_segments(mission: &MissionData) -> Vec<SplineSegmentSpec> {
    let tree = TaskTree::build(&mission.raw_tasks);
    let mut segments = Vec::new();

    for spline in &mission.spline_objects {
        let ordered = ordered_spline_waypoints(mission, &tree, spline.header.raw_task_index);

        for pair in ordered.windows(2) {
            let (previous, current) = (pair[0], pair[1]);
            let model_name = segment_model_name(previous, current);

            if !usable_model(&model_name) {
                continue;
            }

            segments.push(SplineSegmentSpec {
                raw_task_index: current.header.raw_task_index,
                model_name: model_name.to_owned(),
                start: raw_position(previous.position),
                end: raw_position(current.position),
                start_orientation: previous.orientation,
                end_orientation: current.orientation,
            });
        }
    }

    segments
}

/// Chooses the later waypoint segment model, falling back to the earlier one.
fn segment_model_name(
    previous: &igix_mission::SplineObjWaypointRecord,
    current: &igix_mission::SplineObjWaypointRecord,
) -> String {
    let preferred = current.segment_model.trim();

    if usable_model(preferred) {
        return preferred.to_owned();
    }

    previous.segment_model.trim().to_owned()
}

/// Converts an `ObjectPos` into raw f64 world coordinates.
fn raw_position(position: ObjectPosition) -> RawPosition {
    RawPosition {
        x: position.x.into(),
        y: position.y.into(),
        z: position.z.into(),
    }
}
