#![deny(unsafe_code)]

//! Bevy renderer for IGIX's static legacy world look.
//!
//! The crate converts a Bevy-free [`WorldScene`](igix_world::WorldScene) into
//! display-space meshes, mip-chained textures, custom legacy materials and
//! entity plans, then registers a Bevy plugin that spawns and updates them.
//! Bevy stays confined to this crate and the host; world assembly remains
//! Bevy-free. Rendering follows the baseline in ADR 0002: direct display-space
//! bytes, linear min/mag/mip sampling, diffuse Gouraud model
//! lighting, shared exponential fog, explicit terrain base/additive/lightmap
//! passes, a vertex-coloured dome and projected cloud layers.

mod camera;
mod dynamic;
mod dynamic_apply;
mod effect_art;
mod fog;
mod image;
mod material;
mod mesh;
mod model_spawn;
pub mod object_override;
mod plugin;
mod presentation;
mod scene;
mod shader;
mod spawn;
mod sprite_runtime;
mod systems;
mod task_override;
mod task_pose;
mod terrain_draw;
mod terrain_fingerprint;
mod terrain_material_cache;
mod terrain_runtime;
mod transient_models;
mod vectors;

#[cfg(test)]
mod tests;

pub use camera::{
    CameraBasis, CameraSnapshot, PlayerSpawnCameraExt, RenderPositionExt, baseline_fov_y_radians,
    baseline_projection,
};
pub use dynamic::CharacterAnimationSelection;
pub use effect_art::{EffectArtHandles, EffectDecalHandle, EffectSpriteHandles};
pub use igix_world::EffectSpriteFrameScene;
pub use material::{EffectBlendMode, EffectMaterial, EffectTint, EffectUvRect};
pub use object_override::{DynamicObjectOverrides, ObjectPlacementOverride};
pub use plugin::StaticRenderPlugin;
pub use scene::{HudIconImage, HudSpriteImages, RenderSceneData, RenderStats};
pub use systems::{
    BreakableVisual, PresentationVariant, VIEW_MODEL_RENDER_LAYER, ViewModelAnimationEvents,
    ViewModelBatchLink, ViewModelCamera, ViewModelWeapon,
};
pub use task_override::DynamicTaskOverrides;
pub use task_pose::{DynamicAnimationEvent, DynamicTaskPose, DynamicTaskPoses};
pub use transient_models::{TransientModelInstance, TransientModelInstances};
