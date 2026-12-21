//! Camera-relative first-person hand and weapon mesh planning.

use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{
    BlendMode, ModelMesh, ModelMeshSection, SceneNormal, TextureCoordinate, WorldScene,
};

use crate::mesh::{ModelBatchVertex, model_batch_mesh};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{ViewModelBatchPlan, ViewModelPlan, ViewModelVariantPlan};

/// Recovered HumanCamera projection width (`tan(45 degrees)`) for the world.
const WORLD_PROJECTION_WIDTH: f32 = 1.0;

/// Recovered HumanView projection width (`tan(30 degrees)`), stored in the
/// HumanView weapon block at `+0x1e8`, copied onto the camera task at `+0xdc`
/// and applied by the retail rigid view-model projection override.
const HUMAN_VIEW_PROJECTION_WIDTH: f32 = 0.577_350_26;

/// Camera-local lateral scale that turns the world projection width into the
/// narrower retail HumanView projection width.
const VIEW_MODEL_PROJECTION_SCALE: f32 = WORLD_PROJECTION_WIDTH / HUMAN_VIEW_PROJECTION_WIDTH;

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

            append_part(&variant.hand, textures, meshes, &mut batches);
            append_part(&variant.weapon, textures, meshes, &mut batches);

            if batches.is_empty() {
                continue;
            }

            plan.variants.push(ViewModelVariantPlan {
                weapon_id: variant.weapon_id,
                active_initially,
                batches,
            });
        }

        plan
    }
}

/// Appends all visible sections of one view-model part into camera-local meshes.
fn append_part(
    mesh: &ModelMesh,
    textures: &TextureTable,
    meshes: &mut Vec<Mesh>,
    batches: &mut Vec<ViewModelBatchPlan>,
) {
    for section in &mesh.sections {
        let Some(batch_mesh) = build_section_mesh(section, textures) else {
            continue;
        };
        let mesh_index = meshes.len();
        let mut state = section.draw_state;

        state.fog_enabled = false;

        meshes.push(batch_mesh);
        batches.push(ViewModelBatchPlan { mesh_index, state });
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
        let position = projected_position(vertex.position);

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

/// Applies the recovered HumanView projection width to one camera-local point.
///
/// Widening camera-local X/Y coordinates about the view axis by the projection
/// width ratio is equivalent to the retail projection-context override that
/// narrows `width` from `tan(45 deg)` to `tan(30 deg)` while leaving Z intact.
fn projected_position(position: RenderPosition) -> RenderPosition {
    RenderPosition {
        x: position.x * VIEW_MODEL_PROJECTION_SCALE,
        y: position.y * VIEW_MODEL_PROJECTION_SCALE,
        z: position.z,
    }
}

#[cfg(test)]
mod tests {
    use igix_core::RenderPosition;

    use crate::tests::approx;

    use super::{VIEW_MODEL_PROJECTION_SCALE, projected_position};

    #[test]
    fn view_model_projection_matches_retail_thirty_degree_half_field() {
        assert!(approx(VIEW_MODEL_PROJECTION_SCALE, 1.0 / 0.577_350_26));

        let projected = projected_position(RenderPosition {
            x: 0.1,
            y: -0.2,
            z: -0.4,
        });
        assert!(approx(projected.x, 0.1 * VIEW_MODEL_PROJECTION_SCALE));
        assert!(approx(projected.y, -0.2 * VIEW_MODEL_PROJECTION_SCALE));
        assert!(approx(projected.z, -0.4));
    }
}
