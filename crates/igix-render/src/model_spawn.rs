//! Static model batch and view-model entity spawning helpers.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{Entity, Handle, Mesh3d, MeshMaterial3d, Transform, Visibility};
use igix_world::BlendMode;

use crate::scene::{ModelBatchPlan, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::ObjectCullBound;
use crate::transient_models::{
    TransientModelBatchHandles, TransientModelHandles, TransientModelLibrary,
};

impl SpawnContext<'_, '_> {
    /// Spawns camera-relative first-person hand and weapon batches.
    pub(crate) fn spawn_view_model(
        &mut self,
        plan: &ScenePlan,
        mesh_handles: &[Handle<Mesh>],
        image_handles: &[Handle<Image>],
    ) {
        let texture = &image_handles[plan.model_atlas_index];

        for variant in &plan.view_model.variants {
            let variant_visibility = if variant.active_initially {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };

            for batch in &variant.batches {
                let mesh = &mesh_handles[batch.mesh_index];
                let material = self.add_model_material(
                    plan,
                    batch.state,
                    false,
                    texture.clone(),
                    image_handles,
                );
                let entity = self.spawn_model_entity(mesh.clone(), material);
                let visibility = if batch.muzzle_flash {
                    Visibility::Hidden
                } else {
                    variant_visibility
                };

                self.commands.entity(entity).insert((
                    crate::systems::ViewModelTarget,
                    RenderLayers::layer(crate::systems::VIEW_MODEL_RENDER_LAYER),
                    NoFrustumCulling,
                    crate::systems::ViewModelWeapon {
                        weapon_id: variant.weapon_id,
                        active: variant.active_initially,
                        clip_id: None,
                        clip_loops: false,
                        clip_serial: 0,
                        vertical_offset_metres: 0.0,
                        aim_x_radians: 0.0,
                        aim_z_radians: 0.0,
                    },
                    crate::systems::ViewModelBatchLink {
                        weapon_id: variant.weapon_id,
                        part: batch.part,
                        section_index: batch.section_index,
                        muzzle_flash: batch.muzzle_flash,
                    },
                    visibility,
                ));
            }
        }
    }

    /// Builds runtime mesh and material handles for loaded effect models.
    pub(crate) fn build_transient_model_library(
        &mut self,
        plan: &ScenePlan,
        meshes: &[Handle<Mesh>],
        images: &[Handle<Image>],
    ) -> TransientModelLibrary {
        let Some(atlas) = images.get(plan.model_atlas_index) else {
            return TransientModelLibrary::default();
        };
        let mut library = TransientModelLibrary::default();

        for model in &plan.model_placements.effect_models {
            let mut batches = Vec::with_capacity(model.batches.len());

            for batch in &model.batches {
                let Some(mesh) = meshes.get(batch.mesh_index) else {
                    continue;
                };
                let material = self.add_model_material(
                    plan,
                    batch.state,
                    batch.lightmapped,
                    atlas.clone(),
                    images,
                );

                batches.push(TransientModelBatchHandles {
                    mesh: mesh.clone(),
                    material,
                });
            }

            if !batches.is_empty() {
                library.models.push(TransientModelHandles {
                    model_name: model.model_name.clone(),
                    batches,
                });
            }
        }

        library
    }

    /// Spawns one shared model mesh entity with baseline transform and visibility.
    fn spawn_model_entity(
        &mut self,
        mesh: Handle<Mesh>,
        material: Handle<crate::material::ModelMaterial>,
    ) -> Entity {
        self.commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::default(),
                Visibility::default(),
            ))
            .id()
    }

    /// Spawns one world-space entity per merged model material batch.
    pub(crate) fn spawn_model_batches(
        &mut self,
        plan: &ScenePlan,
        meshes: &[Handle<Mesh>],
        images: &[Handle<Image>],
    ) -> Vec<SpriteBatchInit> {
        let mut sprites = Vec::new();

        for batch in &plan.model_batches {
            spawn_model_batch(self, plan, batch, meshes, images, &mut sprites);
        }

        sprites
    }
}

/// Creates the shared material and mesh entity for one static model batch.
fn spawn_model_batch(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    batch: &ModelBatchPlan,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let Some(mesh) = meshes.get(batch.mesh_index) else {
        return;
    };
    let Some(texture) = images.get(plan.model_atlas_index) else {
        return;
    };
    let material = context.add_model_material(
        plan,
        batch.state,
        batch.lightmapped,
        texture.clone(),
        images,
    );
    let entity = context.spawn_model_entity(mesh.clone(), material);

    context.commands.entity(entity).insert(ObjectCullBound {
        center: batch.cull_center,
        radius: batch.cull_radius,
    });

    if batch.state.blend == BlendMode::AlphaBlend
        && let Some(init) = context.sprite_batch_init(mesh.clone(), entity, false)
    {
        sprites.push(init);
    }
}
