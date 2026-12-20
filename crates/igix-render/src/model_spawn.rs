//! Static model batch and view-model entity spawning helpers.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{Entity, Handle, Mesh3d, MeshMaterial3d, Transform, Visibility};
use igix_world::BlendMode;

use crate::dynamic::add_model_material;
use crate::scene::{ModelBatchPlan, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::ObjectCullBound;

/// Spawns camera-relative first-person hand and weapon batches.
pub(crate) fn spawn_view_model(
    context: &mut SpawnContext<'_, '_>,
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
            let material = add_model_material(
                context,
                plan,
                batch.state,
                false,
                texture.clone(),
                image_handles,
            );
            let entity = spawn_model_entity(context, mesh.clone(), material);

            context.commands.entity(entity).insert((
                crate::systems::ViewModelTarget,
                NoFrustumCulling,
                crate::systems::ViewModelWeapon {
                    weapon_id: variant.weapon_id,
                    active: variant.active_initially,
                },
                visibility,
            ));
        }
    }
}

/// Spawns one shared model mesh entity with baseline transform and visibility.
fn spawn_model_entity(
    context: &mut SpawnContext<'_, '_>,
    mesh: Handle<Mesh>,
    material: Handle<crate::material::ModelMaterial>,
) -> Entity {
    context
        .commands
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
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) -> Vec<SpriteBatchInit> {
    let mut sprites = Vec::new();

    for batch in &plan.model_batches {
        spawn_model_batch(context, plan, batch, meshes, images, &mut sprites);
    }

    sprites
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
    let material = add_model_material(
        context,
        plan,
        batch.state,
        batch.lightmapped,
        texture.clone(),
        images,
    );
    let entity = spawn_model_entity(context, mesh.clone(), material);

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
