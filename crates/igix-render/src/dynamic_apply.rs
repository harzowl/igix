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
        let Ok(index) = updates.binary_search_by_key(&section.link.placement_index, |update| {
            update.placement_index
        }) else {
            continue;
        };
        let visible = !hidden_indices.contains(&section.link.placement_index);

        apply_link_update(
            section.link,
            &updates[index],
            visible,
            DynamicLinkTarget {
                mesh: section.mesh,
                transform: &mut section.transform,
                bound: &mut section.bound,
                visibility: &mut section.visibility,
            },
            meshes,
        );
    }
}

/// Runtime entity components updated for one dynamic placement batch.
struct DynamicLinkTarget<'a> {
    /// Spawned batch mesh reference.
    mesh: &'a Mesh3d,

    /// Mutable entity transform updated from the placement.
    transform: &'a mut Transform,

    /// Mutable culling bounds updated from the placement.
    bound: &'a mut ObjectCullBound,

    /// Mutable entity visibility updated from script overrides.
    visibility: &'a mut Visibility,
}

/// Applies one placement update to one spawned batch entity.
fn apply_link_update(
    link: &DynamicSectionLink,
    update: &DynamicPlacementUpdate,
    visible: bool,
    target: DynamicLinkTarget<'_>,
    meshes: &mut Assets<Mesh>,
) {
    let next_visibility = if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    if *target.visibility != next_visibility {
        *target.visibility = next_visibility;
    }

    let next_transform = bevy_transform(update.transform);

    if *target.transform != next_transform {
        *target.transform = next_transform;
    }

    let center = target.transform.transform_point(link.local_center);

    if target.bound.center != center || target.bound.radius != link.local_radius {
        target.bound.center = center;
        target.bound.radius = link.local_radius;
    }

    update_mesh_geometry(link, target.mesh, update, meshes);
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
