//! Camera-relative first-person hand and weapon mesh planning.

use bevy::mesh::Mesh;
use igix_world::{
    BlendMode, ModelMesh, ModelMeshSection, SceneNormal, TextureCoordinate, WorldScene,
};

use crate::mesh::{ModelBatchVertex, model_batch_mesh};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{
    ViewModelBatchPart, ViewModelBatchPlan, ViewModelPlan, ViewModelVariantPlan,
    projected_view_model_position,
};

impl ViewModelPlan {
    /// Builds first-person hand and weapon batches in camera-local space.
    ///
    /// World assembly already poses the hand mesh and places the weapon at the
    /// recovered HumanView weapon bone, so both meshes stay in camera-local
    /// coordinates and inherit the active camera transform each frame.
    pub(crate) fn build(
        world: &WorldScene,
        textures: &TextureTable,
        meshes: &mut Vec<Mesh>,
    ) -> Self {
        let mut plan = Self::default();

        for variant in &world.presentation.view_model.variants {
            let mut batches = Vec::new();
            let active_initially = plan.variants.is_empty();

            append_part(
                &variant.hand,
                ViewModelBatchPart::Hand,
                textures,
                meshes,
                &mut batches,
            );
            append_part(
                &variant.weapon,
                ViewModelBatchPart::Weapon,
                textures,
                meshes,
                &mut batches,
            );

            for (index, part) in variant.parts.iter().enumerate() {
                append_part(
                    &part.mesh,
                    ViewModelBatchPart::WeaponPart { index },
                    textures,
                    meshes,
                    &mut batches,
                );
            }

            if batches.is_empty() {
                continue;
            }

            plan.variants.push(ViewModelVariantPlan {
                weapon_id: variant.weapon_id,
                active_initially,
                batches,
                source: std::sync::Arc::new(variant.clone()),
            });
        }

        plan
    }
}

/// Appends all visible sections of one view-model part into camera-local meshes.
fn append_part(
    mesh: &ModelMesh,
    part: ViewModelBatchPart,
    textures: &TextureTable,
    meshes: &mut Vec<Mesh>,
    batches: &mut Vec<ViewModelBatchPlan>,
) {
    for (section_index, section) in mesh.sections.iter().enumerate() {
        let Some(batch_mesh) = build_section_mesh(section, textures) else {
            continue;
        };
        let mesh_index = meshes.len();
        let mut state = section.draw_state;

        state.fog_enabled = false;

        meshes.push(batch_mesh);
        batches.push(ViewModelBatchPlan {
            mesh_index,
            state,
            part,
            section_index,
            muzzle_flash: !matches!(part, ViewModelBatchPart::Hand)
                && section.draw_state.blend == BlendMode::Additive,
        });
    }
}

/// Converts one view-model section into a camera-local Bevy mesh.
fn build_section_mesh(section: &ModelMeshSection, textures: &TextureTable) -> Option<Mesh> {
    if section.vertices.is_empty() || section.indices.is_empty() {
        return None;
    }

    let atlas = textures.model_atlas_uv(section.texture_index);
    let mut vertices = Vec::with_capacity(section.vertices.len());

    for vertex in &section.vertices {
        let colour = vertex.colour;
        let secondary_uv = if section.draw_state.blend == BlendMode::AlphaBlend {
            TextureCoordinate { u: -1.0, v: -1.0 }
        } else {
            TextureCoordinate::zero()
        };
        let normal = SceneNormal {
            x: vertex.normal.x,
            y: vertex.normal.y,
            z: vertex.normal.z,
        };
        let position = projected_view_model_position(vertex.position);

        vertices.push(ModelBatchVertex::new(
            position,
            normal,
            atlas,
            vertex.uv,
            secondary_uv,
            colour,
        ));
    }

    Some(model_batch_mesh(&vertices, &section.indices))
}

#[cfg(test)]
mod tests {
    use igix_core::RenderPosition;

    use crate::scene::data::projected_view_model_position;
    use crate::tests::approx;

    const VIEW_MODEL_PROJECTION_SCALE: f32 = 1.0 / 0.577_350_26;

    #[test]
    fn view_model_projection_matches_retail_thirty_degree_half_field() {
        let projected = projected_view_model_position(RenderPosition {
            x: 0.1,
            y: -0.2,
            z: -0.4,
        });
        assert!(approx(projected.x, 0.1 * VIEW_MODEL_PROJECTION_SCALE));
        assert!(approx(projected.y, -0.2 * VIEW_MODEL_PROJECTION_SCALE));
        assert!(approx(projected.z, -0.4));
    }
}
