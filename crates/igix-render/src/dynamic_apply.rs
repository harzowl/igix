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
        let visible = !hidden_indices.contains(&section.link.position.placement_index);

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

    let pose = pose_for_level(link.level_index, update);

    update_mesh_geometry(link, target.mesh, pose.sections, pose.normals, meshes);
}

/// Borrowed posed section buffers for one selected LOD level.
struct PosedBuffers<'a> {
    /// Posed vertex positions per model section.
    sections: &'a [Vec<igix_core::RenderPosition>],

    /// Posed vertex normals per model section.
    normals: &'a [Vec<igix_world::SceneNormal>],
}

/// Selects the posed section buffers matching one spawned LOD level.
fn pose_for_level(level_index: usize, update: &DynamicPlacementUpdate) -> PosedBuffers<'_> {
    if level_index == 0 {
        return PosedBuffers {
            sections: &update.sections,
            normals: &update.section_normals,
        };
    }

    update
        .lod_poses
        .iter()
        .find(|pose| pose.level_index == level_index)
        .map_or(
            PosedBuffers {
                sections: &[],
                normals: &[],
            },
            |pose| PosedBuffers {
                sections: &pose.sections,
                normals: &pose.section_normals,
            },
        )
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
    sections: &[Vec<igix_core::RenderPosition>],
    section_normals: &[Vec<igix_world::SceneNormal>],
    meshes: &mut Assets<Mesh>,
) {
    if sections.is_empty() && section_normals.is_empty() {
        return;
    }

    let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
        return;
    };
    let mut positions = Vec::new();
    let mut tangents = Vec::new();

    for &section_index in &link.section_indices {
        if let Some(section) = sections.get(section_index) {
            positions.extend(
                section
                    .iter()
                    .map(|position| [position.x, position.y, position.z]),
            );
        }

        if let Some(section) = section_normals.get(section_index) {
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
