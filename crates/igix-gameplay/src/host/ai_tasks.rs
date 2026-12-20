//! Loaded mission task positions targeted by scripted AI actions.

use std::collections::HashMap;

use igix_mission::{MissionData, StaticModelKind};

use crate::coords::{mission_origin_engine, raw_to_local};
use crate::player::WorldVector;

/// Native task family an AI script can activate by task id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AiTaskKind {
    /// `Switch` task activated by pressing its interaction state.
    Switch,

    /// `StationaryGun` task occupied by a scripted gunner.
    StationaryGun,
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

/// Builds activatable switch and stationary-gun targets from mission records.
pub(super) fn mission_ai_task_targets(mission: &MissionData) -> AiTaskTargets {
    let origin = mission_origin_engine(mission);
    let mut targets = AiTaskTargets::new();

    for record in &mission.switches {
        targets.insert(
            record.header.task_id,
            AiTaskTarget {
                kind: AiTaskKind::Switch,
                position: local_from_raw(
                    record.position.x,
                    record.position.y,
                    record.position.z,
                    origin,
                ),
            },
        );
    }

    for record in &mission.static_models {
        if record.kind != StaticModelKind::StationaryGun {
            continue;
        }

        targets.insert(
            record.header.task_id,
            AiTaskTarget {
                kind: AiTaskKind::StationaryGun,
                position: local_from_raw(
                    record.position.x,
                    record.position.y,
                    record.position.z,
                    origin,
                ),
            },
        );
    }

    targets
}

/// Converts one raw mission position into render-local gameplay metres.
fn local_from_raw(x: f32, y: f32, z: f32, origin: igix_core::EnginePosition) -> WorldVector {
    raw_to_local([f64::from(x), f64::from(y), f64::from(z)], origin)
}
