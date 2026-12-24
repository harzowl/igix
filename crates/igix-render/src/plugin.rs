//! Bevy plugin registering legacy materials, embedded shaders and scene systems.

use bevy::app::{App, Plugin, PostUpdate, Startup};
use bevy::asset::embedded_asset;
use bevy::pbr::MaterialPlugin;
use bevy::prelude::{IntoScheduleConfigs, Query};
use bevy::render::view::{
    ResolveCompositingSpaces, ResolvedCompositingSpace, prepare_view_targets,
};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::transform::TransformSystems;

use crate::dynamic::{DynamicRenderState, update_dynamic_scene};
use crate::material::{
    CloudMaterial, EffectMaterial, ModelMaterial, SkyDomeMaterial, TerrainAdditiveMaterial,
    TerrainBaseMaterial, TerrainLightmapMaterial,
};
use crate::spawn::spawn_scene;
use crate::sprite_runtime::update_sprite_runtime;
use crate::systems::{
    CameraTracking, CloudMaterialHandles, cull_model_objects, update_camera_tracking,
    update_clouds, update_sky_dome, update_view_model_animation, update_view_model_camera,
    update_view_model_transform,
};
use crate::terrain_runtime::update_terrain_runtime;
use crate::transient_models::update_transient_models;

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
        embedded_asset!(app, "shaders/sky_dome.wgsl");
        embedded_asset!(app, "shaders/cloud.wgsl");
        embedded_asset!(app, "shaders/effect.wesl");

        init_runtime_resources(app);
        app.add_plugins((
            MaterialPlugin::<ModelMaterial>::default(),
            MaterialPlugin::<EffectMaterial>::default(),
            MaterialPlugin::<TerrainBaseMaterial>::default(),
            MaterialPlugin::<TerrainAdditiveMaterial>::default(),
            MaterialPlugin::<TerrainLightmapMaterial>::default(),
            MaterialPlugin::<SkyDomeMaterial>::default(),
            MaterialPlugin::<CloudMaterial>::default(),
        ));
        app.add_systems(Startup, spawn_scene);
        app.add_systems(
            PostUpdate,
            (
                update_dynamic_scene.before(TransformSystems::Propagate),
                update_transient_models.before(TransformSystems::Propagate),
            ),
        );
        app.add_systems(
            PostUpdate,
            update_camera_tracking.after(TransformSystems::Propagate),
        );
        app.add_systems(
            PostUpdate,
            (
                update_view_model_animation,
                update_view_model_camera,
                update_view_model_transform,
            )
                .chain()
                .before(TransformSystems::Propagate),
        );
        app.add_systems(
            PostUpdate,
            (
                update_sky_dome,
                update_clouds,
                update_terrain_runtime,
                update_sprite_runtime,
            )
                .after(update_camera_tracking),
        );
        app.add_systems(
            PostUpdate,
            cull_model_objects
                .after(update_camera_tracking)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );

        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(
                Render,
                clear_display_space_requests
                    .in_set(RenderSystems::CreateViews)
                    .before(ResolveCompositingSpaces),
            );
            render_app.add_systems(
                Render,
                force_display_space_compositing
                    .in_set(RenderSystems::PrepareViews)
                    .after(ResolveCompositingSpaces)
                    .before(prepare_view_targets),
            );
        }
    }
}

/// Clears the Camera3d compositing-space request before Bevy rejects it.
///
/// Extraction has already selected the non-sRGB `Rgba8Unorm` main texture from
/// the camera component. Bevy only supports non-linear compositing spaces on
/// `Camera2d` views, so the request is cleared to keep resolution quiet and
/// the resolved display-space flag is restored after resolution for clear
/// colours and the output blit.
fn clear_display_space_requests(mut views: Query<&mut ResolvedCompositingSpace>) {
    for mut view in &mut views {
        view.0 = None;
    }
}

/// Restores display-space blending semantics after Bevy resolves the view.
fn force_display_space_compositing(mut views: Query<&mut ResolvedCompositingSpace>) {
    for mut view in &mut views {
        view.0 = Some(bevy::camera::CompositingSpace::Srgb);
    }
}

/// Initializes dynamic-scene resources shared by the plugin and headless tests.
pub(crate) fn init_runtime_resources(app: &mut bevy::prelude::App) {
    app.init_resource::<CameraTracking>();
    app.init_resource::<crate::task_override::DynamicTaskOverrides>();
    app.init_resource::<crate::object_override::DynamicObjectOverrides>();
    app.init_resource::<CloudMaterialHandles>();
    app.init_resource::<DynamicRenderState>();
    app.init_resource::<crate::systems::ViewModelAnimationEvents>();
    app.init_resource::<crate::transient_models::TransientModelInstances>();
}
