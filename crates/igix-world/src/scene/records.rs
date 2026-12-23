//! Static world statistics and scene field records.

use super::*;

/// Static object and placement counts for a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldStatic {
    /// Number of additional static object model placements.
    pub static_object_count: usize,

    /// Total building, rigid-object and door placements.
    pub static_placement_count: usize,
}

/// Terrain cell, geometry, mesh, material and texture counts for a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldTerrain {
    /// Number of control-tree cells including the null slot.
    pub terrain_cell_count: usize,

    /// Number of leaf cells reached by traversal.
    pub terrain_leaf_count: usize,

    /// Number of distinct parsed `.cmd` geometry blocks.
    pub terrain_geometry_block_count: usize,

    /// Sum of triangle words across all parsed geometry blocks.
    pub terrain_triangle_count: usize,

    /// Sum of vertices across all parsed geometry blocks.
    pub terrain_vertex_count: usize,

    /// Sum of group-B reference vertices across all geometry blocks.
    pub terrain_group_b_vertex_count: usize,

    /// Number of generated leaf-cell material mesh groups.
    pub terrain_mesh_group_count: usize,

    /// Sum of triangle counts across generated terrain mesh groups.
    pub terrain_mesh_triangle_count: usize,

    /// Number of terrain material tables from the terrain script.
    pub terrain_material_count: usize,

    /// Number of terrain tile maps from the terrain script.
    pub terrain_tile_map_count: usize,

    /// Number of decoded terrain atlas textures.
    pub terrain_texture_count: usize,

    /// Number of snapped texture-modifier placements.
    pub terrain_modifier_count: usize,
}

/// Terrain height-map and lightmap counts for a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldTerrainSummary {
    /// Number of snapped heightmap placements.
    pub terrain_height_map_count: usize,

    /// Number of typed terrain lightmap placements.
    pub terrain_lightmap_count: usize,
}

/// Sky layer and texture counts for a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldSky {
    /// Number of sky cloud layers extracted from mission tasks.
    pub sky_layer_count: usize,

    /// Number of decoded sky cloud textures.
    pub sky_texture_count: usize,
}

/// Loaded model, texture and mesh-section counts for a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldLoaded {
    /// Number of unique loaded model meshes.
    pub loaded_model_count: usize,

    /// Number of unique loaded model textures.
    pub loaded_texture_count: usize,

    /// Number of material sections across unique loaded models.
    pub loaded_mesh_section_count: usize,
}

/// World task, object, light and diagnostic counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldCore {
    /// Number of lossless Task_New records extracted from mission scripts.
    pub raw_task_count: usize,

    /// Number of typed `Building` placements.
    pub building_count: usize,

    /// Number of typed `EditRigidObj` placements.
    pub rigid_object_count: usize,

    /// Number of typed `Door` placements.
    pub door_count: usize,

    /// Number of generated static spline segment placements.
    pub spline_segment_count: usize,

    /// Number of generated linear wire placements.
    pub wire_count: usize,

    /// Number of typed `HumanPlayer` spawns.
    pub human_player_count: usize,

    /// Number of decoded indexed lightmap textures.
    pub lightmap_texture_count: usize,

    /// Number of decoded object lightmap pages.
    pub object_lightmap_texture_count: usize,

    /// Number of warnings accumulated during world assembly.
    pub warning_count: usize,

    /// Number of errors accumulated during world assembly.
    pub error_count: usize,
}

/// Structural counts displayed by the debug HUD and asserted by tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldStats {
    /// World task, object, light and diagnostic counts.
    pub world_core: WorldCore,

    /// Static object and placement counts for a world scene.
    pub world_static: WorldStatic,

    /// Terrain cell, geometry, mesh, material and texture counts for a world scene.
    pub world_terrain: WorldTerrain,

    /// Terrain height-map and lightmap counts for a world scene.
    pub terrain_summary: WorldTerrainSummary,

    /// Sky layer and texture counts for a world scene.
    pub world_sky: WorldSky,

    /// Loaded model, texture and mesh-section counts for a world scene.
    pub world_loaded: WorldLoaded,
}

/// World manifest, origin, spawn, model and terrain geometry inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldGeometry {
    /// Extracted mission manifest copied into the scene boundary.
    pub manifest: MissionManifest,

    /// Raw player spawn position used as the rebasing anchor.
    pub origin_raw: RawPosition,

    /// Engine-space player spawn position before render-local rebasing.
    pub origin_engine: EnginePosition,

    /// Player spawn and initial camera pose anchored at render-local zero.
    pub spawn: PlayerSpawn,

    /// Shared decoded model meshes keyed by `ModelPlacement::mesh_index`.
    pub models: Vec<ModelMesh>,

    /// Static building, rigid-prop and door placements in task order.
    pub placements: Vec<ModelPlacement>,

    /// Unique decoded model textures referenced by model sections.
    pub model_textures: Vec<SceneTexture>,

    /// Terrain cells, spawn-camera mesh groups, tables and pass states.
    pub terrain: TerrainScene,

    /// Owned terrain source retained for camera-relative LOD rebuilds.
    pub terrain_source: TerrainSource,

    /// Decoded terrain atlas block textures.
    pub terrain_textures: Vec<SceneTexture>,

    /// Decoded indexed lightmap textures in `.lmp` chunk order.
    pub lightmap_textures: Vec<SceneTexture>,

    /// Decoded `.olm` object lightmap pages in first-binding order.
    pub object_lightmap_textures: Vec<SceneTexture>,
}

/// Loaded character-model collision sphere relative to its gameplay agent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActorModelBounds {
    /// Raw mission task index owning the soldier placement.
    pub raw_task_index: usize,

    /// Render-local offset from the agent's authored position to the loaded
    /// character model bounds centre.
    pub center_offset: igix_core::RenderPosition,

    /// Radius enclosing the loaded character model bounds in metres.
    pub radius: f32,
}

/// World sky, lighting, statistics, dynamics, HUD and presentation inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldPresentation {
    /// Flat-sky dome parameters, cloud layers and decoded cloud textures.
    pub sky: SkyScene,

    /// Static mission-start lighting, fog categories and terrain palette.
    pub lighting: LightingScene,

    /// Mission mipmap sampling control and preserved authored metadata.
    pub mipmap: crate::MipmapScene,

    /// Mission LOD scales, explicit model distances and resolved LOD chains.
    pub lod: crate::LodScene,

    /// Loaded models rendered for transient gameplay effect instances.
    pub effect_models: crate::EffectModelScene,

    /// Structural counts for diagnostics, tests and the debug HUD.
    pub stats: WorldStats,

    /// Runtime animation, look-aiming, patrol and vehicle/train motion data.
    pub dynamics: crate::SceneDynamics,

    /// Decoded status-screen HUD sprites for the gameplay overlay.
    pub hud: crate::HudScene,

    /// Selectable object model variants grouped by owning raw task index.
    pub presentation_objects: Vec<crate::PresentationObjectPlacement>,

    /// Decoded retail pointer sprite for the software game cursor.
    pub cursor: crate::CursorScene,

    /// Decoded first-person hand and weapon view-model meshes.
    pub view_model: crate::ViewModelScene,

    /// Decoded authored effect sprites, decals and snow art.
    pub effect_art: crate::EffectArtScene,
}
