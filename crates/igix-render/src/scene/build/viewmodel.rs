//! Camera-relative first-person hand and weapon mesh planning.

use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{
    BlendMode, ModelMesh, ModelMeshSection, SceneNormal, TextureCoordinate, WorldScene,
};

use crate::mesh::model_batch_mesh;
use crate::scene::build::batch::make_batch_vertex;
use crate::scene::build::images::TextureTable;
use crate::scene::data::{ViewModelBatchPlan, ViewModelPlan};

/// Builds first-person hand and weapon batches in camera-local space.
///
/// World assembly already poses the hand mesh and places the weapon at the
/// recovered HumanView weapon bone, so both meshes stay in camera-local
/// coordinates and inherit the active camera transform each frame.
pub(crate) fn build_view_model(
    world: &WorldScene,
    textures: &TextureTable,
    meshes: &mut Vec<Mesh>,
) -> ViewModelPlan {
    let mut plan = ViewModelPlan::default();

    if let Some(hand) = &world.view_model.hand {
        append_part(hand, textures, meshes, true, &mut plan);
    }

    if let Some(weapon) = &world.view_model.weapon {
        append_part(weapon, textures, meshes, false, &mut plan);
    }

    plan
}

/// Appends all visible sections of one view-model part into camera-local meshes.
fn append_part(
    mesh: &ModelMesh,
    textures: &TextureTable,
    meshes: &mut Vec<Mesh>,
    unlit: bool,
    plan: &mut ViewModelPlan,
) {
    for section in &mesh.sections {
        let Some(batch_mesh) = build_section_mesh(section, textures) else {
            continue;
        };
        let mesh_index = meshes.len();
        let mut state = section.draw_state;

        if unlit {
            state.lighting_enabled = false;
        }

        state.fog_enabled = false;

        meshes.push(batch_mesh);
        plan.batches.push(ViewModelBatchPlan { mesh_index, state });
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
        let position = RenderPosition {
            x: vertex.position.x,
            y: vertex.position.y,
            z: vertex.position.z,
        };

        vertices.push(make_batch_vertex(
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
