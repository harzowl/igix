//! Static model batch and view-model entity spawning helpers.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{Entity, Handle, Mesh3d, MeshMaterial3d, Transform, Visibility};
use igix_world::BlendMode;

use crate::dynamic::bevy_transform;
use crate::scene::{LodPlacementPlan, ModelBatchPlan, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::{LodVariant, ObjectCullBound};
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
            let visibility = if variant.active_initially {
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
                    igix_world::PlacementLightingEffect::default(),
                    texture.clone(),
                    image_handles,
                );
                let entity = self.spawn_model_entity(mesh.clone(), material);

                self.commands.entity(entity).insert((
                    crate::systems::ViewModelTarget,
                    NoFrustumCulling,
                    crate::systems::ViewModelWeapon {
                        weapon_id: variant.weapon_id,
                        active: variant.active_initially,
                        clip_id: None,
                    },
                    crate::systems::ViewModelBatchLink {
                        weapon_id: variant.weapon_id,
                        part: batch.part,
                        section_index: batch.section_index,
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
                    igix_world::PlacementLightingEffect::default(),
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

    /// Spawns switchable entity batches for every static placement with LODs.
    pub(crate) fn spawn_lod_placements(
        &mut self,
        assets: LodSpawnAssets<'_>,
    ) -> Vec<SpriteBatchInit> {
        let Some(atlas) = assets.images.get(assets.plan.model_atlas_index) else {
            return Vec::new();
        };
        let mut sprites = Vec::new();

        for placement in &assets.plan.model_placements.lod_placements {
            spawn_lod_placement(self, assets, placement, atlas, &mut sprites);
        }

        sprites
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

/// Shared scene asset handles used while spawning LOD placement batches.
#[derive(Clone, Copy)]
pub(crate) struct LodSpawnAssets<'a> {
    /// Scene plan owning LOD placement descriptors and lighting state.
    pub(crate) plan: &'a ScenePlan,

    /// Mesh handles indexed by plan mesh index.
    pub(crate) meshes: &'a [Handle<Mesh>],

    /// Image handles for model material atlas lookup.
    pub(crate) images: &'a [Handle<Image>],
}

/// Spawns all LOD level batches for one static placement.
fn spawn_lod_placement(
    context: &mut SpawnContext<'_, '_>,
    assets: LodSpawnAssets<'_>,
    placement: &LodPlacementPlan,
    atlas: &Handle<Image>,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let transform = bevy_transform(placement.initial_transform);

    for level in &placement.levels {
        let visibility = if level.level_index == 0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        let bound_center = transform.transform_point(level.local_center);

        for batch in &level.batches {
            spawn_lod_batch(
                context,
                assets,
                placement,
                level,
                batch,
                LodBatchFrame {
                    atlas,
                    transform,
                    visibility,
                    bound_center,
                },
                sprites,
            );
        }
    }
}

/// Shared spawn inputs for one LOD level batch entity.
struct LodBatchFrame<'a> {
    /// Model base-texture atlas handle.
    atlas: &'a Handle<Image>,

    /// Placement transform applied to every LOD level.
    transform: Transform,

    /// Initial visibility for the level.
    visibility: Visibility,

    /// World-space culling and selection centre for the level.
    bound_center: bevy::math::Vec3,
}

/// Spawns one LOD level batch entity with selection and culling metadata.
fn spawn_lod_batch(
    context: &mut SpawnContext<'_, '_>,
    assets: LodSpawnAssets<'_>,
    placement: &LodPlacementPlan,
    level: &crate::scene::LodLevelPlan,
    batch: &crate::scene::data::DynamicBatchPlan,
    frame: LodBatchFrame<'_>,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let Some(mesh) = assets.meshes.get(batch.mesh_index) else {
        return;
    };
    let material = context.add_model_material(
        assets.plan,
        batch.state,
        batch.lightmapped,
        batch.object_lighting,
        frame.atlas.clone(),
        assets.images,
    );
    let entity = context
        .commands
        .spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            frame.transform,
            frame.visibility,
            ObjectCullBound {
                center: frame.bound_center,
                radius: placement.object_radius,
            },
            LodVariant {
                raw_task_index: placement.raw_task_index,
                model_name: placement.model_name.clone(),
                category: placement.category,
                level_index: level.level_index,
            },
        ))
        .id();

    collect_static_sprite(context, batch.state.blend, mesh, entity, sprites);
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
        batch.object_lighting,
        texture.clone(),
        images,
    );
    let entity = context.spawn_model_entity(mesh.clone(), material);

    context.commands.entity(entity).insert(ObjectCullBound {
        center: batch.cull_center,
        radius: batch.cull_radius,
    });

    collect_static_sprite(context, batch.state.blend, mesh, entity, sprites);
}

/// Registers one alpha-blended static model batch for sprite sorting.
fn collect_static_sprite(
    context: &SpawnContext<'_, '_>,
    blend: BlendMode,
    mesh: &Handle<Mesh>,
    entity: Entity,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    if blend != BlendMode::AlphaBlend {
        return;
    }

    if let Some(init) = context.sprite_batch_init(mesh.clone(), entity, false) {
        sprites.push(init);
    }
}
