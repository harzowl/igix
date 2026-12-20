//! Per-frame updates for animated characters and moving placements.

use std::collections::HashMap;

use bevy::asset::Assets;
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::prelude::{
    Component, Handle, Local, Mesh3d, MeshMaterial3d, Quat, Query, Res, ResMut, Resource, Time,
    Transform, Vec3, Visibility,
};
use igix_core::RenderPosition;
use igix_world::{
    BlendMode, CharacterOverride, DynamicPlacementUpdate, SceneDirection, SceneDynamics,
    SceneTransform,
};

use crate::camera::CameraSnapshot;
use crate::material::ModelMaterial;
use crate::scene::{DynamicPlacementPlan, RenderSceneData, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::{CameraTracking, ObjectCullBound, object_is_visible};
use crate::task_pose::{DynamicTaskPoses, publish_task_poses};

/// Marker linking one spawned batch entity to its dynamic placement.
#[derive(Component, Debug, Clone)]
pub(crate) struct DynamicSectionLink {
    /// Index into `WorldScene::placements`.
    pub placement_index: usize,

    /// Runtime model section indices concatenated into this batch.
    pub section_indices: Vec<usize>,

    /// Model-local culling sphere centre.
    pub local_center: Vec3,

    /// Model-local culling sphere radius.
    pub local_radius: f32,
}

/// Selectable animation, position, facing and clip state for one dynamic character.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CharacterAnimationSelection {
    /// Raw mission task index owning this placement.
    pub raw_task_index: usize,

    /// Overridden animation clip id, or `None` for authored playback.
    pub clip_id: Option<i32>,

    /// Render-local gameplay translation overriding authored patrol travel.
    pub translation: Option<RenderPosition>,

    /// Horizontal gameplay facing direction overriding authored rotation.
    pub facing: Option<SceneDirection>,

    /// Grounded placement height preserved when gameplay supplies horizontal motion.
    pub base_y: f32,
}

/// Runtime clock and dynamics data used by the per-frame update system.
#[derive(Resource, Debug, Clone, Default)]
pub(crate) struct DynamicRenderState {
    /// Immutable dynamic scene data copied from the world scene.
    pub dynamics: SceneDynamics,

    /// Accumulated runtime time in seconds.
    pub time_seconds: f32,

    /// Model-local culling spheres keyed by dynamic placement index.
    pub bounds: HashMap<usize, (Vec3, f32)>,

    /// Raw mission task index keyed by dynamic placement index.
    pub placement_tasks: HashMap<usize, usize>,
}

/// Advances dynamic time, samples transforms/poses and updates spawned entities.
pub(crate) fn update_dynamic_scene(
    time: Res<Time>,
    mut state: ResMut<DynamicRenderState>,
    mut task_poses: ResMut<DynamicTaskPoses>,
    tracking: Res<CameraTracking>,
    mut overrides: Local<HashMap<usize, CharacterOverride>>,
    mut sections: Query<(
        &DynamicSectionLink,
        &Mesh3d,
        &mut Transform,
        &mut ObjectCullBound,
        Option<&CharacterAnimationSelection>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let _span = tracing::trace_span!("dynamic_scene_update").entered();
    advance_dynamic_clock(&mut state, time.delta_secs());

    overrides.clear();

    for (link, _, _, _, selection) in sections.iter() {
        if let Some(selection) = selection {
            let override_state = overrides.entry(link.placement_index).or_default();

            override_state.clip_id = selection.clip_id;
            override_state.translation = selection.translation;
            override_state.facing = selection.facing;
        }
    }

    let updates = {
        let _span = tracing::trace_span!("dynamic_sample").entered();

        sample_dynamic_updates(
            &state.dynamics,
            &state.bounds,
            state.time_seconds,
            &tracking.snapshot,
            &overrides,
        )
    };

    publish_task_poses(&updates, &state.placement_tasks, &mut task_poses);

    {
        let _span = tracing::trace_span!("dynamic_apply").entered();

        apply_dynamic_updates(&updates, &mut sections, &mut meshes);
    }
}

/// Samples dynamic updates, skipping skinned poses rejected by render culling.
fn sample_dynamic_updates(
    dynamics: &SceneDynamics,
    bounds: &HashMap<usize, (Vec3, f32)>,
    time_seconds: f32,
    camera: &CameraSnapshot,
    overrides: &HashMap<usize, CharacterOverride>,
) -> Vec<DynamicPlacementUpdate> {
    let viewer = RenderPosition {
        x: camera.position.x,
        y: camera.position.y,
        z: camera.position.z,
    };

    dynamics.sample_for_render(
        time_seconds,
        time_seconds,
        viewer,
        overrides,
        |placement_index, transform| {
            let Some(&(local_center, local_radius)) = bounds.get(&placement_index) else {
                return true;
            };
            let center = transform.transform_point(RenderPosition {
                x: local_center.x,
                y: local_center.y,
                z: local_center.z,
            });
            let bound = ObjectCullBound {
                center: Vec3::new(center.x, center.y, center.z),
                radius: local_radius,
            };

            object_is_visible(&bound, camera)
        },
    )
}

/// Adds a finite positive frame delta to the runtime clock.
fn advance_dynamic_clock(state: &mut DynamicRenderState, delta: f32) {
    if delta.is_finite() && delta > 0.0 {
        state.time_seconds += delta;
    }
}

/// Applies sampled transforms and posed vertices to matching spawned entities.
fn apply_dynamic_updates(
    updates: &[DynamicPlacementUpdate],
    sections: &mut Query<(
        &DynamicSectionLink,
        &Mesh3d,
        &mut Transform,
        &mut ObjectCullBound,
        Option<&CharacterAnimationSelection>,
    )>,
    meshes: &mut Assets<Mesh>,
) {
    for (link, mesh, mut transform, mut bound, _) in sections.iter_mut() {
        let Ok(index) =
            updates.binary_search_by_key(&link.placement_index, |update| update.placement_index)
        else {
            continue;
        };

        apply_link_update(
            link,
            mesh,
            &mut transform,
            &mut bound,
            &updates[index],
            meshes,
        );
    }
}

/// Applies one placement update to one spawned batch entity.
fn apply_link_update(
    link: &DynamicSectionLink,
    mesh: &Mesh3d,
    transform: &mut Transform,
    bound: &mut ObjectCullBound,
    update: &DynamicPlacementUpdate,
    meshes: &mut Assets<Mesh>,
) {
    let next_transform = bevy_transform(update.transform);

    if *transform != next_transform {
        *transform = next_transform;
    }

    let center = transform.transform_point(link.local_center);

    if bound.center != center || bound.radius != link.local_radius {
        bound.center = center;
        bound.radius = link.local_radius;
    }

    update_mesh_geometry(link, mesh, update, meshes);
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

/// Spawns dynamic placement batches and inserts their runtime update state.
pub(crate) fn spawn_dynamic_scene(
    context: &mut SpawnContext<'_, '_>,
    scene: &mut RenderSceneData,
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) -> Vec<SpriteBatchInit> {
    let placements = std::mem::take(&mut scene.plan.dynamic_placements);
    let dynamics = std::mem::take(&mut scene.plan.dynamics);
    let bounds: HashMap<usize, (Vec3, f32)> = placements
        .iter()
        .map(|placement| {
            (
                placement.placement_index,
                (placement.local_center, placement.local_radius),
            )
        })
        .collect();
    let placement_tasks: HashMap<usize, usize> = placements
        .iter()
        .map(|placement| (placement.placement_index, placement.raw_task_index))
        .collect();

    let sprites = spawn_dynamic_placements(context, &scene.plan, &placements, meshes, images);
    context.commands.insert_resource(DynamicRenderState {
        dynamics,
        time_seconds: 0.0,
        bounds,
        placement_tasks,
    });
    context
        .commands
        .insert_resource(DynamicTaskPoses::default());

    sprites
}

/// Spawns local-space batch entities for every dynamic placement.
fn spawn_dynamic_placements(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    placements: &[DynamicPlacementPlan],
    meshes: &[Handle<Mesh>],
    images: &[Handle<Image>],
) -> Vec<SpriteBatchInit> {
    let Some(texture) = images.get(plan.model_atlas_index) else {
        return Vec::new();
    };
    let mut sprites = Vec::new();

    for placement in placements {
        spawn_placement_batches(
            context,
            plan,
            placement,
            meshes,
            texture,
            images,
            &mut sprites,
        );
    }

    sprites
}

/// Spawns all batch entities for one dynamic placement.
fn spawn_placement_batches(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    placement: &DynamicPlacementPlan,
    meshes: &[Handle<Mesh>],
    texture: &Handle<Image>,
    images: &[Handle<Image>],
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let transform = bevy_transform(placement.initial_transform);
    let cull_center = transform.transform_point(placement.local_center);

    for batch in &placement.batches {
        let Some(mesh) = meshes.get(batch.mesh_index) else {
            continue;
        };
        let batch_state = batch.state;
        let batch_lightmapped = batch.lightmapped;
        let batch_texture = texture.clone();
        let material = add_model_material(
            context,
            plan,
            batch_state,
            batch_lightmapped,
            batch_texture,
            images,
        );
        let entity = context
            .commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                transform,
                Visibility::default(),
                ObjectCullBound {
                    center: cull_center,
                    radius: placement.local_radius,
                },
                DynamicSectionLink {
                    placement_index: placement.placement_index,
                    section_indices: batch.section_indices.clone(),
                    local_center: placement.local_center,
                    local_radius: placement.local_radius,
                },
                character_selection(placement),
            ))
            .id();

        if batch_state.blend == BlendMode::AlphaBlend
            && let Some(init) = context.sprite_batch_init(mesh.clone(), entity, true)
        {
            sprites.push(init);
        }
    }
}

/// Builds one freshly spawned character selection initialized to authored state.
fn character_selection(placement: &DynamicPlacementPlan) -> CharacterAnimationSelection {
    CharacterAnimationSelection {
        raw_task_index: placement.raw_task_index,
        clip_id: None,
        translation: None,
        facing: None,
        base_y: placement.initial_transform.translation.y,
    }
}

/// Creates one model material with atlas and lightmap settings for a batch.
pub(crate) fn add_model_material(
    context: &mut SpawnContext<'_, '_>,
    plan: &ScenePlan,
    state: igix_world::MaterialDrawState,
    lightmapped: bool,
    texture: Handle<Image>,
    images: &[Handle<Image>],
) -> Handle<ModelMaterial> {
    let mut uniform = plan.model_lighting.model_uniform(&state);

    uniform.lightmap =
        bevy::math::Vec4::from_array([if lightmapped { 1.0 } else { 0.0 }, 1.0, 0.0, 0.0]);

    let lightmap = if lightmapped {
        images
            .get(plan.object_lightmap_atlas_index)
            .unwrap_or(&images[0])
            .clone()
    } else {
        images[0].clone()
    };

    context
        .model_materials
        .add(ModelMaterial::new(texture, lightmap, state, uniform))
}

/// Converts one render-local scene transform into a Bevy transform.
pub(crate) fn bevy_transform(transform: SceneTransform) -> Transform {
    Transform::from_translation(Vec3::new(
        transform.translation.x,
        transform.translation.y,
        transform.translation.z,
    ))
    .with_rotation(Quat::from_xyzw(
        transform.rotation.x,
        transform.rotation.y,
        transform.rotation.z,
        transform.rotation.w,
    ))
}
