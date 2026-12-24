//! Entity transform, visibility, culling and skinned geometry application.

use bevy::asset::Assets;
use bevy::mesh::Mesh;
use bevy::prelude::{Mesh3d, Query, Transform, Visibility};
use igix_world::DynamicPlacementUpdate;

use crate::dynamic::{DynamicSectionLink, DynamicSectionQuery, bevy_transform};
use crate::systems::ObjectCullBound;

/// Applies sampled transforms and posed vertices to matching spawned entities.
pub(crate) fn apply_dynamic_updates(
    updates: &[DynamicPlacementUpdate],
    hidden_indices: &[usize],
    sections: &mut Query<DynamicSectionQuery>,
    meshes: &mut Assets<Mesh>,
) {
    for mut section in sections.iter_mut() {
        let Ok(index) = updates
            .binary_search_by_key(&section.link.position.placement_index, |update| {
                update.placement_index
            })
        else {
            continue;
        };
        let hidden = hidden_indices.contains(&section.link.position.placement_index);
        let firing_flash = section
            .selection
            .is_none_or(|selection| selection.muzzle_flash_visible);
        let visible = dynamic_section_visible(hidden, section.muzzle_flash.is_some(), firing_flash);

        let target = DynamicLinkTarget::new(
            section.mesh,
            &mut section.transform,
            &mut section.visibility,
            &mut section.bound,
        );

        apply_link_update(section.link, &updates[index], visible, target, meshes);
    }
}

/// Runtime entity components updated for one dynamic placement batch.
struct DynamicLinkTarget<'a> {
    /// Mutable culling bounds updated from the placement.
    bound: &'a mut ObjectCullBound,

    /// Spawned batch mesh reference.
    mesh: &'a Mesh3d,

    /// Mutable entity transform updated from the placement.
    transform: &'a mut Transform,

    /// Mutable entity visibility updated from script overrides.
    visibility: &'a mut Visibility,
}

impl<'a> DynamicLinkTarget<'a> {
    /// Builds one target view from a spawned section's mutable components.
    fn new(
        mesh: &'a Mesh3d,
        transform: &'a mut Transform,
        visibility: &'a mut Visibility,
        bound: &'a mut ObjectCullBound,
    ) -> Self {
        Self {
            mesh,
            transform,
            visibility,
            bound,
        }
    }
}

/// Resolves one batch's visibility from script hiding and firing flash state.
fn dynamic_section_visible(hidden: bool, muzzle_flash: bool, firing_flash: bool) -> bool {
    !hidden && (!muzzle_flash || firing_flash)
}

/// Applies one placement update to one spawned batch entity.
fn apply_link_update(
    link: &DynamicSectionLink,
    update: &DynamicPlacementUpdate,
    visible: bool,
    mut target: DynamicLinkTarget<'_>,
    meshes: &mut Assets<Mesh>,
) {
    update_link_visibility(&mut target, visible);
    update_link_transform(&mut target, link, link.display_transform(update));

    update_mesh_geometry(link, target.mesh, update, meshes);
}

impl DynamicSectionLink {
    /// Selects the primary or replica transform for this spawned copy.
    fn display_transform(&self, update: &DynamicPlacementUpdate) -> igix_world::SceneTransform {
        if self.copy_index == 0 {
            return update.transform;
        }

        update
            .replicas
            .get(self.copy_index - 1)
            .copied()
            .unwrap_or(update.transform)
    }
}

/// Applies visibility changes for one dynamic link target.
fn update_link_visibility(target: &mut DynamicLinkTarget<'_>, visible: bool) {
    let next_visibility = if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    if *target.visibility != next_visibility {
        *target.visibility = next_visibility;
    }
}

/// Applies transform and local culling-bound changes for one dynamic link.
fn update_link_transform(
    target: &mut DynamicLinkTarget<'_>,
    link: &DynamicSectionLink,
    sampled: igix_world::SceneTransform,
) {
    let next_transform = bevy_transform(sampled);
    let transform = &mut *target.transform;

    if *transform != next_transform {
        *transform = next_transform;
    }

    let center = transform.transform_point(link.position.local_center);

    if target.bound.center != center || target.bound.radius != link.position.local_radius {
        target.bound.center = center;
        target.bound.radius = link.position.local_radius;
    }
}

/// Replaces one animated batch mesh's posed position and normal attributes.
fn update_mesh_geometry(
    link: &DynamicSectionLink,
    mesh: &Mesh3d,
    update: &DynamicPlacementUpdate,
    meshes: &mut Assets<Mesh>,
) {
    if update.sections.is_empty() && update.section_normals.is_empty() {
        return;
    }

    let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
        return;
    };
    let mut positions = Vec::new();
    let mut tangents = Vec::new();

    for &section_index in &link.section_indices {
        if let Some(section) = update.sections.get(section_index) {
            positions.extend(
                section
                    .iter()
                    .map(|position| [position.x, position.y, position.z]),
            );
        }

        if let Some(section) = update.section_normals.get(section_index) {
            tangents.extend(
                section
                    .iter()
                    .map(|normal| [normal.x, normal.y, normal.z, 0.0]),
            );
        }
    }

    if !positions.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    }

    if !tangents.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    }
}

#[cfg(test)]
mod tests {
    use super::dynamic_section_visible;

    #[test]
    fn muzzle_flash_batches_require_unhidden_firing_state() {
        assert!(dynamic_section_visible(false, false, false));
        assert!(!dynamic_section_visible(true, false, true));
        assert!(!dynamic_section_visible(false, true, false));
        assert!(dynamic_section_visible(false, true, true));
        assert!(!dynamic_section_visible(true, true, true));
    }
}
