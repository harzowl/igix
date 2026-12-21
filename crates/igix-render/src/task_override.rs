//! Explicit vehicle/train poses published by the world runtime.

use bevy::prelude::Resource;
use igix_world::{DynamicPlacementUpdate, SceneDynamics};

/// Latest sampled runtime vehicle/train placement updates.
#[derive(Resource, Debug, Clone, Default)]
pub struct DynamicTaskOverrides {
    /// Sampled placement updates in placement order.
    updates: Vec<DynamicPlacementUpdate>,
}

impl DynamicTaskOverrides {
    /// Replaces all published runtime vehicle/train updates.
    pub fn replace(&mut self, updates: Vec<DynamicPlacementUpdate>) {
        self.updates = updates;
    }

    /// Returns the latest sampled placement updates.
    #[must_use]
    pub fn updates(&self) -> &[DynamicPlacementUpdate] {
        &self.updates
    }

    /// Returns the published runtime transform for one placement when present.
    #[must_use]
    pub fn transform_for(&self, placement_index: usize) -> Option<igix_world::SceneTransform> {
        self.updates
            .iter()
            .find(|update| update.placement_index == placement_index)
            .map(|update| update.transform)
    }

    /// Applies all published vehicle/train transforms over sampled authored updates.
    pub(crate) fn apply(
        &self,
        updates: &mut Vec<DynamicPlacementUpdate>,
        _dynamics: &SceneDynamics,
    ) {
        for update in &self.updates {
            set_update_transform(updates, update.placement_index, update.transform);
        }

        if !self.updates.is_empty() {
            updates.sort_by_key(|update| update.placement_index);
        }
    }
}

/// Replaces or appends one placement transform in a sorted update list.
pub(crate) fn set_update_transform(
    updates: &mut Vec<DynamicPlacementUpdate>,
    placement_index: usize,
    transform: igix_world::SceneTransform,
) {
    if let Some(update) = updates
        .iter_mut()
        .find(|update| update.placement_index == placement_index)
    {
        update.transform = transform;

        return;
    }

    updates.push(DynamicPlacementUpdate::new(placement_index, transform).build());
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_core::RenderPosition;
    use igix_world::{DynamicPlacementUpdate, SceneRotation, SceneTransform};

    fn update(index: usize, x: f32) -> DynamicPlacementUpdate {
        DynamicPlacementUpdate::builder()
            .placement_index(index)
            .transform(SceneTransform {
                translation: RenderPosition { x, y: 0.0, z: 0.0 },
                rotation: SceneRotation::identity(),
            })
            .build()
    }

    #[test]
    fn published_runtime_updates_replace_sampled_vehicle_and_train_poses() {
        let mut overrides = DynamicTaskOverrides::default();
        overrides.replace(vec![update(3, 42.0), update(1, 7.0)]);

        let mut updates = vec![update(1, -9.0), update(2, 2.0), update(3, -4.0)];
        let dynamics = SceneDynamics::default();

        overrides.apply(&mut updates, &dynamics);

        assert_eq!(updates.len(), 3);
        assert_eq!(updates[0].placement_index, 1);
        assert_eq!(updates[0].transform.translation.x, 7.0);
        assert_eq!(updates[1].placement_index, 2);
        assert_eq!(updates[1].transform.translation.x, 2.0);
        assert_eq!(updates[2].placement_index, 3);
        assert_eq!(updates[2].transform.translation.x, 42.0);
    }
}
