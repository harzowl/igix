//! Terrain tile-map and material-table extraction from terrain callbacks.

use igix_qvm::{RecordedCall, Value};

use crate::error::{MissionError, MissionErrorKind};
use crate::value::{value_float, value_int};

/// Maximum tile-set index accepted by the 64-slot terrain tile-map table.
const MAX_TILE_SET_INDEX: i32 = 63;

/// Maximum material index accepted by the 32-slot terrain material table.
const MAX_MATERIAL_INDEX: i32 = 31;

/// Number of levels stored in each terrain material record.
const MATERIAL_LEVEL_COUNT: usize = 32;

/// Number of fields stored in each terrain material level record.
const MATERIAL_LEVEL_FIELDS: usize = 7;

/// Expected callback argument count for `CreateTerrainTileMap`.
const TILE_MAP_ARGUMENTS: usize = 65;

/// Expected callback argument count for `CreateTerrainMaterial`.
const MATERIAL_ARGUMENTS: usize = 2 + MATERIAL_LEVEL_COUNT * MATERIAL_LEVEL_FIELDS;

/// One 8x8 terrain texture tile map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainTileMap {
    /// First callback argument selecting a table slot in `0..=63`.
    pub tile_set_index: i32,

    /// Sixty-four row-major terrain texture indices.
    pub tiles: Vec<u8>,
}

/// One 32-level terrain material table entry extracted from a callback.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainMaterial {
    /// First callback argument selecting a material slot in `0..=31`.
    pub material_index: i32,

    /// Terrain surface material id returned by terrain point queries.
    ///
    /// Recovered `FindTerrainCellAtPoint` selects the material row through the
    /// matching texture modifier and returns this unsigned byte as the surface
    /// material id used by collision and footstep consumers.
    pub stored_field: i32,

    /// Thirty-two level records in level order.
    pub levels: Vec<TerrainMaterialLevel>,
}

/// One seven-field terrain material level record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainMaterialLevel {
    /// Field zero boolean/int flag stored as zero or one.
    ///
    /// Unused metadata: written at material row offset `+0x04` by
    /// `CreateTerrainMaterialHandler`; no recovered runtime reader references it.
    pub flag: i32,

    /// Unconfirmed first real field.
    ///
    /// Unused metadata: written at material row offset `+0x08` by
    /// `CreateTerrainMaterialHandler`; no recovered runtime reader references it.
    pub first_real: f32,

    /// Unconfirmed second real field.
    ///
    /// Unused metadata: written at material row offset `+0x0c` by
    /// `CreateTerrainMaterialHandler`; no recovered runtime reader references it.
    pub second_real: f32,

    /// X projection scale after the documented half-scale handler conversion.
    pub scale_x: f32,

    /// X projection tile-set index.
    pub tile_set_x: i32,

    /// Y projection scale after the documented half-scale handler conversion.
    pub scale_y: f32,

    /// Y projection tile-set index.
    pub tile_set_y: i32,
}

/// Extracted terrain tile-map and material tables from bootstrap callbacks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TerrainTables {
    /// Tile maps in callback order.
    pub tile_maps: Vec<TerrainTileMap>,

    /// Materials in callback order.
    pub materials: Vec<TerrainMaterial>,
}

impl TerrainTables {
    /// Resolves the tile-map table entry stored at the requested slot index.
    #[must_use]
    pub fn tile_map(&self, index: i32) -> Option<&TerrainTileMap> {
        self.tile_maps
            .iter()
            .find(|tile_map| tile_map.tile_set_index == index)
    }

    /// Resolves the terrain material stored at the requested slot index.
    #[must_use]
    pub fn material(&self, index: i32) -> Option<&TerrainMaterial> {
        self.materials
            .iter()
            .find(|material| material.material_index == index)
    }
}

impl TerrainTileMap {
    /// Extracts one `CreateTerrainTileMap` callback.
    pub(crate) fn extract(call: &RecordedCall) -> Result<Self, MissionError> {
        if call.arguments.len() != TILE_MAP_ARGUMENTS {
            return Err(MissionError::at(
                MissionErrorKind::MalformedCallback,
                &call.script,
                call.pc,
                format!(
                    "CreateTerrainTileMap expects {TILE_MAP_ARGUMENTS} arguments, found {}",
                    call.arguments.len()
                ),
            ));
        }

        let tile_set_index = value_int(
            &call.arguments[0],
            &call.script,
            call.pc,
            "CreateTerrainTileMap.tileSet",
        )?;

        validate_index(
            tile_set_index,
            0,
            MAX_TILE_SET_INDEX,
            &call.script,
            call.pc,
            "tile-set index",
        )?;

        let mut tiles = Vec::with_capacity(64);

        for (index, value) in call.arguments[1..].iter().enumerate() {
            let tile = value_int(
                value,
                &call.script,
                call.pc,
                &format!("CreateTerrainTileMap.tile[{index}]"),
            )?;

            validate_index(
                tile,
                0,
                255,
                &call.script,
                call.pc,
                &format!("tile index {index}"),
            )?;
            tiles.push(tile as u8);
        }

        Ok(Self {
            tile_set_index,
            tiles,
        })
    }
}

impl TerrainMaterial {
    /// Extracts one `CreateTerrainMaterial` callback with all 32 seven-field levels.
    pub(crate) fn extract(call: &RecordedCall) -> Result<Self, MissionError> {
        if call.arguments.len() != MATERIAL_ARGUMENTS {
            return Err(MissionError::at(
                MissionErrorKind::MalformedCallback,
                &call.script,
                call.pc,
                format!(
                    "CreateTerrainMaterial expects {MATERIAL_ARGUMENTS} arguments, found {}",
                    call.arguments.len()
                ),
            ));
        }

        let material_index = value_int(
            &call.arguments[0],
            &call.script,
            call.pc,
            "CreateTerrainMaterial.material",
        )?;

        validate_index(
            material_index,
            0,
            MAX_MATERIAL_INDEX,
            &call.script,
            call.pc,
            "material index",
        )?;

        let stored_field = value_int(
            &call.arguments[1],
            &call.script,
            call.pc,
            "CreateTerrainMaterial.storedField",
        )?;

        validate_index(
            stored_field,
            0,
            255,
            &call.script,
            call.pc,
            "stored material id",
        )?;

        let mut levels = Vec::with_capacity(MATERIAL_LEVEL_COUNT);

        for level_index in 0..MATERIAL_LEVEL_COUNT {
            let base = 2 + level_index * MATERIAL_LEVEL_FIELDS;

            levels.push(extract_material_level(
                &call.arguments[base..base + MATERIAL_LEVEL_FIELDS],
                &call.script,
                call.pc,
                level_index,
            )?);
        }

        Ok(Self {
            material_index,
            stored_field,
            levels,
        })
    }
}

/// Decodes one seven-field terrain material level slice.
fn extract_material_level(
    values: &[Value],
    script: &str,
    pc: usize,
    level_index: usize,
) -> Result<TerrainMaterialLevel, MissionError> {
    let context = format!("CreateTerrainMaterial.level[{level_index}]");
    let flag = flag_value(&values[0], script, pc, &format!("{context}.flag"))?;

    let first_real = value_float(&values[1], script, pc, &format!("{context}.firstReal"))?;
    let second_real = value_float(&values[2], script, pc, &format!("{context}.secondReal"))?;
    let scale_x = value_float(&values[3], script, pc, &format!("{context}.scaleX"))? * 0.5;
    let tile_set_x = value_int(&values[4], script, pc, &format!("{context}.tileSetX"))?;
    let scale_y = value_float(&values[5], script, pc, &format!("{context}.scaleY"))? * 0.5;
    let tile_set_y = value_int(&values[6], script, pc, &format!("{context}.tileSetY"))?;

    validate_index(
        tile_set_x,
        0,
        MAX_TILE_SET_INDEX,
        script,
        pc,
        &format!("{context}.tileSetX"),
    )?;
    validate_index(
        tile_set_y,
        0,
        MAX_TILE_SET_INDEX,
        script,
        pc,
        &format!("{context}.tileSetY"),
    )?;

    Ok(TerrainMaterialLevel {
        flag,
        first_real,
        second_real,
        scale_x,
        tile_set_x,
        scale_y,
        tile_set_y,
    })
}

/// Converts an integer or TRUE/FALSE flag symbol into zero or one.
fn flag_value(value: &Value, script: &str, pc: usize, context: &str) -> Result<i32, MissionError> {
    match value {
        Value::Identifier { name } if name.eq_ignore_ascii_case("TRUE") => Ok(1),
        Value::Identifier { name } if name.eq_ignore_ascii_case("FALSE") => Ok(0),
        Value::Int { value } => Ok(*value),
        other => Err(MissionError::at(
            MissionErrorKind::InvalidValue,
            script,
            pc,
            format!("{context}: expected flag, found {}", other.kind_name()),
        )),
    }
}

/// Validates an integer field inside an inclusive range.
fn validate_index(
    value: i32,
    minimum: i32,
    maximum: i32,
    script: &str,
    pc: usize,
    context: &str,
) -> Result<(), MissionError> {
    if !(minimum..=maximum).contains(&value) {
        return Err(MissionError::at(
            MissionErrorKind::OutOfRange,
            script,
            pc,
            format!("{context} {value} outside {minimum}..={maximum}"),
        ));
    }

    Ok(())
}
