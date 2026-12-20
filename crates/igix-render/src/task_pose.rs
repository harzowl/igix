//! Sampled dynamic mission task poses published by the renderer.

use std::collections::HashMap;

use bevy::prelude::Resource;
use igix_core::RenderPosition;
use igix_world::{DynamicPlacementUpdate, SceneRotation};

/// One sampled render-local mission task pose published for cooperating host systems.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicTaskPose {
    /// Raw mission task index owning the dynamic placement.
    pub raw_task_index: usize,

    /// Sampled render-local translation.
    pub position: RenderPosition,

    /// Sampled render-local rotation.
    pub rotation: SceneRotation,
}

/// Bevy resource exposing the latest sampled transforms for dynamic mission tasks.
#[derive(Resource, Debug, Clone, Default)]
pub struct DynamicTaskPoses {
    /// Latest sampled task poses in placement order.
    poses: Vec<DynamicTaskPose>,
}

impl DynamicTaskPoses {
    /// Replaces the published task pose list.
    pub(crate) fn set_poses(&mut self, poses: Vec<DynamicTaskPose>) {
        self.poses = poses;
    }

    /// Returns the latest sampled task poses.
    #[must_use]
    pub fn poses(&self) -> &[DynamicTaskPose] {
        &self.poses
    }
}

/// Publishes latest dynamic placement transforms keyed by raw mission task index.
pub(crate) fn publish_task_poses(
    updates: &[DynamicPlacementUpdate],
    placement_tasks: &HashMap<usize, usize>,
    task_poses: &mut DynamicTaskPoses,
) {
    task_poses.set_poses(
        updates
            .iter()
            .filter_map(|update| {
                let raw_task_index = *placement_tasks.get(&update.placement_index)?;

                Some(DynamicTaskPose {
                    raw_task_index,
                    position: update.transform.translation,
                    rotation: update.transform.rotation,
                })
            })
            .collect(),
    );
}
