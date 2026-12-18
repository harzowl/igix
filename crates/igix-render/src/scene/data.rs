//! Internal asset and draw plans ready for Bevy entity spawning.

use bevy::image::Image;
use bevy::math::{Vec3, Vec4};
use bevy::mesh::Mesh;
use bevy::prelude::Transform;
use igix_world::{MaterialDrawState, SceneColor};

use crate::fog::FogRange;
use crate::material::{CloudUniform, ModelLighting, TerrainFog};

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
    /// Shared model plans indexed by placement `mesh_index`.
    pub model_meshes: Vec<ModelMeshPlan>,

    /// Static placement roots with per-object fog inputs.
    pub placements: Vec<PlacementPlan>,

    /// Terrain draw descriptors in base, additive and lightmap order.
    pub terrain_draws: Vec<TerrainDrawPlan>,

    /// Shared lighting uniform values for model materials.
    pub model_lighting: ModelLighting,

    /// Terrain fog constants shared by terrain surface materials.
    pub terrain_fog: TerrainFog,

    /// Sky dome and cloud layer material descriptors.
    pub sky: SkyPlan,
}

/// Shared model plan containing non-empty section draws.
#[derive(Debug, Clone)]
pub(crate) struct ModelMeshPlan {
    /// Sections in source REND chain order with empty sections omitted.
    pub sections: Vec<ModelSectionPlan>,
}

/// One texture-bound non-empty model section.
#[derive(Debug, Clone)]
pub(crate) struct ModelSectionPlan {
    /// Index into `SceneAssets::model_meshes`.
    pub mesh_index: usize,

    /// Index into `SceneAssets::images`, or zero for untextured sections.
    pub texture_index: usize,

    /// Legacy draw state controlling blend, culling, depth and alpha test.
    pub state: MaterialDrawState,
}

/// One static model placement root and its fog inputs.
#[derive(Debug, Clone)]
pub(crate) struct PlacementPlan {
    /// Render-local placement translation and rotation.
    pub transform: Transform,

    /// Index into `ScenePlan::model_meshes`.
    pub mesh_index: usize,

    /// Object bounds centre in render-local metres for fog-plane distance.
    pub fog_center: Vec3,

    /// Object bounding radius in metres used around the fog plane point.
    pub fog_radius: f32,

    /// Category fog density from `GlobalLight` object category one.
    pub fog_density: f32,

    /// Fog range computed for the initial spawn camera pose.
    pub initial_fog: FogRange,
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
    /// Index into `SceneAssets::images`.
    pub texture_index: usize,

    /// Ray-plane UV scale factor.
    pub scale: f32,

    /// Horizontal UV scroll speed from the mission task.
    pub x_speed: f32,

    /// Vertical UV scroll speed from the mission task.
    pub y_speed: f32,

    /// Layer opacity multiplier after near fade.
    pub alpha: f32,

    /// Display-space tint RGB.
    pub tint: Vec4,
}

/// Builds an initial cloud uniform for one layer at the spawn camera pose.
pub(crate) fn initial_cloud_uniform(
    plan: &SkyPlan,
    layer: &CloudLayerPlan,
    spawn_camera: &crate::camera::CameraSnapshot,
) -> CloudUniform {
    CloudUniform {
        camera_forward: spawn_camera.forward.extend(0.0),
        camera_right: spawn_camera.right.extend(0.0),
        camera_up: spawn_camera.up.extend(0.0),
        projection: Vec4::new(spawn_camera.tan_half_fov_y, spawn_camera.aspect, 0.0, 0.0),
        sky: plan.sky_params,
        layer: Vec4::new(layer.scale, 0.0, 0.0, layer.alpha),
        tint: layer.tint,
    }
}

/// Converts a scene display colour into a clamped RGB uniform vector.
pub(crate) fn scene_colour_rgb(colour: SceneColor) -> Vec4 {
    let clamped = colour.clamped();

    Vec4::new(clamped.red, clamped.green, clamped.blue, 0.0)
}
