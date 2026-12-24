//! Per-frame updates for animated characters and moving placements.

use std::collections::HashMap;

use bevy::asset::Assets;
use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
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
use crate::object_override::DynamicObjectOverrides;
use crate::scene::data::DynamicBatchPlan;
use crate::scene::{DynamicPlacementPlan, RenderSceneData, ScenePlan};
use crate::spawn::SpawnContext;
use crate::sprite_runtime::SpriteBatchInit;
use crate::systems::{CameraTracking, ObjectCullBound};
use crate::task_override::DynamicTaskOverrides;
use crate::task_pose::{DynamicTaskPoses, publish_task_poses};

/// Marker for one spawned additive enemy gun-flame batch.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MuzzleFlashBatch;

/// Marker linking one spawned batch entity to its dynamic placement.
#[derive(Component, Debug, Clone)]
pub(crate) struct DynamicSectionLink {
    /// Placement identity and local culling bounds.
    pub position: crate::scene::data::DynamicPlacementPosition,

    /// Runtime model section indices concatenated into this batch.
    pub section_indices: Vec<usize>,

    /// Zero-based display copy index for multi-instance rotor meshes.
    pub copy_index: usize,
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

    /// Explicit clip-local playback time for scripted cutscene animation.
    pub clip_time: Option<f32>,

    /// Whether the active clip root-motion delta moves the character placement.
    pub apply_root_motion: bool,

    /// Whether to keep the authored/carried transform without gameplay overrides.
    pub lock_transform: bool,

    /// Whether this character's additive gun-flame batches are visible.
    pub muzzle_flash_visible: bool,
}

/// Runtime clock and dynamics data used by the per-frame update system.
#[derive(Resource, Debug, Clone, Default)]
pub(crate) struct DynamicRenderState {
    /// Immutable dynamic scene data copied from the world scene.
    pub dynamics: SceneDynamics,

    /// Accumulated runtime time in seconds.
    pub time_seconds: f32,

    /// Model-local culling spheres keyed by dynamic placement index.
    pub bounds: HashMap<usize, ObjectCullBound>,

    /// Raw mission task index keyed by dynamic placement index.
    pub placement_tasks: HashMap<usize, usize>,
}

/// ECS query data covering every spawned dynamic placement batch entity.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct DynamicSectionQuery {
    /// Marker linking one spawned batch entity to its placement.
    pub(crate) link: &'static DynamicSectionLink,

    /// Render-local culling sphere refreshed from the placement bound.
    pub(crate) bound: &'static mut ObjectCullBound,

    /// Mesh asset handle assigned to the batch entity.
    pub(crate) mesh: &'static Mesh3d,

    /// Entity transform updated from the placement's sampled pose.
    pub(crate) transform: &'static mut Transform,

    /// Optional gameplay selection override for character batches.
    pub(crate) selection: Option<&'static CharacterAnimationSelection>,

    /// Present when this batch is an additive enemy gun-flame overlay.
    pub(crate) muzzle_flash: Option<&'static MuzzleFlashBatch>,

    /// Entity visibility controlled by object and container filtering.
    pub(crate) visibility: &'static mut Visibility,
}

/// Frame inputs bundled for the dynamic scene update system.
#[derive(SystemParam)]
pub(crate) struct DynamicFrameInputs<'w> {
    /// Real frame clock.
    time: Res<'w, Time>,

    /// Renderer-published dynamic task poses.
    task_poses: ResMut<'w, DynamicTaskPoses>,

    /// Scripted AnimTask parameter overrides.
    task_overrides: Res<'w, DynamicTaskOverrides>,

    /// Scripted object pose and visibility overrides.
    object_overrides: Res<'w, DynamicObjectOverrides>,

    /// Camera tracking snapshot for visibility sampling.
    tracking: Res<'w, CameraTracking>,
}

/// Advances dynamic time, samples transforms/poses and updates spawned entities.
pub(crate) fn update_dynamic_scene(
    mut state: ResMut<DynamicRenderState>,
    mut inputs: DynamicFrameInputs<'_>,
    mut overrides: Local<HashMap<usize, CharacterOverride>>,
    mut sections: Query<DynamicSectionQuery>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let _span = tracing::trace_span!("dynamic_scene_update").entered();
    let previous_time_seconds = state.time_seconds;
    advance_dynamic_clock(&mut state, inputs.time.delta_secs());
    collect_character_overrides(&sections, &mut overrides);

    let updates =
        prepare_dynamic_updates(&mut state, &mut inputs, &overrides, previous_time_seconds);
    let hidden_indices = inputs
        .object_overrides
        .hidden_placement_indices(&state.dynamics);

    publish_task_poses(&updates, &state.placement_tasks, &mut inputs.task_poses);

    {
        let _span = tracing::trace_span!("dynamic_apply").entered();

        crate::dynamic_apply::apply_dynamic_updates(
            &updates,
            &hidden_indices,
            &mut sections,
            &mut meshes,
        );
    }
}

/// Samples dynamic updates and applies scripted task and object overrides.
fn prepare_dynamic_updates(
    state: &mut DynamicRenderState,
    inputs: &mut DynamicFrameInputs<'_>,
    overrides: &HashMap<usize, CharacterOverride>,
    previous_time_seconds: f32,
) -> Vec<DynamicPlacementUpdate> {
    let base_transforms: HashMap<usize, SceneTransform> = inputs
        .task_overrides
        .updates()
        .iter()
        .map(|update| (update.placement_index, update.transform))
        .collect();
    let mut updates = {
        let _span = tracing::trace_span!("dynamic_sample").entered();

        sample_dynamic_updates(DynamicSampleInputs {
            dynamics: &state.dynamics,
            bounds: &state.bounds,
            previous_time_seconds,
            time_seconds: state.time_seconds,
            camera: &inputs.tracking.snapshot,
            overrides,
            task_overrides: &inputs.task_overrides,
            base_transforms: &base_transforms,
            rotating_times: inputs.object_overrides.rotating_times(),
        })
    };
    let DynamicRenderState { dynamics, .. } = &mut *state;

    inputs.task_overrides.apply(&mut updates, dynamics);
    inputs.object_overrides.apply_poses(&mut updates, dynamics);

    updates
}

/// Collects character animation selection overrides from spawned batch entities.
fn collect_character_overrides(
    sections: &Query<DynamicSectionQuery>,
    overrides: &mut HashMap<usize, CharacterOverride>,
) {
    overrides.clear();

    for section in sections.iter() {
        if let Some(selection) = section.selection {
            let override_state = overrides
                .entry(section.link.position.placement_index)
                .or_default();

            override_state.clip_id = selection.clip_id;
            override_state.translation = selection.translation;
            override_state.facing = selection.facing;
            override_state.clip_time = selection.clip_time;
            override_state.apply_root_motion = selection.apply_root_motion;
            override_state.lock_transform = selection.lock_transform;
        }
    }
}

/// Inputs needed to sample one dynamic scene update with culling.
struct DynamicSampleInputs<'a> {
    /// Dynamic placements and animation sets to sample.
    dynamics: &'a SceneDynamics,

    /// Authored local culling bounds keyed by placement index.
    bounds: &'a HashMap<usize, ObjectCullBound>,

    /// Previous sampled time for animation event intervals.
    previous_time_seconds: f32,

    /// Current sampling time in seconds.
    time_seconds: f32,

    /// Camera snapshot for visibility culling.
    camera: &'a CameraSnapshot,

    /// Gameplay-supplied character clip and transform overrides.
    overrides: &'a HashMap<usize, CharacterOverride>,

    /// Scripted task pose overrides used by culling bounds.
    task_overrides: &'a DynamicTaskOverrides,

    /// Runtime carrier transforms applied before sampling carried placements.
    base_transforms: &'a HashMap<usize, SceneTransform>,

    /// Active rotating-object clocks keyed by raw task index.
    rotating_times: &'a HashMap<usize, f32>,
}

/// Samples dynamic updates, skipping skinned poses rejected by render culling.
fn sample_dynamic_updates(inputs: DynamicSampleInputs<'_>) -> Vec<DynamicPlacementUpdate> {
    let viewer = RenderPosition {
        x: inputs.camera.position.x,
        y: inputs.camera.position.y,
        z: inputs.camera.position.z,
    };

    inputs.dynamics.sample_for_render_with_runtime_times(
        inputs.previous_time_seconds,
        inputs.time_seconds,
        viewer,
        inputs.overrides,
        inputs.base_transforms,
        inputs.rotating_times,
        |placement_index, transform| {
            let Some(local_bound) = inputs.bounds.get(&placement_index) else {
                return true;
            };

            local_bound
                .using_runtime_transform(placement_index, transform, inputs.task_overrides)
                .is_visible(inputs.camera)
        },
    )
}

impl ObjectCullBound {
    /// Resolves this local culling bound through a published runtime task pose.
    pub(crate) fn using_runtime_transform(
        &self,
        placement_index: usize,
        authored: SceneTransform,
        task_overrides: &DynamicTaskOverrides,
    ) -> Self {
        let transform = task_overrides
            .transform_for(placement_index)
            .unwrap_or(authored);
        let center = transform.transform_point(RenderPosition {
            x: self.center.x,
            y: self.center.y,
            z: self.center.z,
        });

        Self {
            center: Vec3::new(center.x, center.y, center.z),
            radius: self.radius,
        }
    }
}

/// Adds a finite positive frame delta to the runtime clock.
fn advance_dynamic_clock(state: &mut DynamicRenderState, delta: f32) {
    if delta.is_finite() && delta > 0.0 {
        state.time_seconds += delta;
    }
}

impl SpawnContext<'_, '_> {
    /// Spawns dynamic placement batches and inserts their runtime update state.
    pub(crate) fn spawn_dynamic_scene(
        &mut self,
        scene: &mut RenderSceneData,
        meshes: &[Handle<Mesh>],
        images: &[Handle<Image>],
    ) -> Vec<SpriteBatchInit> {
        let placements = std::mem::take(&mut scene.plan.model_placements.dynamic_placements);
        let dynamics = std::mem::take(&mut scene.plan.dynamics);
        let bounds: HashMap<usize, ObjectCullBound> = placements
            .iter()
            .map(|placement| {
                (
                    placement.position.placement_index,
                    ObjectCullBound {
                        center: placement.position.local_center,
                        radius: placement.position.local_radius,
                    },
                )
            })
            .collect();
        let placement_tasks = root_placement_tasks(&placements);

        let sprites = spawn_dynamic_placements(self, &scene.plan, &placements, meshes, images);
        self.commands.insert_resource(DynamicRenderState {
            dynamics,
            time_seconds: 0.0,
            bounds,
            placement_tasks,
        });
        self.commands.insert_resource(DynamicTaskPoses::default());

        sprites
    }
}

/// Maps placement indices to raw task indices for root task-pose owners only.
fn root_placement_tasks(placements: &[DynamicPlacementPlan]) -> HashMap<usize, usize> {
    placements
        .iter()
        .filter(|placement| placement.position.is_root)
        .map(|placement| {
            (
                placement.position.placement_index,
                placement.position.raw_task_index,
            )
        })
        .collect()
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
    let cull_center = transform.transform_point(placement.position.local_center);

    for copy_index in 0..placement.instance_count.max(1) {
        for batch in &placement.batches {
            let Some(mesh) = meshes.get(batch.mesh_index) else {
                continue;
            };

            let spawn = DynamicBatchSpawn {
                plan,
                placement,
                batch,
                mesh,
                transform,
                cull_center,
                texture,
                images,
                copy_index,
            };

            spawn_placement_batch(context, &spawn, sprites);
        }
    }
}

/// Borrowed scene and placement data needed to spawn one dynamic batch.
struct DynamicBatchSpawn<'a> {
    /// Render scene plan supplying shared atlas and lighting data.
    plan: &'a ScenePlan,

    /// Dynamic placement owning the batch.
    placement: &'a DynamicPlacementPlan,

    /// Batch draw state, indices and mesh slot.
    batch: &'a DynamicBatchPlan,

    /// Resolved GPU mesh for the batch.
    mesh: &'a Handle<Mesh>,

    /// Placement transform already converted to Bevy space.
    transform: Transform,

    /// World-space culling bound center for the spawned entity.
    cull_center: Vec3,

    /// Texture image bound to the model material.
    texture: &'a Handle<Image>,

    /// Loaded texture images for material atlas lookup.
    images: &'a [Handle<Image>],

    /// Zero-based display copy index for multi-instance meshes.
    copy_index: usize,
}

/// Spawns one dynamic placement batch entity and registers alpha-blended sprites.
fn spawn_placement_batch(
    context: &mut SpawnContext<'_, '_>,
    spawn: &DynamicBatchSpawn<'_>,
    sprites: &mut Vec<SpriteBatchInit>,
) {
    let batch_state = spawn.batch.state;
    let batch_lightmapped = spawn.batch.lightmapped;
    let batch_texture = spawn.texture.clone();
    let material = context.add_model_material(
        spawn.plan,
        batch_state,
        batch_lightmapped,
        batch_texture,
        spawn.images,
    );
    let visibility = if spawn.batch.muzzle_flash {
        Visibility::Hidden
    } else {
        Visibility::default()
    };
    let mut entity = context.commands.spawn((
        Mesh3d(spawn.mesh.clone()),
        MeshMaterial3d(material),
        spawn.transform,
        visibility,
        ObjectCullBound {
            center: spawn.cull_center,
            radius: spawn.placement.position.local_radius,
        },
        dynamic_section_link(spawn),
        character_selection(spawn.placement),
    ));

    if spawn.batch.muzzle_flash {
        entity.insert(MuzzleFlashBatch);
    }

    let entity = entity.id();

    if batch_state.blend == BlendMode::AlphaBlend
        && let Some(init) = context.sprite_batch_init(spawn.mesh.clone(), entity, true)
    {
        sprites.push(init);
    }
}

/// Builds the spawned section link copying one dynamic batch plan's identity.
fn dynamic_section_link(spawn: &DynamicBatchSpawn<'_>) -> DynamicSectionLink {
    DynamicSectionLink {
        position: crate::scene::data::DynamicPlacementPosition {
            placement_index: spawn.placement.position.placement_index,
            raw_task_index: spawn.placement.position.raw_task_index,
            is_root: spawn.placement.position.is_root,
            local_center: spawn.placement.position.local_center,
            local_radius: spawn.placement.position.local_radius,
        },
        section_indices: spawn.batch.section_indices.clone(),
        copy_index: spawn.copy_index,
    }
}

/// Builds one freshly spawned character selection initialized to authored state.
fn character_selection(placement: &DynamicPlacementPlan) -> CharacterAnimationSelection {
    CharacterAnimationSelection {
        raw_task_index: placement.position.raw_task_index,
        clip_id: None,
        translation: None,
        facing: None,
        base_y: placement.initial_transform.translation.y,
        clip_time: None,
        apply_root_motion: false,
        lock_transform: false,
        muzzle_flash_visible: false,
    }
}

impl SpawnContext<'_, '_> {
    /// Creates one model material with atlas and lightmap settings for a batch.
    pub(crate) fn add_model_material(
        &mut self,
        plan: &ScenePlan,
        state: igix_world::MaterialDrawState,
        lightmapped: bool,
        texture: Handle<Image>,
        images: &[Handle<Image>],
    ) -> Handle<ModelMaterial> {
        let mut uniform = plan.model_lighting.model_uniform(&state);

        uniform.lightmap = crate::vectors::vec4_lightmap(lightmapped, plan.model_lighting.mip_bias);

        let lightmap = if lightmapped {
            images
                .get(plan.object_lightmap_atlas_index)
                .unwrap_or(&images[0])
                .clone()
        } else {
            images[0].clone()
        };

        self.model_materials
            .add(ModelMaterial::new(texture, lightmap, state, uniform))
    }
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

#[cfg(test)]
mod tests {
    use super::root_placement_tasks;
    use crate::scene::data::{DynamicPlacementPlan, DynamicPlacementPosition};
    use bevy::math::Vec3;
    use igix_core::RenderPosition;
    use igix_world::{SceneRotation, SceneTransform};
    use std::collections::HashMap;

    /// Builds one minimal dynamic placement plan with root ownership state.
    fn placement(
        placement_index: usize,
        raw_task_index: usize,
        is_root: bool,
    ) -> DynamicPlacementPlan {
        DynamicPlacementPlan {
            position: DynamicPlacementPosition {
                placement_index,
                raw_task_index,
                is_root,
                local_center: Vec3::ZERO,
                local_radius: 1.0,
            },
            batches: Vec::new(),
            instance_count: 1,
            initial_transform: SceneTransform {
                translation: RenderPosition {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                rotation: SceneRotation::identity(),
            },
        }
    }

    #[test]
    fn root_placement_tasks_skip_attachment_pose_owners() {
        let placements = [
            placement(3, 829, true),
            placement(4, 829, false),
            placement(5, 829, false),
        ];
        let tasks = root_placement_tasks(&placements);

        assert_eq!(tasks, HashMap::from([(3, 829)]));
    }
}
