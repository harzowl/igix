#![deny(unsafe_code)]

//! Bevy-free static world assembly from extracted mission records and assets.
//!
//! The crate turns mission placements, terrain scripts, sky tasks and lighting
//! keyframes into deterministic CPU scene data: shared per-section model
//! meshes, rebased render-local transforms, oriented terrain control cells and
//! multi-pass terrain groups, decoded textures, lightmap ramps, sky parameters
//! and static mission-start lighting. It never imports Bevy or window types.

pub mod baked_light;
pub mod bitmap_font;
pub mod cursor;
pub mod dynamics;
pub mod effect_art;
pub mod effect_model;
pub mod error;
pub mod geometry;
pub mod hud;
pub mod lighting;
pub mod lod;
pub mod material;
pub mod mipmap;
pub mod model;
pub mod object_lightmap;
pub mod raw_math;
pub mod scene;
pub mod scene_markers;
pub mod scene_mission;
pub mod sky;
pub mod spawn;
pub mod sprites;
pub mod static_objects;
pub mod stats;
pub mod terrain;
pub mod texture;
pub mod viewmodel;

pub use bitmap_font::{BitmapFontGlyph, BitmapFontScene};
pub use cursor::CursorScene;
pub use dynamics::{
    AiGunState, AnimationEventDescriptor, CarAiRouteCommand, CharacterOverride,
    DynamicPlacementUpdate, ExplodeMagicObjectEffect, ExplodeMagicObjectState, RadarDishState,
    RocketPodImpact, RocketPodMissileState, RocketPodState, SceneDynamics, VehicleCarAiStatus,
    VehicleCockpitState, VehicleControlInput, VehicleDescriptor, VehicleDoorKind, VehicleDoorState,
    VehicleGearState, VehicleHatchState, VehicleKind, VehicleOptionState, VehiclePhysics,
    VehicleRudderState, VehicleRuntime, VehicleTaskPose, WorldSoundState,
};
pub use effect_art::{EffectArtScene, EffectSpriteFrameScene, EffectSpriteScene};
pub use effect_model::{EffectModel, EffectModelScene};
pub use error::{WorldError, WorldErrorKind};
pub use geometry::{
    AxisAlignedBounds, ProvisionalMarker, SceneDirection, SceneNormal, SceneRotation,
    SceneTransform,
};
pub use hud::HudScene;
pub use lighting::{
    DirectionalLightState, GlobalLightBaseState, LightingScene, StaticLightCategory,
};
pub use lod::{
    DetailMeshCategory, DetailScaleCategory, DetailScales, LodScene, ModelLodEntry, ModelLodLevel,
    ModelLodThresholds,
};
pub use material::{
    AlphaTest, BlendMode, CullMode, MaterialDrawState, SceneColor, TerrainPass, TerrainPassStates,
    TextureAddressMode, TextureFilterMode, TextureSampler,
};
pub use mipmap::MipmapScene;
pub use model::{
    ModelAttachment, ModelCollisionMaterial, ModelCollisionPart, ModelCollisionTriangle,
    ModelLightmapBinding, ModelMesh, ModelMeshSection, ModelPlacement, ModelVertex, PlacementKind,
    PlacementLightingEffect, PlacementShading, PresentationObjectPlacement,
};
pub use scene::{ActorModelBounds, WorldScene, WorldStats};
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
pub mod tests;
