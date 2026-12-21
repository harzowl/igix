//! Loaded mission task positions targeted by scripted AI actions.

use std::collections::HashMap;

use igix_mission::{MissionData, ObjectPosition, StaticModelKind};

use crate::coords::{MissionOriginExt, ObjectPositionExt};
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

/// One mission record's task id and raw position passed to target binding.
struct TargetBinding {
    /// Mission task id used as the AI target lookup key.
    task_id: i32,

    /// Raw authored object position before render-local conversion.
    position: ObjectPosition,
}

/// Lookup of activatable mission task ids resolved from loaded mission data.
#[derive(Debug, Default)]
pub(super) struct AiTaskTargets {
    /// Resolved targets keyed by mission task id.
    entries: HashMap<i32, AiTaskTarget>,
}

impl AiTaskTargets {
    /// Creates an empty target lookup.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Builds positional AI action targets from loaded mission task records.
    pub(super) fn from_mission(mission: &MissionData) -> Self {
        let origin = mission.mission_origin_engine();
        let mut targets = Self::new();

        add_placement_targets(&mut targets, mission, origin);
        add_object_targets(&mut targets, mission, origin);

        targets
    }

    /// Inserts one resolved target by mission task id.
    pub(super) fn insert(&mut self, task_id: i32, target: AiTaskTarget) -> Option<AiTaskTarget> {
        self.entries.insert(task_id, target)
    }

    /// Returns the resolved target for one mission task id.
    pub(super) fn get(&self, task_id: &i32) -> Option<&AiTaskTarget> {
        self.entries.get(task_id)
    }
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
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );
    add_target_group(
        targets,
        &mission.buildings,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );
    add_target_group(
        targets,
        &mission.rigid_objects,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );
    add_target_group(
        targets,
        &mission.doors,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position_start,
        },
    );
    add_target_group(
        targets,
        &mission.fences,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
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
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );
    add_target_group(
        targets,
        &mission.explode_objects,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );
    add_target_group(
        targets,
        &mission.security_cameras,
        AiTaskKind::Target,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.holder_position,
        },
    );
    add_target_group(
        targets,
        &mission.switches,
        AiTaskKind::Switch,
        origin,
        |record| TargetBinding {
            task_id: record.header.task_id,
            position: record.position,
        },
    );

    add_static_model_targets(targets, mission, origin);
}

/// Adds static-model and stationary-gun task positions to the target map.
fn add_static_model_targets(
    targets: &mut AiTaskTargets,
    mission: &MissionData,
    origin: igix_core::EnginePosition,
) {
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
    fields: impl Fn(&T) -> TargetBinding,
) {
    for record in records {
        let binding = fields(record);

        add_target(targets, binding.task_id, kind, binding.position, origin);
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
            position: position.object_to_local(origin),
        },
    );
}
