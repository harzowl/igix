//! Script-driven object placement poses and visibility overrides.

use std::collections::HashMap;

use bevy::prelude::Resource;
use igix_core::RenderPosition;
use igix_world::{DynamicPlacementUpdate, SceneDynamics, SceneRotation, SceneTransform};

/// Absolute render-local pose override for one mission task placement.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPlacementOverride {
    /// Raw mission task index owning the placement.
    pub raw_task_index: usize,

    /// Absolute render-local placement translation.
    pub position: RenderPosition,

    /// Absolute render-local placement rotation.
    pub rotation: SceneRotation,
}

/// Per-frame scripted object pose and visibility overrides from gameplay.
#[derive(Resource, Debug, Clone, Default)]
pub struct DynamicObjectOverrides {
    /// Absolute placement poses in publication order.
    poses: Vec<ObjectPlacementOverride>,

    /// Raw mission task indexes whose placements are hidden this frame.
    hidden_tasks: Vec<usize>,

    /// Active rotation clocks keyed by raw mission task index.
    rotating_times: HashMap<usize, f32>,
}

impl DynamicObjectOverrides {
    /// Replaces all published scripted object pose and visibility overrides.
    pub fn replace(&mut self, poses: Vec<ObjectPlacementOverride>, hidden_tasks: Vec<usize>) {
        self.poses = poses;
        self.hidden_tasks = hidden_tasks;
    }

    /// Returns the published placement poses.
    #[must_use]
    pub fn poses(&self) -> &[ObjectPlacementOverride] {
        &self.poses
    }

    /// Returns raw task indexes whose placements are hidden.
    #[must_use]
    pub fn hidden_tasks(&self) -> &[usize] {
        &self.hidden_tasks
    }

    /// Replaces active rotating-object clocks published by gameplay.
    pub fn replace_rotating_times(&mut self, rotating_times: HashMap<usize, f32>) {
        self.rotating_times = rotating_times;
    }

    /// Returns active rotating-object clocks keyed by raw task index.
    #[must_use]
    pub fn rotating_times(&self) -> &HashMap<usize, f32> {
        &self.rotating_times
    }

    /// Applies published object poses over sampled dynamic placement transforms.
    pub(crate) fn apply_poses(
        &self,
        updates: &mut Vec<DynamicPlacementUpdate>,
        dynamics: &SceneDynamics,
    ) {
        for pose in &self.poses {
            let indices = dynamics.placement_indices_for_raw_task(pose.raw_task_index);
            let transform = SceneTransform {
                translation: pose.position,
                rotation: pose.rotation,
            };

            for placement_index in indices {
                crate::task_override::set_update_transform(updates, placement_index, transform);
            }
        }

        if !self.poses.is_empty() {
            updates.sort_by_key(|update| update.placement_index);
        }
    }

    /// Resolves hidden raw tasks to dynamic placement indexes.
    pub(crate) fn hidden_placement_indices(&self, dynamics: &SceneDynamics) -> Vec<usize> {
        let mut indices = Vec::new();

        for raw_task_index in &self.hidden_tasks {
            for index in dynamics.placement_indices_for_raw_task(*raw_task_index) {
                if !indices.contains(&index) {
                    indices.push(index);
                }
            }
        }

        indices
    }
}
