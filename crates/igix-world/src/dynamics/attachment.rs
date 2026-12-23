//! Sampling of attachments owned by dynamic root placements.

use std::collections::HashMap;

use crate::geometry::{SceneRotation, SceneTransform};

use super::{
    CharacterOverride, DynamicPlacement, DynamicPlacementUpdate, PlacementBehavior, SceneDynamics,
};

impl SceneDynamics {
    /// Appends sampled transforms for attachments following dynamic roots and hands.
    pub(super) fn append_attachment_updates(
        &self,
        time: f32,
        clip_overrides: &HashMap<usize, CharacterOverride>,
        base_transforms: &HashMap<usize, SceneTransform>,
        updates: &mut Vec<DynamicPlacementUpdate>,
    ) {
        let transforms: HashMap<usize, SceneTransform> = updates
            .iter()
            .map(|update| (update.placement_index, update.transform))
            .collect();

        for placement in &self.placements {
            let transform = match placement.behavior {
                PlacementBehavior::Attachment {
                    parent_index,
                    local_translation,
                    local_rotation,
                    ..
                } => {
                    let parent = transforms
                        .get(&parent_index)
                        .copied()
                        .or_else(|| base_transforms.get(&parent_index).copied())
                        .or_else(|| {
                            self.placements
                                .iter()
                                .find(|candidate| candidate.placement_index == parent_index)
                                .map(|candidate| candidate.initial)
                        })
                        .unwrap_or(placement.initial);

                    Some(parent.compose(local_translation, local_rotation))
                }
                PlacementBehavior::CharacterWeapon { .. } => {
                    weapon_transform(self, placement, time, clip_overrides, &transforms)
                }
                _ => None,
            };

            if let Some(transform) = transform {
                updates.push(DynamicPlacementUpdate::for_placement(
                    placement.placement_index,
                    transform,
                ));
            }
        }
    }
}

/// Composes one hand-attached weapon onto its animated parent's sampled bone.
fn weapon_transform(
    dynamics: &SceneDynamics,
    weapon: &DynamicPlacement,
    time: f32,
    clip_overrides: &HashMap<usize, CharacterOverride>,
    transforms: &HashMap<usize, SceneTransform>,
) -> Option<SceneTransform> {
    let PlacementBehavior::CharacterWeapon {
        parent_index,
        skeleton_index,
        bone_index,
    } = &weapon.behavior
    else {
        return Some(weapon.initial);
    };
    let parent_transform = transforms.get(parent_index).copied()?;
    let parent = dynamics
        .placements
        .iter()
        .find(|placement| placement.placement_index == *parent_index)?;
    let PlacementBehavior::Character { behavior } = &parent.behavior else {
        return Some(weapon.initial);
    };
    let set = dynamics.animation_sets.get(*skeleton_index)?;
    let parent_override = clip_overrides.get(parent_index);
    let clip_id = parent_override
        .and_then(|override_state| override_state.clip_id)
        .filter(|clip_id| set.clip(*clip_id).is_some())
        .unwrap_or(behavior.clip_id);
    let clip_time = parent_override
        .and_then(|override_state| override_state.clip_time)
        .unwrap_or(time + behavior.phase);
    let bone = set.pose_bone_transform(clip_id, clip_time, *bone_index)?;

    Some(parent_transform.compose(bone.position, bone.rotation))
}

impl SceneTransform {
    /// Applies gameplay-supplied translation and facing to one sampled transform.
    pub(super) fn apply_character_override(&mut self, override_state: &CharacterOverride) {
        if let Some(translation) = override_state.translation {
            self.translation = translation;
        }

        if let Some(facing) = override_state.facing
            && facing.x.hypot(facing.z) > 1.0e-5
        {
            self.rotation = SceneRotation::yaw_for_direction(facing.x, facing.z);
        }
    }
}

/// Sanitizes one dynamic sampling time to a finite non-negative value.
pub(super) fn finite_time(time_seconds: f32) -> f32 {
    if time_seconds.is_finite() {
        time_seconds.max(0.0)
    } else {
        0.0
    }
}

/// Child translation and rotation expressed in one parent's local space.
pub(super) struct RelativeChildTransform {
    /// Child translation relative to the parent in parent-local axes.
    pub(super) translation: igix_core::RenderPosition,

    /// Child rotation relative to the parent orientation.
    pub(super) rotation: SceneRotation,
}

impl RelativeChildTransform {
    /// Expresses one world child transform in one parent's local space.
    pub(super) fn from_parent_child(parent: SceneTransform, child: SceneTransform) -> Self {
        let rotation = parent.rotation;
        let inverse = SceneRotation {
            x: -rotation.x,
            y: -rotation.y,
            z: -rotation.z,
            w: rotation.w,
        };
        let delta = igix_core::RenderPosition {
            x: child.translation.x - parent.translation.x,
            y: child.translation.y - parent.translation.y,
            z: child.translation.z - parent.translation.z,
        };

        Self {
            translation: inverse.rotate_position(delta),
            rotation: inverse.combined(child.rotation),
        }
    }
}
