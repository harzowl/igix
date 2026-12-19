//! Bevy plugin registering legacy materials, embedded shaders and scene systems.

use bevy::app::{App, Plugin, PostUpdate, Startup};
use bevy::asset::embedded_asset;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::IntoScheduleConfigs;
use bevy::transform::TransformSystems;

use crate::material::{
    CloudMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial, TerrainBaseMaterial,
    TerrainFogMaterial, TerrainLightmapMaterial,
};
use crate::spawn::spawn_scene;
use crate::systems::{
    CameraTracking, CloudMaterialHandles, cull_model_objects, update_camera_tracking,
    update_clouds, update_sky_dome,
};
use crate::terrain_runtime::update_terrain_runtime;

/// Registers the static legacy renderer assets, shaders and update systems.
///
/// Add this plugin after the Bevy default plugin set and insert a
/// [`RenderSceneData`](crate::RenderSceneData) resource before the app runs.
/// Startup converts its CPU meshes and images into Bevy assets and spawns the
/// static model, terrain, sky and cloud entities. Per-frame updates track the
/// active perspective camera for sky and cloud uniforms; model and terrain fog
/// read the view transform directly in the shaders.
pub struct StaticRenderPlugin;

impl Plugin for StaticRenderPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/model.wesl");
        embedded_asset!(app, "shaders/terrain.wesl");
        embedded_asset!(app, "shaders/terrain_base.wgsl");
        embedded_asset!(app, "shaders/terrain_additive.wgsl");
        embedded_asset!(app, "shaders/terrain_lightmap.wgsl");
        embedded_asset!(app, "shaders/terrain_fog.wesl");
        embedded_asset!(app, "shaders/sky_dome.wgsl");
        embedded_asset!(app, "shaders/cloud.wgsl");

        app.init_resource::<CameraTracking>();
        app.init_resource::<CloudMaterialHandles>();
        app.add_plugins((
            MaterialPlugin::<ModelMaterial>::default(),
            MaterialPlugin::<TerrainBaseMaterial>::default(),
            MaterialPlugin::<TerrainAdditiveMaterial>::default(),
            MaterialPlugin::<TerrainLightmapMaterial>::default(),
            MaterialPlugin::<TerrainFogMaterial>::default(),
            MaterialPlugin::<SkyDomeMaterial>::default(),
            MaterialPlugin::<CloudMaterial>::default(),
        ));
        app.add_systems(Startup, spawn_scene);
        app.add_systems(
            PostUpdate,
            update_camera_tracking.after(TransformSystems::Propagate),
        );
        app.add_systems(
            PostUpdate,
            (update_sky_dome, update_clouds, update_terrain_runtime).after(update_camera_tracking),
        );
        app.add_systems(
            PostUpdate,
            cull_model_objects
                .after(update_camera_tracking)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}
