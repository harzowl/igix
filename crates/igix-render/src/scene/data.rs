//! Internal asset and draw plans ready for Bevy entity spawning.

use std::sync::Arc;

use bevy::image::Image;
use bevy::math::{Vec3, Vec4};
use bevy::mesh::Mesh;
use igix_core::RenderPosition;
use igix_world::{
    DetailMeshCategory, EffectSpriteFrameScene, MaterialDrawState, SceneColor, SceneDynamics,
    SceneTransform, TerrainPassStates, TerrainSource, ViewModelVariant,
};

use crate::material::{CloudUniform, ModelLighting, TerrainFog};

/// Upload-ready CPU texture for one decoded status-message icon sprite.
#[derive(Debug, Clone)]
pub struct HudIconImage {
    /// Sprite file name such as `anya.spr`.
    pub name: String,

    /// Decoded sprite image in display-space RGBA.
    pub image: Image,
}

/// Upload-ready CPU textures for the retail health and status-message HUD.
#[derive(Debug, Clone)]
pub struct HudSpriteImages {
    /// Green silhouette outline, circular ring and ticked bracket background.
    pub background: Image,

    /// Orange striped human figure fill cropped vertically by health fraction.
    pub fill: Image,

    /// Decoded status-message icon sprites.
    pub icons: Vec<HudIconImage>,
}

/// CPU Bevy assets built from a static world before plugin startup.
#[derive(Debug, Clone)]
pub(crate) struct SceneAssets {
    /// Image table; index zero is always the opaque white fallback.
    pub images: Vec<Image>,

    /// Shared non-empty model section meshes.
    pub model_meshes: Vec<Mesh>,

    /// Terrain base, additive and lightmap draw meshes.
    pub terrain_meshes: Vec<Mesh>,

    /// Unlit vertex-coloured sky dome mesh.
    pub sky_dome_mesh: Mesh,

    /// Full-screen clip-space cloud quad mesh.
    pub cloud_quad_mesh: Mesh,
}

/// Complete render plan ready for startup asset insertion and spawning.
#[derive(Debug, Clone)]
pub(crate) struct ScenePlan {
    /// Merged world-space static model material batches.
    pub model_batches: Vec<ModelBatchPlan>,

    /// Global image index of the packed model base-texture atlas.
    pub model_atlas_index: usize,

    /// Global image index of the packed object lightmap atlas.
    pub object_lightmap_atlas_index: usize,

    /// Terrain draw descriptors in base, additive and lightmap order.
    pub terrain_draws: Vec<TerrainDrawPlan>,

    /// Dynamic, presentation and LOD placement plans rendered separately.
    pub model_placements: ModelPlacementPlans,

    /// Mission LOD scales and model chains used by runtime selection.
    pub lod: igix_world::LodScene,

    /// Shared lighting uniform values for model materials.
    pub model_lighting: ModelLighting,

    /// Terrain fog constants shared by terrain surface materials.
    pub terrain_fog: TerrainFog,

    /// Sky dome and cloud layer material descriptors.
    pub sky: SkyPlan,

    /// Runtime dynamics sampled every frame for animated and moving placements.
    pub dynamics: SceneDynamics,

    /// Camera-relative first-person hand and weapon batches.
    pub view_model: ViewModelPlan,

    /// Uploaded effect sprite and weather art indices.
    pub effect_art: EffectArtImagePlan,
}

/// Planned effect sprite frames and decal image table indices.
#[derive(Debug, Clone, Default)]
pub(crate) struct EffectArtImagePlan {
    /// Uploaded effect sprite atlases in world effect-art order.
    pub sprites: Vec<EffectSpriteImagePlan>,

    /// Uploaded material decal textures.
    pub decals: Vec<EffectDecalImagePlan>,

    /// Global image index of the optional snow weather texture.
    pub snow: Option<usize>,
}

/// One uploaded effect sprite atlas and its authored frame metadata.
#[derive(Debug, Clone)]
pub(crate) struct EffectSpriteImagePlan {
    /// Sprite resource file name such as `smoke1.spr`.
    pub file_name: String,

    /// Global image index of the uploaded sprite atlas.
    pub image_index: usize,

    /// Authored frame rectangles and timing metadata.
    pub frames: Vec<EffectSpriteFrameScene>,
}

/// One uploaded material decal texture and its authored resource name.
#[derive(Debug, Clone)]
pub(crate) struct EffectDecalImagePlan {
    /// Authored decal resource name such as `bullethole_concrete.tex`.
    pub name: String,

    /// Global image index of the uploaded decal texture.
    pub image_index: usize,
}

/// Camera-relative view-model variants rendered after world geometry.
#[derive(Debug, Clone, Default)]
pub(crate) struct ViewModelPlan {
    /// Selectable first-person hand and weapon variants.
    pub variants: Vec<ViewModelVariantPlan>,
}

/// Recovered HumanCamera projection width (`tan(45 degrees)`) for the world.
const WORLD_PROJECTION_WIDTH: f32 = 1.0;

/// Recovered HumanView projection width (`tan(30 degrees)`), stored in the
/// HumanView weapon block at `+0x1e8`, copied onto the camera task at `+0xdc`.
const HUMAN_VIEW_PROJECTION_WIDTH: f32 = 0.577_350_26;

/// Camera-local lateral scale converting world projection width to HumanView.
const VIEW_MODEL_PROJECTION_SCALE: f32 = WORLD_PROJECTION_WIDTH / HUMAN_VIEW_PROJECTION_WIDTH;

/// Applies the recovered HumanView projection scale to one posed section point.
pub(crate) fn projected_view_model_position(position: RenderPosition) -> RenderPosition {
    RenderPosition {
        x: position.x * VIEW_MODEL_PROJECTION_SCALE,
        y: position.y * VIEW_MODEL_PROJECTION_SCALE,
        z: position.z,
    }
}

/// One selectable camera-relative hand and weapon variant.
#[derive(Debug, Clone)]
pub(crate) struct ViewModelVariantPlan {
    /// Authored weapon id selecting this variant.
    pub weapon_id: i32,

    /// Whether this variant is visible before gameplay selects an active weapon.
    pub active_initially: bool,

    /// Material batches making up this variant's hand and weapon.
    pub batches: Vec<ViewModelBatchPlan>,

    /// World view-model source retained for runtime clip sampling.
    pub source: Arc<ViewModelVariant>,
}

/// Camera-relative view-model mesh part owning one spawned batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViewModelBatchPart {
    /// HumanView arm and hand mesh.
    Hand,

    /// Rigid weapon attached to the HumanView weapon bone.
    Weapon,
}

/// One camera-relative view-model material batch.
#[derive(Debug, Clone)]
pub(crate) struct ViewModelBatchPlan {
    /// Index into `SceneAssets::model_meshes`.
    pub mesh_index: usize,

    /// Legacy draw state controlling blend, culling, depth and alpha test.
    pub state: MaterialDrawState,

    /// Part and source section updated by runtime animation.
    pub part: ViewModelBatchPart,

    /// Source section index within the owning part.
    pub section_index: usize,
}

/// Placement identity and local culling bounds shared by dynamic plans and links.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DynamicPlacementPosition {
    /// Index into `WorldScene::placements`.
    pub placement_index: usize,

    /// Raw mission task index owning the placement.
    pub raw_task_index: usize,

    /// Whether this placement is the root task pose rather than an attachment.
    pub is_root: bool,

    /// Model-local culling sphere centre.
    pub local_center: Vec3,

    /// Model-local culling sphere radius.
    pub local_radius: f32,
}

/// One dynamic placement rendered as separate local-space section entities.
#[derive(Debug, Clone)]
pub(crate) struct DynamicPlacementPlan {
    /// Placement identity and local culling bounds.
    pub position: DynamicPlacementPosition,

    /// Local-space section meshes making up this placement.
    pub batches: Vec<DynamicBatchPlan>,

    /// Higher-LOD local-space section meshes for skinned character selection.
    pub lod_levels: Vec<DynamicLodLevelPlan>,

    /// Model stem selecting the loaded LOD entry when `lod_levels` is nonempty.
    pub lod_model_name: Option<String>,

    /// Mesh family selecting the global LOD scale category.
    pub lod_category: DetailMeshCategory,

    /// Number of display instance copies emitted for this placement.
    pub instance_count: usize,

    /// Initial authored placement transform.
    pub initial_transform: SceneTransform,
}

/// One higher-LOD local-space batch set of a dynamic placement.
#[derive(Debug, Clone)]
pub(crate) struct DynamicLodLevelPlan {
    /// Zero-based LOD level represented by this batch set.
    pub level_index: usize,

    /// Model-local culling sphere centre.
    pub local_center: Vec3,

    /// Model-local culling sphere radius.
    pub local_radius: f32,

    /// Local-space section meshes making up this LOD level.
    pub batches: Vec<DynamicBatchPlan>,
}

/// One selectable presentation object with all decoded model variants.
#[derive(Debug, Clone)]
pub(crate) struct PresentationObjectPlan {
    /// Raw task index owning the presentation object.
    pub raw_task_index: usize,

    /// Owning task model-instance ordinal for variant matching.
    pub model_instance_index: usize,

    /// Root-to-attachment record index chain for variant matching.
    pub attachment_path: Vec<usize>,

    /// Model variants rendered as mutually exclusive entities.
    pub variants: Vec<PresentationVariantPlan>,
}

/// One toggleable model variant of a presentation object.
#[derive(Debug, Clone)]
pub(crate) struct PresentationVariantPlan {
    /// Authored model stem matched against gameplay selections.
    pub model_name: String,

    /// Model-local culling sphere centre.
    pub local_center: Vec3,

    /// Model-local culling sphere radius.
    pub local_radius: f32,

    /// Whether this variant matches the initial authored placement model.
    pub active_initially: bool,

    /// Local-space section meshes making up this variant.
    pub batches: Vec<DynamicBatchPlan>,

    /// Authored placement transform.
    pub initial_transform: SceneTransform,
}

/// Placement plans rendered through separate switchable entities.
#[derive(Debug, Clone, Default)]
pub(crate) struct ModelPlacementPlans {
    /// Dynamic placements excluded from merged static batches.
    pub dynamic_placements: Vec<DynamicPlacementPlan>,

    /// Selectable object model variants rendered as toggleable local entities.
    pub presentation_objects: Vec<PresentationObjectPlan>,

    /// Model LOD selections rendered as switchable local entities.
    pub lod_placements: Vec<LodPlacementPlan>,

    /// Transient gameplay effect models rendered as runtime instances.
    pub effect_models: Vec<EffectModelPlan>,
}

/// One transient effect model with local-space material batches.
#[derive(Debug, Clone)]
pub(crate) struct EffectModelPlan {
    /// Authored model stem matching runtime instance descriptors.
    pub model_name: String,

    /// Local-space section batches making up this model.
    pub batches: Vec<DynamicBatchPlan>,
}

/// One static placement with authored model LOD levels selected at runtime.
#[derive(Debug, Clone)]
pub(crate) struct LodPlacementPlan {
    /// Raw task index owning the placement.
    pub raw_task_index: usize,

    /// Registered model stem selecting the LOD entry.
    pub model_name: String,

    /// Recovered mesh category selecting the global LOD scale fields.
    pub category: DetailMeshCategory,

    /// Authored placement transform applied to every level.
    pub initial_transform: SceneTransform,

    /// Object bounding radius in metres passed as the LOD extent.
    pub object_radius: f32,

    /// Loaded LOD levels starting with LOD 0.
    pub levels: Vec<LodLevelPlan>,
}

/// One selectable LOD level of a static placement.
#[derive(Debug, Clone)]
pub(crate) struct LodLevelPlan {
    /// Zero-based LOD level index.
    pub level_index: usize,

    /// Model-local culling sphere centre.
    pub local_center: Vec3,

    /// Local-space material batches making up this LOD level.
    pub batches: Vec<DynamicBatchPlan>,
}

/// One local-space material batch bound to a dynamic placement entity.
#[derive(Debug, Clone)]
pub(crate) struct DynamicBatchPlan {
    /// Index into `SceneAssets::model_meshes`.
    pub mesh_index: usize,

    /// Model section indices concatenated into this batch mesh.
    pub section_indices: Vec<usize>,

    /// Whether the section samples the packed object lightmap atlas.
    pub lightmapped: bool,

    /// Authored per-object dirlight response for this batch.
    pub object_lighting: igix_world::PlacementLightingEffect,

    /// Legacy draw state controlling blend, culling, depth and alpha test.
    pub state: MaterialDrawState,
}

/// Convert one render-local model centre point to a Bevy vector.
pub(crate) fn render_position_vec3(position: RenderPosition) -> Vec3 {
    Vec3::new(position.x, position.y, position.z)
}

/// One merged static model batch rendered with a shared material.
#[derive(Debug, Clone)]
pub(crate) struct ModelBatchPlan {
    /// Index into `SceneAssets::model_meshes`.
    pub mesh_index: usize,

    /// Whether the batch samples the packed object lightmap atlas.
    pub lightmapped: bool,

    /// Render-local bounding-sphere center used for batch culling.
    pub cull_center: Vec3,

    /// Render-local bounding-sphere radius used for batch culling.
    pub cull_radius: f32,

    /// Authored per-object dirlight response for this batch.
    pub object_lighting: igix_world::PlacementLightingEffect,

    /// Legacy draw state controlling blend, culling, depth, alpha test and fog.
    pub state: MaterialDrawState,
}

/// Global image-table offsets for terrain atlas and lightmap textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TerrainTextureOffsets {
    /// Global image index of the first terrain atlas block.
    pub(crate) terrain_base: usize,

    /// Global image index of the first lightmap chunk texture.
    pub(crate) lightmap_base: usize,
}

/// Terrain runtime source and pass metadata retained for camera-driven rebuilds.
#[derive(Debug, Clone)]
pub(crate) struct TerrainRuntimePlan {
    /// Owned terrain source for rebuilding camera-distance LOD cuts.
    pub(crate) source: TerrainSource,

    /// Global image indices for terrain and lightmap textures.
    pub(crate) offsets: TerrainTextureOffsets,

    /// Explicit pass states copied from the terrain scene.
    pub(crate) pass_states: TerrainPassStates,
}

/// Terrain draw descriptor for one base, additive or lightmap mesh.
#[derive(Debug, Clone)]
pub(crate) struct TerrainDrawPlan {
    /// Index into `SceneAssets::terrain_meshes`.
    pub mesh_index: usize,

    /// Index into `SceneAssets::images`.
    pub texture_index: usize,

    /// Legacy pass role from the world terrain group.
    pub pass: igix_world::TerrainPass,

    /// Legacy draw state controlling blend, culling and depth writes.
    pub state: MaterialDrawState,
}

/// Sky dome and projected cloud material plan.
#[derive(Debug, Clone)]
pub(crate) struct SkyPlan {
    /// World draw state for the unlit dome mesh.
    pub dome_state: MaterialDrawState,

    /// World draw state for alpha-blended cloud layers.
    pub cloud_state: MaterialDrawState,

    /// Static raw cloud-plane scale vector.
    pub sky_params: Vec4,

    /// Cloud layer descriptors in task order.
    pub cloud_layers: Vec<CloudLayerPlan>,
}

/// One projected scrolling cloud layer material plan.
#[derive(Debug, Clone)]
pub(crate) struct CloudLayerPlan {
    /// Shared UV motion and opacity fields.
    pub motion: igix_mission::environment::CloudLayerMotionFields,

    /// Index into `SceneAssets::images`.
    pub texture_index: usize,

    /// Display-space tint RGB.
    pub tint: Vec4,
}

impl SkyPlan {
    /// Builds an initial cloud uniform for one layer at the spawn camera pose.
    pub(crate) fn initial_cloud_uniform(
        &self,
        layer: &CloudLayerPlan,
        spawn_camera: &crate::camera::CameraSnapshot,
    ) -> CloudUniform {
        CloudUniform {
            camera_forward: spawn_camera.forward.extend(0.0),
            camera_right: spawn_camera.right.extend(0.0),
            camera_up: spawn_camera.up.extend(0.0),
            projection: crate::vectors::vec4_projection(
                spawn_camera.tan_half_fov_y,
                spawn_camera.aspect,
            ),
            sky: self.sky_params,
            layer: crate::vectors::vec4_layer(layer.motion.scale, 0.0, 0.0, layer.motion.alpha),
            tint: layer.tint,
        }
    }
}

/// Converts a scene display colour into a clamped RGB uniform vector.
pub(crate) fn scene_colour_rgb(colour: SceneColor) -> Vec4 {
    let clamped = colour.clamped();

    crate::vectors::vec4_rgb(clamped.red, clamped.green, clamped.blue)
}
