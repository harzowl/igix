//! Spawning for toggleable selectable object model variant entities.

use bevy::{
    image::Image,
    math::Vec3,
    mesh::Mesh,
    prelude::{Entity, Handle, Mesh3d, MeshMaterial3d, Transform, Visibility},
};
use igix_world::BlendMode;

use crate::dynamic::bevy_transform;
use crate::material::ModelMaterial;
use crate::scene::data::DynamicBatchPlan;
use crate::scene::{PresentationVariantPlan, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::{BreakableVisual, ObjectCullBound, PresentationVariant};

/// Shared asset references used while spawning one presentation variant.
struct VariantFrame<'a> {
    /// Scene plan providing lighting and atlas metadata.
    plan: &'a ScenePlan,

    /// Raw task index owning the presentation object.
    raw_task_index: usize,

    /// Model instance index within the owning raw task.
    model_instance_index: usize,

    /// Authored attachment record path from the root model.
    attachment_path: &'a [usize],

    /// Mesh handles indexed by plan mesh index.
    meshes: &'a [Handle<Mesh>],

    /// Image handles indexed by plan texture index.
    images: &'a [Handle<Image>],

    /// Model base-texture atlas handle.
    atlas: &'a Handle<Image>,
}

/// One spawned variant batch placement transform and culling data.
#[derive(Clone, Copy)]
struct VariantPlacement {
    /// Initial placement transform.
    transform: Transform,

    /// Initial visibility selected from variant state.
    visibility: Visibility,

    /// Render-local culling sphere centre.
    center: Vec3,
}

/// Mesh and material handles resolved for one local model batch.
pub(crate) struct BatchGeometryHandles {
    /// Mesh asset handle from the batch plan.
    pub(crate) mesh: Handle<Mesh>,

    /// Newly allocated local model material handle.
    pub(crate) material: Handle<ModelMaterial>,
}

impl SpawnContext<'_, '_> {
    /// Allocates one local model material for a batch plan.
    pub(crate) fn local_batch_material(
        &mut self,
        plan: &ScenePlan,
        batch: &DynamicBatchPlan,
        atlas: &Handle<Image>,
        images: &[Handle<Image>],
    ) -> Handle<ModelMaterial> {
        self.add_model_material(plan, batch.state, batch.lightmapped, atlas.clone(), images)
    }

    /// Resolves one batch mesh handle and newly allocated local material.
    pub(crate) fn batch_geometry_handles(
        &mut self,
        plan: &ScenePlan,
        batch: &DynamicBatchPlan,
        atlas: &Handle<Image>,
        images: &[Handle<Image>],
        meshes: &[Handle<Mesh>],
    ) -> Option<BatchGeometryHandles> {
        let mesh = meshes.get(batch.mesh_index)?;
        let material = self.local_batch_material(plan, batch, atlas, images);

        Some(BatchGeometryHandles {
            mesh: mesh.clone(),
            material,
        })
    }

    /// Spawns all presentation variant and breakable model batch entities.
    pub(crate) fn spawn_model_entities(
        &mut self,
        plan: &ScenePlan,
        images: &[Handle<Image>],
        meshes: &[Handle<Mesh>],
    ) -> Vec<SpriteBatchInit> {
        let Some(atlas) = images.get(plan.model_atlas_index) else {
            return Vec::new();
        };
        let mut sprites = Vec::new();

        for object in &plan.model_placements.presentation_objects {
            let frame = VariantFrame {
                plan,
                raw_task_index: object.raw_task_index,
                model_instance_index: object.model_instance_index,
                attachment_path: &object.attachment_path,
                meshes,
                images,
                atlas,
            };

            for variant in &object.variants {
                spawn_variant(self, &frame, variant, &mut sprites);
            }
        }

        self.spawn_breakable_models(plan, atlas, images, meshes, &mut sprites);

        sprites
    }

    /// Spawns all local-space batch entities for destructible breakable placements.
    fn spawn_breakable_models(
        &mut self,
        plan: &ScenePlan,
        atlas: &Handle<Image>,
        images: &[Handle<Image>],
        meshes: &[Handle<Mesh>],
        sprites: &mut Vec<SpriteBatchInit>,
    ) {
        for object in &plan.model_placements.breakable_objects {
            let transform = bevy_transform(object.initial_transform);
            let center = transform.transform_point(object.local_center);

            for batch in &object.batches {
                let Some(handles) = self.batch_geometry_handles(plan, batch, atlas, images, meshes)
                else {
                    continue;
                };
                let entity = self
                    .commands
                    .spawn((
                        Mesh3d(handles.mesh.clone()),
                        MeshMaterial3d(handles.material),
                        transform,
                        Visibility::Visible,
                        ObjectCullBound {
                            center,
                            radius: object.local_radius,
                        },
                        BreakableVisual {
                            placement_index: object.placement_index,
                            active: true,
                        },
                    ))
                    .id();

                collect_variant_sprite(self, &handles.mesh, entity, batch.state.blend, sprites);
            }
        }
    }
}

/// Spawns every local-space batch belonging to one selectable model variant.
fn spawn_variant(
    context: &mut SpawnContext<'_, '_>,
    frame: &VariantFrame<'_>,
    variant: &PresentationVariantPlan,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let transform = bevy_transform(variant.initial_transform);
    let placement = VariantPlacement {
        transform,
        visibility: variant_visibility(variant.active_initially),
        center: transform.transform_point(variant.local_center),
    };

    for batch in &variant.batches {
        let Some(handles) = context.batch_geometry_handles(
            frame.plan,
            batch,
            frame.atlas,
            frame.images,
            frame.meshes,
        ) else {
            continue;
        };
        let entity = spawn_variant_entity(
            context,
            frame,
            variant,
            placement,
            handles.mesh.clone(),
            handles.material,
        );

        collect_variant_sprite(context, &handles.mesh, entity, batch.state.blend, sprites);
    }
}

/// Selects initial visibility for one presentation variant.
fn variant_visibility(active: bool) -> Visibility {
    if active {
        Visibility::Visible
    } else {
        Visibility::Hidden
    }
}

/// Spawns one presentation variant batch entity with its cull bound and tag.
fn spawn_variant_entity(
    context: &mut SpawnContext<'_, '_>,
    frame: &VariantFrame<'_>,
    variant: &PresentationVariantPlan,
    placement: VariantPlacement,
    mesh: Handle<Mesh>,
    material: Handle<ModelMaterial>,
) -> Entity {
    context
        .commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            placement.transform,
            placement.visibility,
            ObjectCullBound {
                center: placement.center,
                radius: variant.local_radius,
            },
            PresentationVariant {
                raw_task_index: frame.raw_task_index,
                model_instance_index: frame.model_instance_index,
                attachment_path: frame.attachment_path.to_vec(),
                model_name: variant.model_name.clone(),
                active: variant.active_initially,
            },
        ))
        .id()
}

/// Registers alpha-blended presentation variant batches for sprite sorting.
fn collect_variant_sprite(
    context: &SpawnContext<'_, '_>,
    mesh: &Handle<Mesh>,
    entity: Entity,
    blend: BlendMode,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    if blend == BlendMode::AlphaBlend
        && let Some(init) = context.sprite_batch_init(mesh.clone(), entity, false)
    {
        sprites.push(init);
    }
}
