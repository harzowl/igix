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
use crate::scene::{PresentationVariantPlan, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::{ObjectCullBound, PresentationVariant};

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

impl SpawnContext<'_, '_> {
    /// Spawns all batch entities for every selectable presentation model variant.
    pub(crate) fn spawn_presentation_models(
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

        sprites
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
        let Some(mesh) = frame.meshes.get(batch.mesh_index) else {
            continue;
        };
        let material = context.add_model_material(
            frame.plan,
            batch.state,
            batch.lightmapped,
            batch.object_lighting,
            frame.atlas.clone(),
            frame.images,
        );
        let entity =
            spawn_variant_entity(context, frame, variant, placement, mesh.clone(), material);

        collect_variant_sprite(context, mesh, entity, batch.state.blend, sprites);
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
