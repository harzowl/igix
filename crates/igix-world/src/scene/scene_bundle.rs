//! Intermediate world assembly bundles kept private to scene construction.

use igix_assets::ResourceStore;
use igix_core::{EnginePosition, RawPosition};

use crate::lighting::LightingScene;
use crate::mipmap::MipmapScene;
use crate::model::MtpCatalog;
use crate::sky::SkyScene;
use crate::spawn::PlayerSpawn;
use crate::texture::SceneTexture;

/// Build outputs collected before final scene assembly.
pub(super) struct WorldSceneAssembly {
    /// Player spawn and camera pose.
    pub(super) spawn: PlayerSpawn,

    /// Render-local origin raw coordinates.
    pub(super) origin_raw: RawPosition,

    /// Engine-space spawn origin.
    pub(super) origin_engine: EnginePosition,

    /// Loaded model meshes, placements and textures.
    pub(super) models: crate::model::ModelLoad,

    /// Loaded terrain scene and collision source.
    pub(super) terrain: crate::terrain::TerrainLoad,

    /// Decoded object lightmap page textures.
    pub(super) lightmaps: Vec<SceneTexture>,

    /// Loaded sky scene.
    pub(super) sky: SkyScene,

    /// Mission-start lighting values.
    pub(super) lighting: LightingScene,

    /// Mission mipmap sampling control.
    pub(super) mipmap: MipmapScene,

    /// Runtime dynamics sampled by the renderer.
    pub(super) dynamics: crate::dynamics::SceneDynamics,

    /// First-person view-model meshes.
    pub(super) view_model: crate::ViewModelScene,

    /// Decoded authored effect art.
    pub(super) effect_art: crate::EffectArtScene,
}

/// Loaded models, first-person view model and object lightmaps for one mission.
pub(super) struct WorldModelBundle {
    /// Loaded model meshes, placements and textures.
    pub(super) models: crate::model::ModelLoad,

    /// First-person hand and equipped weapon meshes.
    pub(super) view_model: crate::ViewModelScene,

    /// Decoded object-lightmap page textures.
    pub(super) lightmaps: Vec<SceneTexture>,
}

/// Mounted world archives and model-to-texture catalog for one mission.
pub(super) struct WorldResources {
    /// Mounted resource store containing level and common archives.
    pub(super) store: ResourceStore,

    /// MTP model catalog resolved from the mounted archives.
    pub(super) catalog: MtpCatalog,
}
