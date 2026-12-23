//! Terrain material tables, texture modifiers and heightmap placements.

use igix_core::RawPosition;
use igix_formats_terrain::{BitmapGrid, GridEntry, HeightGrid};
use igix_mission::{HeightMapTask, MissionData, TerrainMaterial, TerrainTileMap};

pub(crate) use super::projection::{MaterialProjection, round_half_away};
use crate::error::WorldError;
use crate::terrain::{TerrainHeightMapPlacement, TerrainModifierPlacement, validate_tables};

/// Resolved material table, modifiers and sampling parameters for mesh assembly.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MaterialSetup {
    /// Validated 8x8 tile maps copied from mission extraction.
    pub tile_maps: Vec<TerrainTileMap>,

    /// Validated 32-level material records copied from mission extraction.
    pub materials: Vec<TerrainMaterial>,

    /// Paired public modifier placement and internal sampler entries in task order.
    pub modifiers: Vec<ModifierEntry>,

    /// Public snapped heightmap placements in task order.
    pub height_maps: Vec<TerrainHeightMapPlacement>,

    /// Number of decoded terrain atlas textures.
    pub terrain_texture_count: usize,
}

/// One terrain modifier placement with its aligned runtime sampler.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ModifierEntry {
    /// Public snapped placement projected into the terrain scene.
    pub(crate) placement: TerrainModifierPlacement,

    /// Internal sampler evaluated for vertex material selection.
    sampler: ModifierSampler,
}

impl MaterialSetup {
    /// Projects public modifier placements in task order.
    pub(crate) fn scene_modifiers(&self) -> impl Iterator<Item = TerrainModifierPlacement> + '_ {
        self.modifiers.iter().map(|entry| entry.placement.clone())
    }
}

/// Internal sampling data for one `TextureModifier` task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModifierSampler {
    /// Material index returned when this coverage mask matches.
    pub material_index: i32,

    /// Bitmap table slot sampled by the single-cell mask test.
    pub bitmap_index: usize,

    /// Snapped raw grid origin along X.
    pub origin_x: f64,

    /// Snapped raw grid origin along Y.
    pub origin_y: f64,

    /// Raw-offset-to-grid-index scale.
    pub scale: f64,
}

impl MaterialSetup {
    /// Builds validated terrain tables plus snapped modifier and heightmap placements.
    pub(crate) fn build(
        mission: &MissionData,
        bitmaps: &BitmapGrid<'_>,
        heights: Option<&HeightGrid<'_>>,
        terrain_texture_count: usize,
    ) -> Result<Self, WorldError> {
        let tables = validate_tables(mission, terrain_texture_count)?;
        let materials = tables.materials;
        let tile_maps = tables.tile_maps;
        let mut modifiers = Vec::with_capacity(mission.environment_state.texture_modifiers.len());

        for (task_index, task) in mission
            .environment_state
            .texture_modifiers
            .iter()
            .enumerate()
        {
            let built = build_modifier(task_index, task, bitmaps, &materials)?;

            modifiers.push(ModifierEntry {
                placement: built.placement,
                sampler: built.sampler,
            });
        }

        let height_maps = build_heightmaps(&mission.environment_state.height_maps, heights)?;

        Ok(Self {
            tile_maps,
            materials,
            modifiers,
            height_maps,
            terrain_texture_count,
        })
    }

    /// Samples terrain modifiers in reverse registration order with single-cell masks.
    pub(crate) fn sample_material(&self, bitmaps: &BitmapGrid<'_>, raw_x: f64, raw_y: f64) -> i32 {
        for entry in self.modifiers.iter().rev() {
            if modifier_matches(&entry.sampler, bitmaps, raw_x, raw_y) {
                return entry.sampler.material_index;
            }
        }

        0
    }

    /// Resolves the authored surface material id for one raw terrain point.
    pub(crate) fn material_id(
        &self,
        bitmaps: &BitmapGrid<'_>,
        raw_x: f64,
        raw_y: f64,
    ) -> Option<i16> {
        let material_index = self.sample_material(bitmaps, raw_x, raw_y);
        let material = self
            .materials
            .iter()
            .find(|material| material.material_index == material_index)?;

        i16::try_from(material.stored_field).ok()
    }
}

/// Builds snapped heightmap placements when a height grid is available.
fn build_heightmaps(
    tasks: &[HeightMapTask],
    heights: Option<&HeightGrid<'_>>,
) -> Result<Vec<TerrainHeightMapPlacement>, WorldError> {
    let mut placements = Vec::with_capacity(tasks.len());

    for (task_index, task) in tasks.iter().enumerate() {
        let Some(heights) = heights else {
            return Err(WorldError::terrain(
                "terrain/terrain.hmp",
                format!(
                    "height slot {} is absent without terrain.hmp",
                    task.bitmap_id
                ),
            ));
        };

        placements.push(build_heightmap(task_index, task, heights)?);
    }

    Ok(placements)
}

/// Public modifier placement paired with its internal sampler.
struct BuiltModifier {
    /// Snapped modifier placement projected into the terrain scene.
    placement: TerrainModifierPlacement,

    /// Internal sampler evaluated for vertex material selection.
    sampler: ModifierSampler,
}

/// Validated grid table slot paired with its borrowed entry record.
struct GridSlot<'a> {
    /// Index of the entry within the bitmap or height table.
    index: usize,

    /// Borrowed grid entry describing the selected slot.
    entry: GridEntry<'a>,
}

/// Snapped grid placement and material lookup computed for one modifier task.
struct ModifierGridSpec {
    /// Validated terrain mod level.
    level: u8,

    /// Bitmap grid table index selected for the modifier.
    bitmap_index: usize,

    /// Grid cell count along each axis.
    grid_count: u32,

    /// Snapped raw-space grid origin.
    origin: RawPosition,

    /// World-space spacing of one grid cell.
    grid_scale: f64,
}

/// Validates and snaps one texture modifier task into public and internal forms.
fn build_modifier(
    task_index: usize,
    task: &igix_mission::TextureModifier,
    bitmaps: &BitmapGrid<'_>,
    materials: &[TerrainMaterial],
) -> Result<BuiltModifier, WorldError> {
    let level = validate_level(task.terrain_anchor_fields.level_field.level)?;
    let slot = validate_grid_entry(
        bitmaps.entries(),
        task.bitmap_id,
        task.size,
        "terrain/terrain.bit",
        "bitmap slot",
    )?;
    let material_index = task.material_index;

    validate_modifier_material(materials, material_index)?;

    let grid = snapped_grid(
        task.terrain_anchor_fields.position.x,
        task.terrain_anchor_fields.position.y,
        task.terrain_anchor_fields.position.z,
        level,
        slot.entry.count(),
        "TextureModifier",
        true,
    )?;
    let grid_spec = ModifierGridSpec {
        level,
        bitmap_index: slot.index,
        grid_count: slot.entry.count(),
        origin: grid.origin_raw,
        grid_scale: grid.grid_scale,
    };

    Ok(build_modifier_records(
        task_index,
        task,
        grid_spec,
        material_index,
    ))
}

/// Builds public placement and internal sampler records for one modifier.
fn build_modifier_records(
    task_index: usize,
    task: &igix_mission::TextureModifier,
    grid_spec: ModifierGridSpec,
    material_index: i32,
) -> BuiltModifier {
    let placement = TerrainModifierPlacement {
        task_index,
        material_index,
        level: grid_spec.level,
        bitmap_id: task.bitmap_id,
        grid_count: grid_spec.grid_count,
        grid_scale: grid_spec.grid_scale,
        is_edit: task.is_edit,
        origin_raw: grid_spec.origin,
    };
    let sampler = ModifierSampler {
        material_index,
        bitmap_index: grid_spec.bitmap_index,
        origin_x: grid_spec.origin.x,
        origin_y: grid_spec.origin.y,
        scale: grid_spec.grid_scale,
    };

    BuiltModifier { placement, sampler }
}

/// Verifies one texture modifier references a defined terrain material.
fn validate_modifier_material(
    materials: &[TerrainMaterial],
    material_index: i32,
) -> Result<(), WorldError> {
    if materials
        .iter()
        .any(|material| material.material_index == material_index)
    {
        return Ok(());
    }

    Err(WorldError::terrain(
        "terrain/terrain.qvm",
        format!("modifier references undefined material {material_index}"),
    ))
}

/// Validates and snaps one heightmap task into a public placement record.
fn build_heightmap(
    task_index: usize,
    task: &igix_mission::HeightMapTask,
    heights: &HeightGrid<'_>,
) -> Result<TerrainHeightMapPlacement, WorldError> {
    let level = validate_level(task.terrain_anchor_fields.level_field.level)?;
    let entry = validate_grid_entry(
        heights.entries(),
        task.bitmap_id,
        task.size,
        "terrain/terrain.hmp",
        "height slot",
    )?
    .entry;
    let grid = snapped_grid(
        task.terrain_anchor_fields.position.x,
        task.terrain_anchor_fields.position.y,
        task.terrain_anchor_fields.position.z,
        level,
        entry.count(),
        "HeightMap",
        false,
    )?;

    Ok(TerrainHeightMapPlacement {
        task_index,
        level,
        bitmap_id: task.bitmap_id,
        grid_count: entry.count(),
        grid_scale: grid.grid_scale,
        normal_smooth: task.normal_smooth,
        blur_smooth: task.blur_smooth,
        origin_raw: grid.origin_raw,
    })
}

/// Validates one grid record count against the task size and returns its slot.
fn validate_grid_entry<'a>(
    entries: &'a [GridEntry<'a>],
    bitmap_id: i32,
    size: i32,
    source: &str,
    label: &str,
) -> Result<GridSlot<'a>, WorldError> {
    let index = validate_bitmap_id(bitmap_id)?;
    let entry = entries
        .get(index)
        .copied()
        .ok_or_else(|| WorldError::terrain(source, format!("{label} {bitmap_id} is absent")))?;
    let expected = u32::try_from(size).ok().filter(|value| *value != 0);

    if entry.count() == 0 || expected != Some(entry.count()) {
        return Err(WorldError::terrain(
            source,
            format!(
                "{label} {bitmap_id} count {} disagrees with task size {size}",
                entry.count()
            ),
        ));
    }

    Ok(GridSlot { index, entry })
}

/// Tests one texture-modifier coverage bitmap with the recovered cell lookup.
fn modifier_matches(
    sampler: &ModifierSampler,
    bitmaps: &BitmapGrid<'_>,
    raw_x: f64,
    raw_y: f64,
) -> bool {
    let world_x = raw_x as f32;
    let world_y = raw_y as f32;
    let origin_x = sampler.origin_x as f32;
    let origin_y = sampler.origin_y as f32;
    let scale = sampler.scale as f32;
    let x = f64::from((world_x - origin_x) * scale).floor() as i64;
    let y = f64::from((world_y - origin_y) * scale).floor() as i64;

    if x < 0 || y < 0 {
        return false;
    }

    bitmaps
        .bit(sampler.bitmap_index, x as u32, y as u32)
        .unwrap_or(false)
}

/// Validates a task level in the 0..=30 control-cell range.
fn validate_level(level: i32) -> Result<u8, WorldError> {
    if !(0..=30).contains(&level) {
        return Err(WorldError::terrain(
            "terrain/modifier",
            format!("level {level} outside 0..=30"),
        ));
    }

    Ok(level as u8)
}

/// Validates a bitmap table slot index in the 0..=255 table range.
fn validate_bitmap_id(bitmap_id: i32) -> Result<usize, WorldError> {
    usize::try_from(bitmap_id)
        .ok()
        .filter(|index| *index < 256)
        .ok_or_else(|| {
            WorldError::terrain(
                "terrain/modifier",
                format!("bitmap id {bitmap_id} outside 0..=255"),
            )
        })
}

/// Snapped raw grid origin paired with its index scale.
struct SnappedGrid {
    /// Snapped raw grid origin used as the modifier or heightmap anchor.
    origin_raw: RawPosition,

    /// Raw-space scale mapping offsets to grid indices.
    grid_scale: f64,
}

/// Computes snapped origin and index scale for a modifier or heightmap grid.
fn snapped_grid(
    x: f32,
    y: f32,
    z: f32,
    level: u8,
    count: u32,
    context: &str,
    apply_count_factor: bool,
) -> Result<SnappedGrid, WorldError> {
    if !x.is_finite() || !y.is_finite() || !z.is_finite() {
        return Err(WorldError::terrain(context, "grid position must be finite"));
    }

    let variant = grid_variant(count)?;
    let tile_shift = 30 - i32::from(level) - i32::from(variant);
    let shift = u32::try_from(tile_shift)
        .map_err(|_| WorldError::terrain(context, format!("invalid tile shift {tile_shift}")))?;

    if shift >= 32 {
        return Err(WorldError::terrain(
            context,
            format!("tile shift {shift} exceeds 31"),
        ));
    }

    let cell_size = 1_i64 << (30 - u32::from(level));
    let double_tile = cell_size * 2;
    let snapped = snap_axis(x, y, z, double_tile);
    let origin = RawPosition {
        x: snapped.x as f64,
        y: snapped.y as f64,
        z: snapped.z as f64,
    };
    let base_scale = 1.0 / (1_u64 << shift) as f64;
    let scale = if apply_count_factor {
        base_scale * (f64::from(count - 1) / f64::from(count))
    } else {
        base_scale
    };

    Ok(SnappedGrid {
        origin_raw: origin,
        grid_scale: scale,
    })
}

/// Computes the recovered variant exponent from a power-of-two grid count.
fn grid_variant(count: u32) -> Result<u8, WorldError> {
    let log_two = match count {
        32 => 5,
        64 => 6,
        128 => 7,
        256 => 8,
        _ => {
            return Err(WorldError::terrain(
                "terrain/modifier",
                format!("unsupported grid count {count}"),
            ));
        }
    };

    Ok((log_two - 1).max(2))
}

/// Three raw coordinates rounded and masked onto a centered tile grid.
struct SnappedCoordinates {
    /// Snapped raw X coordinate.
    x: i64,

    /// Snapped raw Y coordinate.
    y: i64,

    /// Snapped raw Z coordinate.
    z: i64,
}

/// Rounds and masks three raw coordinates onto a centered 2x2 tile grid.
fn snap_axis(x: f32, y: f32, z: f32, double_tile: i64) -> SnappedCoordinates {
    let mask = -double_tile;
    let snap = |value: f32| -> i64 { round_half_away(f64::from(value)) & mask };

    SnappedCoordinates {
        x: snap(x),
        y: snap(y),
        z: snap(z),
    }
}
