//! Terrain control cells, material assignment, multi-pass meshes and lightmaps.

use std::collections::BTreeSet;

use igix_core::{RawPosition, RenderPosition};
use igix_mission::{MissionData, TerrainMaterial, TerrainTileMap};

use crate::error::WorldError;
use crate::geometry::raw_to_local;
use crate::material::{TerrainPass, TerrainPassStates};
use crate::texture::TextureCoordinate;

mod collision;
mod control;
mod discards;
mod heights;
mod lightmaps;
mod load;
mod materials;
mod mesh;
mod projection;
mod source;

pub use collision::{TerrainCollider, TerrainCollisionHit};
pub use discards::TerrainDiscardPlacement;
pub(crate) use lightmaps::{find_covering_placement, lightmap_uv};
pub(crate) use load::{TerrainLoad, TerrainLoadStats, TerrainTextures, load_terrain};
pub use source::TerrainSource;

/// Recovered default scene grid size controlling terrain LOD thresholds.
///
/// The retail default profile graphics performance flags (`0`) select the
/// `0xa3` quality level used by the terrain grid and morph formulas.
pub const TERRAIN_LOD_GRID_SIZE: i32 = 163;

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

    /// Computed cell centre in raw z-up coordinates.
    pub center_raw: RawPosition,

    /// Cell centre rebased into render-local metres.
    pub center_local: RenderPosition,

    /// Cell half-extent in render-local metres.
    pub half_extent: f32,

    /// Render-local axis-aligned bounds used as a visibility input.
    pub bounds: crate::geometry::AxisAlignedBounds,

    /// Geometry block byte offset when this cell was reached from the root.
    pub geometry_offset: Option<u32>,

    /// Index into the parsed `.cmd` block list for the geometry offset.
    pub geometry_block_index: Option<usize>,

    /// Whether this cell is a traversal leaf with no active child slots.
    pub leaf: bool,
}

/// One `TextureModifier` task snapped into raw grid placement.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainModifierPlacement {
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

    /// Snapped raw grid origin before scale maps positions to indices.
    pub origin_raw: RawPosition,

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

    /// Snapped raw grid origin used by the deferred displacement path.
    pub origin_raw: RawPosition,

    /// Raw-space index scale derived from tile shift and bitmap count.
    pub grid_scale: f64,

    /// Normal smoothing count preserved from the task record.
    pub normal_smooth: i32,

    /// Blur smoothing count preserved from the task record.
    pub blur_smooth: i32,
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

    /// Snapped raw grid origin used as the lightmap UV offset.
    pub origin_raw: RawPosition,

    /// Snapped grid centre used to test leaf-cell coverage.
    pub center_raw: RawPosition,

    /// World-XY-to-UV scale after the recovered `/256` conversion.
    pub world_uv_scale: f32,

    /// Half-texel UV offset for the chunk density.
    pub texel_offset: f32,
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

    /// Base or additive draw role for this material group.
    pub pass: TerrainPass,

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

    /// Render-local bounds of the cell vertices.
    pub bounds: crate::geometry::AxisAlignedBounds,
}

/// Complete terrain scene data with original material tables.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainScene {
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

    /// Lightmap placements in task order.
    pub lightmaps: Vec<TerrainLightmapPlacement>,

    /// Explicit base, additive and lightmap terrain draw states.
    pub pass_states: TerrainPassStates,
}

impl TerrainScene {
    /// Builds an empty terrain scene for levels without a usable control table.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            cells: Vec::new(),
            mesh_groups: Vec::new(),
            tile_maps: Vec::new(),
            materials: Vec::new(),
            modifiers: Vec::new(),
            height_maps: Vec::new(),
            discards: Vec::new(),
            lightmaps: Vec::new(),
            pass_states: TerrainPassStates::baseline(),
        }
    }
}

/// Builds the render-local bounds of one raw cell centre and half extent.
fn cell_bounds(
    center_local: RenderPosition,
    half_extent: f32,
) -> crate::geometry::AxisAlignedBounds {
    crate::geometry::AxisAlignedBounds {
        min: RenderPosition {
            x: center_local.x - half_extent,
            y: center_local.y - half_extent,
            z: center_local.z - half_extent,
        },
        max: RenderPosition {
            x: center_local.x + half_extent,
            y: center_local.y + half_extent,
            z: center_local.z + half_extent,
        },
    }
}

/// Render-local centre, half extent and bounds of one terrain cell.
pub(super) struct CellGeometry {
    /// Cell centre rebased into render-local metres.
    pub(super) center_local: RenderPosition,

    /// Cell half-extent in render-local metres.
    pub(super) half_extent: f32,

    /// Render-local axis-aligned bounds used for visibility culling.
    pub(super) bounds: crate::geometry::AxisAlignedBounds,
}

/// Converts one raw cell centre into render-local bounds and half extent.
fn cell_geometry(
    center_raw: RawPosition,
    level: u8,
    origin_raw: RawPosition,
) -> Result<CellGeometry, WorldError> {
    if level > 30 {
        return Err(WorldError::terrain(
            "terrain/terrain.ctr",
            format!("cell level {level} exceeds 30"),
        ));
    }

    let half_raw = (1_u64 << (30 - u32::from(level))) as f64;
    let center_local = raw_to_local(center_raw, origin_raw);
    let half_extent = (half_raw / 4096.0) as f32;

    Ok(CellGeometry {
        center_local,
        half_extent,
        bounds: cell_bounds(center_local, half_extent),
    })
}

/// Rejects non-finite task positions before snapping or sampling.
pub(super) fn validate_finite_position(
    position: igix_mission::ObjectPosition,
    context: &str,
) -> Result<(), WorldError> {
    if position.x.is_finite() && position.y.is_finite() && position.z.is_finite() {
        return Ok(());
    }

    Err(WorldError::terrain(context, "task position must be finite"))
}

/// Validated tile maps and material levels copied from mission extraction.
pub(super) struct ValidatedTables {
    /// Validated 8x8 tile maps in extraction order.
    pub(super) tile_maps: Vec<TerrainTileMap>,

    /// Validated 32-level material records in extraction order.
    pub(super) materials: Vec<TerrainMaterial>,
}

/// Validates terrain table references shared by material and mesh builders.
fn validate_tables(
    mission: &MissionData,
    terrain_texture_count: usize,
) -> Result<ValidatedTables, WorldError> {
    let tile_maps = mission.terrain.tile_maps.clone();
    let materials = mission.terrain.materials.clone();

    validate_material_tables(&tile_maps, &materials)?;
    validate_reachable_tile_maps(mission, &tile_maps, &materials, terrain_texture_count)?;

    Ok(ValidatedTables {
        tile_maps,
        materials,
    })
}

/// Validates material level counts, tile-set references and material zero.
fn validate_material_tables(
    tile_maps: &[TerrainTileMap],
    materials: &[TerrainMaterial],
) -> Result<(), WorldError> {
    for material in materials {
        if material.levels.len() != 32 {
            return Err(WorldError::terrain(
                "terrain/terrain.qvm",
                format!(
                    "material {} has {} level records instead of 32",
                    material.material_index,
                    material.levels.len()
                ),
            ));
        }

        for level in &material.levels {
            validate_tile_set(tile_maps, level.tile_set_x, material.material_index)?;
            validate_tile_set(tile_maps, level.tile_set_y, material.material_index)?;
        }
    }

    if materials
        .iter()
        .any(|material| material.material_index == 0)
    {
        return Ok(());
    }

    Err(WorldError::terrain(
        "terrain/terrain.qvm",
        "terrain material 0 is required as the default material",
    ))
}

/// Validates atlas texture indices only for tile maps reachable from active materials.
fn validate_reachable_tile_maps(
    mission: &MissionData,
    tile_maps: &[TerrainTileMap],
    materials: &[TerrainMaterial],
    terrain_texture_count: usize,
) -> Result<(), WorldError> {
    let mut reachable_materials = BTreeSet::from([0_i32]);

    for modifier in &mission.texture_modifiers {
        reachable_materials.insert(modifier.material_index);
    }

    let referenced_tile_sets: BTreeSet<i32> = materials
        .iter()
        .filter(|material| reachable_materials.contains(&material.material_index))
        .flat_map(|material| {
            material
                .levels
                .iter()
                .flat_map(|level| [level.tile_set_x, level.tile_set_y])
        })
        .collect();

    for tile_map in tile_maps {
        if !referenced_tile_sets.contains(&tile_map.tile_set_index) {
            continue;
        }

        for (index, tile) in tile_map.tiles.iter().enumerate() {
            if usize::from(*tile) >= terrain_texture_count {
                return Err(WorldError::terrain(
                    "terrain/terrain.qvm",
                    format!(
                        "tile map {} entry {index} references texture {} outside {} blocks",
                        tile_map.tile_set_index, tile, terrain_texture_count
                    ),
                ));
            }
        }
    }

    Ok(())
}

/// Requires one material projection tile-set index to name a defined tile map.
fn validate_tile_set(
    tile_maps: &[TerrainTileMap],
    index: i32,
    material_index: i32,
) -> Result<(), WorldError> {
    if tile_maps
        .iter()
        .any(|tile_map| tile_map.tile_set_index == index)
    {
        return Ok(());
    }

    Err(WorldError::terrain(
        "terrain/terrain.qvm",
        format!("material {material_index} references undefined tile set {index}"),
    ))
}
