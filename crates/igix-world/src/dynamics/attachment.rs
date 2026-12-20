//! Sampling of attachments owned by dynamic root placements.

use std::collections::HashMap;

use crate::geometry::SceneTransform;

use super::{DynamicPlacementUpdate, PlacementBehavior, SceneDynamics};

/// Appends sampled transforms for attachments following dynamic roots.
pub(super) fn append_attachment_updates(
    dynamics: &SceneDynamics,
    updates: &mut Vec<DynamicPlacementUpdate>,
) {
    let transforms: HashMap<usize, SceneTransform> = updates
        .iter()
        .map(|update| (update.placement_index, update.transform))
        .collect();

    for placement in &dynamics.placements {
        let PlacementBehavior::Attachment {
            parent_index,
            local_translation,
            local_rotation,
        } = placement.behavior
        else {
            continue;
        };
        let parent = transforms
            .get(&parent_index)
            .copied()
            .unwrap_or(placement.initial);
        let transform = parent.compose(local_translation, local_rotation);

        updates.push(DynamicPlacementUpdate {
            placement_index: placement.placement_index,
            transform,
            sections: Vec::new(),
            section_normals: Vec::new(),
            animation_events: Vec::new(),
        });
    }
}
