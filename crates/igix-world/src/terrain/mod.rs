//! Terrain control cells, material assignment, multi-pass meshes and lightmaps.

use std::collections::BTreeSet;

use igix_core::{RawPosition, RenderPosition};
use igix_mission::{MissionData, TerrainMaterial, TerrainTileMap};

use crate::error::WorldError;
use crate::geometry::raw_to_local;
use crate::material::{TerrainPass, TerrainPassStates};
use crate::texture::TextureCoordinate;

pub(crate) mod collision;
pub(crate) mod control;
pub(crate) mod discards;
pub(crate) mod heights;
pub(crate) mod lightmaps;
pub(crate) mod load;
pub(crate) mod materials;
pub(crate) mod mesh;
pub(crate) mod projection;
pub(crate) mod source;

pub use collision::{TerrainCollider, TerrainCollisionHit};
pub use discards::TerrainDiscardPlacement;
pub(crate) use load::{TerrainLoad, TerrainLoadStats, TerrainTextures};
pub use source::TerrainSource;

mod records;

pub use records::{
    TerrainCell, TerrainGeometryRecord, TerrainHeightMapPlacement, TerrainLighting,
    TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup, TerrainMeshVertex,
    TerrainModifierPlacement, TerrainScene,
};

/// Recovered default scene grid size controlling terrain LOD thresholds.
///
/// `GetTerrainGridResolution` reads `PlayerProfile::optionFlags` written by
/// `GOGfxPerformance`: `0x10` selects level `0x60` (96), otherwise `0x20`
/// selects `0x81` (129), otherwise the default level `0xa3` (163). Detail
/// projection scaling divides that level and the result clamps to at least
/// `70`. Profile graphics options are excluded from this audit, so IGIX uses
/// the default-flags level `0xa3` = 163.
pub const TERRAIN_LOD_GRID_SIZE: i32 = 163;

impl TerrainScene {
    /// Builds an empty terrain scene for levels without a usable control table.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            geometry: TerrainGeometryRecord {
                cells: Vec::new(),
                mesh_groups: Vec::new(),
                tile_maps: Vec::new(),
                materials: Vec::new(),
                modifiers: Vec::new(),
                height_maps: Vec::new(),
                discards: Vec::new(),
            },
            lighting: TerrainLighting {
                lightmaps: Vec::new(),
                pass_states: TerrainPassStates::baseline(),
            },
        }
    }

    /// Returns sorted base texture indices used by one terrain draw pass.
    #[must_use]
    pub fn pass_texture_indices(
        &self,
        pass: crate::material::TerrainPass,
    ) -> std::collections::BTreeSet<usize> {
        self.geometry
            .mesh_groups
            .iter()
            .filter(|group| group.pass == pass)
            .map(|group| group.base_texture_index)
            .collect()
    }

    /// Returns sorted lightmap texture indices referenced by terrain groups.
    #[must_use]
    pub fn lightmap_texture_indices(&self) -> std::collections::BTreeSet<usize> {
        self.geometry
            .mesh_groups
            .iter()
            .filter_map(|group| group.lightmap.map(|binding| binding.texture_index))
            .collect()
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
    let tile_maps = mission.world_state.terrain.tile_maps.clone();
    let materials = mission.world_state.terrain.materials.clone();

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

    for modifier in &mission.environment_state.texture_modifiers {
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
