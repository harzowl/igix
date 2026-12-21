//! Terrain material projection evaluation for cell-centre UV bases.

use igix_core::RawPosition;
use igix_mission::TerrainTileMap;

use crate::error::WorldError;

use super::materials::MaterialSetup;

/// Projection evaluated at a cell centre for one material and layer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MaterialProjection {
    /// Base U offset from the material coordinate shift.
    pub base_x: f32,

    /// Base V offset paired with X/Y projection planes.
    pub base_y: f32,

    /// Base V offset paired with Z projection planes.
    pub base_z: f32,

    /// Per-relative-unit UV weight applied to vertex offsets.
    pub weight: f32,

    /// Terrain atlas texture index selected by the tile map.
    pub texture_index: usize,
}

/// Selected layer data before evaluating a material projection.
struct ProjectionSource<'a> {
    /// Scale after validity fallback.
    scale: f32,

    /// Tile map selected by the level record.
    tile_map: &'a TerrainTileMap,

    /// Coordinate right shift derived from the layer and cell level.
    shift: i32,
}

impl MaterialSetup {
    /// Evaluates one material projection at a cell centre for layer 0 or 1.
    pub(crate) fn project_material(
        &self,
        material_index: i32,
        level: u8,
        center_raw: RawPosition,
        layer: u8,
    ) -> Result<MaterialProjection, WorldError> {
        let source = projection_source(self, material_index, level, layer)?;
        let rounded_x = round_half_away(f64::from(source.scale) * center_raw.x);
        let rounded_y = round_half_away(f64::from(source.scale) * center_raw.y);
        let rounded_z = round_half_away(f64::from(source.scale) * center_raw.z);
        let coord_x = rounded_x >> source.shift;
        let coord_y = rounded_y >> source.shift;
        let coord_z = rounded_z >> source.shift;
        let tile_column = ((coord_x & 0x7ff) >> 8) as usize;
        let tile_row = ((coord_y & 0x7ff) >> 8) as usize;
        let texture_index =
            usize::from(source.tile_map.tiles[(tile_row & 7) * 8 + (tile_column & 7)]);
        let half_size = ((1_u64 << (30 - u32::from(level))) as f32).max(1.0);
        let scale_factor = if layer == 0 { 0.5 } else { 1.0 };

        Ok(MaterialProjection {
            base_x: ((coord_x & 0xff) as f32 + 1.0) / 256.0,
            base_y: ((coord_y & 0xff) as f32 + 1.0) / 256.0,
            base_z: ((coord_z & 0xff) as f32 + 1.0) / 256.0,
            weight: source.scale / half_size * scale_factor,
            texture_index,
        })
    }
}

/// Resolves the material level record, scale fallback, tile map and shift.
fn projection_source<'a>(
    setup: &'a MaterialSetup,
    material_index: i32,
    level: u8,
    layer: u8,
) -> Result<ProjectionSource<'a>, WorldError> {
    let material = setup
        .materials
        .iter()
        .find(|entry| entry.material_index == material_index)
        .ok_or_else(|| {
            WorldError::terrain(
                "terrain/terrain.qvm",
                format!("material {material_index} is not defined"),
            )
        })?;
    let record = material.levels.get(usize::from(level)).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.qvm",
            format!("material {material_index} lacks level {level}"),
        )
    })?;
    let (raw_scale, tile_set, shift_base) = if layer == 0 {
        (record.scale_x, record.tile_set_x, 23)
    } else {
        (record.scale_y, record.tile_set_y, 22)
    };
    let scale = if raw_scale.is_finite() && raw_scale > 0.0 && raw_scale <= 4096.0 {
        raw_scale
    } else {
        0.5
    };
    let tile_map = setup
        .tile_maps
        .iter()
        .find(|tile_map| tile_map.tile_set_index == tile_set)
        .ok_or_else(|| {
            WorldError::terrain(
                "terrain/terrain.qvm",
                format!("tile set {tile_set} is not defined"),
            )
        })?;

    Ok(ProjectionSource {
        scale,
        tile_map,
        shift: (shift_base - i32::from(level)) & 31,
    })
}

/// Rounds a floating value half away from zero like the recovered helpers.
pub(crate) fn round_half_away(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}
