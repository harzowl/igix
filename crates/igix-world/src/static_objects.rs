//! Static mission model instances not covered by the primary placement kinds.

mod counts;
mod presentation;
mod spline;
mod spline_math;
mod train;

pub(crate) use counts::PlacementKindCounts;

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
pub(crate) use train::{TrainConsistPlan, TrainGeometry, TrainInstances, TrainTravelState};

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
        let tree = TaskTree::build(&mission.world_state.raw_tasks);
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
    for record in &mission.model_state.static_models {
        if !usable_model(&record.model)
            || tree.has_ancestor_type(
                &mission.world_state.raw_tasks,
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
    for fence in &mission.static_state.fences {
        if !usable_model(&fence.heading_model.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Fence,
            raw_task_index: fence.header.raw_task_index,
            model_name: fence.heading_model.model.clone(),
            position: fence.position,
            orientation: OrientationAngles::yaw(fence.heading_model.gamma),
        });
    }
}

/// Collects `Switch` placements using the initial state model.
fn collect_switches(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for switch in &mission.static_state.switches {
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
    for terminal in &mission.static_state.terminals {
        if !usable_model(&terminal.body.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::Terminal,
            raw_task_index: terminal.header.raw_task_index,
            model_name: terminal.body.model.clone(),
            position: terminal.position,
            orientation: terminal.orientation,
        });
    }
}

/// Collects `ExplodeObject` placements using their intact initial model.
fn collect_explode_objects(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for object in &mission.effect_state.explode_objects {
        if !usable_model(&object.destruction.model) {
            continue;
        }

        instances.push(StaticObjectInstance {
            kind: PlacementKind::ExplodeObject,
            raw_task_index: object.header.raw_task_index,
            model_name: object.destruction.model.clone(),
            position: object.position,
            orientation: object.orientation,
        });
    }
}

/// Collects `SCamera` holder and camera model placements.
fn collect_security_cameras(mission: &MissionData, instances: &mut Vec<StaticObjectInstance>) {
    for camera in &mission.effect_state.security_cameras {
        let raw_task_index = camera.header.raw_task_index;
        let holder_orientation = OrientationAngles::yaw(camera.camera_body.holder_gamma);
        let camera_orientation = OrientationAngles {
            first: camera.camera_body.camera_alpha,
            second: 0.0,
            third: camera.camera_body.holder_gamma + camera.camera_body.camera_gamma,
        };

        push_model(
            instances,
            PlacementKind::SecurityCamera,
            raw_task_index,
            &camera.camera_body.holder_model,
            camera.holder_position,
            holder_orientation,
        );
        push_model(
            instances,
            PlacementKind::SecurityCamera,
            raw_task_index,
            &camera.camera_body.camera_model,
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

        for pickup in &mission.summary_state.gun_pickups {
            let Some(weapon) = definitions.weapon_by_script_constant(&pickup.weapon_id) else {
                continue;
            };

            push_model(
                &mut instances,
                PlacementKind::GunPickup,
                pickup.header.raw_task_index,
                weapon.presentation.gun_model.trim(),
                pickup.position,
                pickup.orientation,
            );
        }

        for pickup in &mission.summary_state.ammo_pickups {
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

    for wire in &mission.static_state.wires {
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
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let mut segments = Vec::new();

    for spline in &mission.effect_state.spline_objects {
        let ordered = ordered_spline_waypoints(mission, &tree, spline.header.raw_task_index);

        for pair in ordered.windows(2) {
            let (previous, current) = (pair[0], pair[1]);
            let model_name = segment_model_name(previous, current);

            if !usable_model(&model_name) {
                continue;
            }

            segments.push(spline_segment(
                spline.collision_lod,
                crate::model::PlacementLightingEffect::from_authored(
                    spline.dirlight_ambient_effect,
                    spline.dirlight_angular_effect,
                ),
                previous,
                current,
                &model_name,
            ));
        }
    }

    segments
}

/// Builds one spline segment specification from adjacent waypoints.
fn spline_segment(
    collision_lod: i32,
    lighting_effect: crate::model::PlacementLightingEffect,
    previous: &igix_mission::SplineObjWaypointRecord,
    current: &igix_mission::SplineObjWaypointRecord,
    model_name: &str,
) -> SplineSegmentSpec {
    SplineSegmentSpec {
        raw_task_index: current.header.raw_task_index,
        model_name: model_name.to_owned(),
        collision_lod,
        start: raw_position(previous.position),
        end: raw_position(current.position),
        start_orientation: previous.orientation,
        end_orientation: current.orientation,
        lighting_effect,
    }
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
