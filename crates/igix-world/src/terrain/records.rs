//! Terrain cell, mesh and scene record definitions.

use super::*;

/// One control-tree cell in raw coordinates and render-local bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainCell {
    /// Control-cell table index; zero is the unused null cell.
    pub index: usize,

    /// Parent control cell index when reached from the root.
    pub parent: Option<usize>,

    /// Computed traversal depth with root at zero.
    pub level: u8,

    /// Accumulated three-bit orientation flags.
    pub orientation: u8,

    /// Raw active-child mask byte from the control record.
    pub active_mask: u8,

    /// Cell half-extent in render-local metres.
    pub half_extent: f32,

    /// Geometry block byte offset when this cell was reached from the root.
    pub geometry_offset: Option<u32>,

    /// Index into the parsed `.cmd` block list for the geometry offset.
    pub geometry_block_index: Option<usize>,

    /// Whether this cell is a traversal leaf with no active child slots.
    pub leaf: bool,

    /// Computed cell centre in raw z-up coordinates.
    pub center_raw: RawPosition,

    /// Cell centre rebased into render-local metres.
    pub center_local: RenderPosition,

    /// Render-local axis-aligned bounds used as a visibility input.
    pub bounds: crate::geometry::AxisAlignedBounds,
}

/// One `TextureModifier` task snapped into raw grid placement.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainModifierPlacement {
    /// Snapped raw grid origin before scale maps positions to indices.
    pub origin_raw: RawPosition,

    /// Index in the mission's typed `TextureModifier` task list.
    pub task_index: usize,

    /// Terrain material table index selected by matching vertices.
    pub material_index: i32,

    /// Terrain cell level controlling the grid cell size.
    pub level: u8,

    /// Bitmap table slot selecting the 1-bit coverage mask.
    pub bitmap_id: i32,

    /// Power-of-two bitmap count along each grid axis.
    pub grid_count: u32,

    /// Raw-space index scale derived from tile shift and bitmap count.
    pub grid_scale: f64,

    /// Editor flag preserved from the task record.
    pub is_edit: bool,
}

/// One `HeightMap` task snapped into raw grid placement.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainHeightMapPlacement {
    /// Index in the mission's typed `HeightMap` task list.
    pub task_index: usize,

    /// Terrain cell level controlling the grid cell size.
    pub level: u8,

    /// Height table slot selecting the bordered signed-sample grid.
    pub bitmap_id: i32,

    /// Power-of-two height grid count along each axis.
    pub grid_count: u32,

    /// Raw-space index scale derived from tile shift and bitmap count.
    pub grid_scale: f64,

    /// Normal smoothing count preserved from the task record.
    pub normal_smooth: i32,

    /// Blur smoothing count preserved from the task record.
    pub blur_smooth: i32,

    /// Snapped raw grid origin used by the deferred displacement path.
    pub origin_raw: RawPosition,
}

/// One `TerrainLightMap` task resolved to a `.lmp` chunk and UV placement.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainLightmapPlacement {
    /// Index in the mission's typed `TerrainLightMap` task list.
    pub task_index: usize,

    /// Script `TextureIndex` selecting the lightmap chunk.
    pub texture_index: i32,

    /// Resolved `.lmp` chunk sequence index.
    pub chunk_index: usize,

    /// Terrain cell level controlling snapped bounds and UV scale.
    pub level: u8,

    /// Chunk dimension and texel density.
    pub density: u32,

    /// World-XY-to-UV scale after the recovered `/256` conversion.
    pub world_uv_scale: f32,

    /// Half-texel UV offset for the chunk density.
    pub texel_offset: f32,

    /// Snapped raw grid origin used as the lightmap UV offset.
    pub origin_raw: RawPosition,

    /// Snapped grid centre used to test leaf-cell coverage.
    pub center_raw: RawPosition,
}

/// Lightmap texture binding attached to a terrain mesh group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainLightmapBinding {
    /// Index into the scene lightmap texture table.
    pub texture_index: usize,

    /// Index of the contributing `TerrainLightMap` placement.
    pub task_index: usize,
}

/// One vertex in a cell/material terrain render group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainMeshVertex {
    /// Render-local vertex position at morph weight zero.
    pub position: RenderPosition,

    /// Render-local vertex position at morph weight one.
    pub coarse_position: RenderPosition,

    /// Normalized engine-space vertex normal.
    pub normal: crate::geometry::SceneNormal,

    /// Primary texture coordinate for this layer group.
    pub base_uv: TextureCoordinate,

    /// Multiplicative lightmap coordinate when a lightmap covers the cell.
    pub lightmap_uv: TextureCoordinate,

    /// Render-local reference position used to compute the live morph weight.
    pub morph_origin: RenderPosition,

    /// Raw-unit morph scale converted to metres for this vertex's cell level.
    pub morph_unit: f32,

    /// Reference group-A heightmap displacement in metres for level 14.
    pub morph_displacement: f32,

    /// Crossfade mask formula mode evaluated by the terrain vertex shader.
    pub mask_mode: u8,

    /// Surface projection UV scale per render-local metre of movement.
    pub uv_scale: f32,

    /// Surface projection axis selection mode for live UV recomputation.
    pub uv_axis_mode: u8,

    /// Lightmap projection scale per render-local metre of movement.
    pub lightmap_uv_scale: f32,
}

/// One cell/material draw group for the terrain base or additive pass.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainMeshGroup {
    /// Control-cell index owning this group.
    pub cell_index: usize,

    /// Material table index evaluated for this group's masks and textures.
    pub material_index: i32,

    /// Terrain cell level used for material projection and lightmap scale.
    pub level: u8,

    /// Projection-B terrain texture index for the base pass.
    pub base_texture_index: usize,

    /// Projection-A terrain texture index retained for secondary layers.
    pub secondary_texture_index: usize,

    /// Lightmap binding when the cell is covered by a resolved lightmap task.
    pub lightmap: Option<TerrainLightmapBinding>,

    /// Whether this is the first emitted group for its spatial cell instance.
    pub cell_primary: bool,

    /// Cell vertices in render-local metres with per-vertex masks and UVs.
    pub vertices: Vec<TerrainMeshVertex>,

    /// Triangle indices into `vertices` preserving the cell triangle list.
    pub indices: Vec<u32>,

    /// Base or additive draw role for this material group.
    pub pass: TerrainPass,

    /// Render-local bounds of the cell vertices.
    pub bounds: crate::geometry::AxisAlignedBounds,
}

/// Terrain cells, mesh groups, tile maps, materials and modifier records.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainGeometryRecord {
    /// Control cells in table order, including index zero.
    pub cells: Vec<TerrainCell>,

    /// Leaf-cell geometry groups for base, additive and lightmap passes.
    pub mesh_groups: Vec<TerrainMeshGroup>,

    /// Validated 8x8 tile maps copied from the terrain script extraction.
    pub tile_maps: Vec<TerrainTileMap>,

    /// Validated 32-level material records copied from extraction.
    pub materials: Vec<TerrainMaterial>,

    /// Snapped texture-modifier placements in task order.
    pub modifiers: Vec<TerrainModifierPlacement>,

    /// Snapped heightmap placements in task order.
    pub height_maps: Vec<TerrainHeightMapPlacement>,

    /// Snapped terrain hole discard placements in task order.
    pub discards: Vec<TerrainDiscardPlacement>,
}

/// Terrain lightmaps and per-pass draw states.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainLighting {
    /// Lightmap placements in task order.
    pub lightmaps: Vec<TerrainLightmapPlacement>,

    /// Explicit base, additive and lightmap terrain draw states.
    pub pass_states: TerrainPassStates,
}

/// Complete terrain scene data with original material tables.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainScene {
    /// Terrain cells, mesh groups, tile maps, materials and modifier records.
    pub geometry: TerrainGeometryRecord,

    /// Terrain lightmaps and per-pass draw states.
    pub lighting: TerrainLighting,
}
