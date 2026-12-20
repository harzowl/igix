//! Loaded mission task positions targeted by scripted AI actions.

use std::collections::HashMap;

use igix_mission::{MissionData, ObjectPosition, StaticModelKind};

use crate::coords::{mission_origin_engine, raw_to_local};
use crate::player::WorldVector;

/// Native task family an AI script can activate by task id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AiTaskKind {
    /// `Switch` task activated by pressing its interaction state.
    Switch,

    /// `StationaryGun` task occupied by a scripted gunner.
    StationaryGun,

    /// Positional mission task referenced by scripted fire or look actions.
    Target,
}

/// Render-local target resolved for one activatable mission task id.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AiTaskTarget {
    /// Native activation family for this task.
    pub(super) kind: AiTaskKind,

    /// Render-local task position in gameplay metres.
    pub(super) position: WorldVector,
}

/// Lookup of activatable mission task ids resolved from loaded mission data.
pub(super) type AiTaskTargets = HashMap<i32, AiTaskTarget>;

/// Builds positional AI action targets from loaded mission task records.
pub(super) fn mission_ai_task_targets(mission: &MissionData) -> AiTaskTargets {
    let origin = mission_origin_engine(mission);
    let mut targets = AiTaskTargets::new();

    add_placement_targets(&mut targets, mission, origin);
    add_object_targets(&mut targets, mission, origin);

    targets
}

/// Adds primary placement and spawn task positions as generic targets.
fn add_placement_targets(
    targets: &mut AiTaskTargets,
    mission: &MissionData,
    origin: igix_core::EnginePosition,
) {
    add_target_group(
        targets,
        &mission.human_players,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
    add_target_group(
        targets,
        &mission.buildings,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
    add_target_group(
        targets,
        &mission.rigid_objects,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
    add_target_group(
        targets,
        &mission.doors,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position_start),
    );
    add_target_group(
        targets,
        &mission.fences,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
}

/// Adds mechanism, camera and additional static-model task positions.
fn add_object_targets(
    targets: &mut AiTaskTargets,
    mission: &MissionData,
    origin: igix_core::EnginePosition,
) {
    add_target_group(
        targets,
        &mission.terminals,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
    add_target_group(
        targets,
        &mission.explode_objects,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.position),
    );
    add_target_group(
        targets,
        &mission.security_cameras,
        AiTaskKind::Target,
        origin,
        |record| (record.header.task_id, record.holder_position),
    );
    add_target_group(
        targets,
        &mission.switches,
        AiTaskKind::Switch,
        origin,
        |record| (record.header.task_id, record.position),
    );

    for record in &mission.static_models {
        let kind = if record.kind == StaticModelKind::StationaryGun {
            AiTaskKind::StationaryGun
        } else {
            AiTaskKind::Target
        };

        add_target(
            targets,
            record.header.task_id,
            kind,
            record.position,
            origin,
        );
    }
}

/// Adds one homogeneous group of positioned mission records to the target map.
fn add_target_group<T>(
    targets: &mut AiTaskTargets,
    records: &[T],
    kind: AiTaskKind,
    origin: igix_core::EnginePosition,
    fields: impl Fn(&T) -> (i32, ObjectPosition),
) {
    for record in records {
        let (task_id, position) = fields(record);

        add_target(targets, task_id, kind, position, origin);
    }
}

/// Inserts one loaded mission task position into the AI action target lookup.
fn add_target(
    targets: &mut AiTaskTargets,
    task_id: i32,
    kind: AiTaskKind,
    position: ObjectPosition,
    origin: igix_core::EnginePosition,
) {
    targets.insert(
        task_id,
        AiTaskTarget {
            kind,
            position: raw_to_local(
                [
                    f64::from(position.x),
                    f64::from(position.y),
                    f64::from(position.z),
                ],
                origin,
            ),
        },
    );
}
