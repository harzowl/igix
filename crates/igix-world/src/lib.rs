#![deny(unsafe_code)]

//! Bevy-free static world assembly from extracted mission records and assets.
//!
//! The crate turns mission placements, terrain scripts, sky tasks and lighting
//! keyframes into deterministic CPU scene data: shared per-section model
//! meshes, rebased render-local transforms, oriented terrain control cells and
//! multi-pass terrain groups, decoded textures, lightmap ramps, sky parameters
//! and static mission-start lighting. It never imports Bevy or window types.

mod baked_light;
mod cursor;
mod dynamics;
mod effect_art;
mod error;
mod geometry;
mod hud;
mod lighting;
mod material;
mod model;
mod object_lightmap;
mod raw_math;
mod scene;
mod scene_markers;
mod scene_mission;
mod sky;
mod spawn;
mod sprites;
mod static_objects;
mod stats;
mod terrain;
mod texture;
mod viewmodel;

pub use cursor::CursorScene;
pub use dynamics::{
    AnimationEventDescriptor, CharacterOverride, DynamicPlacementUpdate, SceneDynamics,
};
pub use effect_art::{EffectArtScene, EffectSpriteFrameScene, EffectSpriteScene};
pub use error::{WorldError, WorldErrorKind};
pub use geometry::{
    AxisAlignedBounds, ProvisionalMarker, SceneDirection, SceneNormal, SceneRotation,
    SceneTransform,
};
pub use hud::HudScene;
pub use lighting::{
    DirectionalLightState, GlobalLightBaseState, LightingScene, StaticLightCategory,
};
pub use material::{
    AlphaTest, BlendMode, CullMode, MaterialDrawState, SceneColor, TerrainPass, TerrainPassStates,
    TextureAddressMode, TextureFilterMode, TextureSampler,
};
pub use model::{
    ModelAttachment, ModelCollisionMaterial, ModelCollisionPart, ModelCollisionTriangle,
    ModelLightmapBinding, ModelMesh, ModelMeshSection, ModelPlacement, ModelVertex, PlacementKind,
    PresentationObjectPlacement,
};
pub use scene::{WorldScene, WorldStats};
pub use scene_mission::WorldSceneMission;
pub use sky::{SkyCloudLayer, SkyScene};
pub use spawn::PlayerSpawn;
pub use terrain::{
    TERRAIN_LOD_GRID_SIZE, TerrainCell, TerrainCollider, TerrainCollisionHit,
    TerrainDiscardPlacement, TerrainHeightMapPlacement, TerrainLightmapBinding,
    TerrainLightmapPlacement, TerrainMeshGroup, TerrainMeshVertex, TerrainModifierPlacement,
    TerrainScene, TerrainSource,
};
pub use texture::{Rgba8, SceneTexture, TextureCoordinate};
pub use viewmodel::{ViewModelScene, ViewModelVariant};

#[cfg(test)]
mod tests;
