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

/// One sampled animation clip event published for the host.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicAnimationEvent {
    /// Raw mission task index owning the animated placement.
    pub raw_task_index: usize,

    /// Authored animation trigger id.
    pub trigger_id: i32,

    /// Render-local world position of the event offset.
    pub position: RenderPosition,
}

/// Bevy resource exposing the latest sampled transforms for dynamic mission tasks.
#[derive(Resource, Debug, Clone, Default)]
pub struct DynamicTaskPoses {
    /// Latest sampled task poses in placement order.
    poses: Vec<DynamicTaskPose>,

    /// Latest sampled character animation events.
    events: Vec<DynamicAnimationEvent>,
}

impl DynamicTaskPoses {
    /// Replaces the published task pose list.
    pub(crate) fn set_poses(&mut self, poses: Vec<DynamicTaskPose>) {
        self.poses = poses;
    }

    /// Replaces the published animation event list.
    pub(crate) fn set_events(&mut self, events: Vec<DynamicAnimationEvent>) {
        self.events = events;
    }

    /// Returns the latest sampled task poses.
    #[must_use]
    pub fn poses(&self) -> &[DynamicTaskPose] {
        &self.poses
    }

    /// Returns the latest sampled animation events.
    #[must_use]
    pub fn events(&self) -> &[DynamicAnimationEvent] {
        &self.events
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
    task_poses.set_events(
        updates
            .iter()
            .flat_map(|update| {
                update.animation_events.iter().filter_map(|event| {
                    let raw_task_index = *placement_tasks.get(&event.placement_index)?;

                    Some(DynamicAnimationEvent {
                        raw_task_index,
                        trigger_id: event.trigger_id,
                        position: event.position,
                    })
                })
            })
            .collect(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_core::RenderPosition;
    use igix_world::{
        AnimationEventDescriptor, DynamicPlacementUpdate, SceneRotation, SceneTransform,
    };

    #[test]
    fn sampled_animation_events_are_published_with_raw_task_indices() {
        let update = DynamicPlacementUpdate::builder()
            .placement_index(4)
            .transform(SceneTransform {
                translation: RenderPosition {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                },
                rotation: SceneRotation::identity(),
            })
            .animation_events(vec![AnimationEventDescriptor {
                placement_index: 4,
                trigger_id: 1010,
                clip_time: 0.25,
                position: RenderPosition {
                    x: 4.0,
                    y: 5.0,
                    z: 6.0,
                },
            }])
            .build();
        let placement_tasks = HashMap::from([(4, 809)]);
        let mut poses = DynamicTaskPoses::default();

        publish_task_poses(std::slice::from_ref(&update), &placement_tasks, &mut poses);

        assert_eq!(poses.poses().len(), 1);
        assert_eq!(poses.poses()[0].raw_task_index, 809);
        assert_eq!(poses.events().len(), 1);
        assert_eq!(poses.events()[0].raw_task_index, 809);
        assert_eq!(poses.events()[0].trigger_id, 1010);
        assert_eq!(
            poses.events()[0].position,
            update.animation_events[0].position
        );
    }
}
