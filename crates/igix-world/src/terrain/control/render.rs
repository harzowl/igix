//! Spatial terrain LOD cut over the shared control DAG.

use std::collections::HashMap;

use igix_core::RawPosition;
use igix_formats_terrain::{TerrainCell as ControlRecord, TerrainControlTree};

use super::{WalkFrame, build_child_frame};
use crate::error::WorldError;
use crate::geometry::AxisAlignedBounds;
use crate::terrain::{TerrainCell, cell_geometry};

/// LOD level used for terrain cells near the mission playable region.
const CORE_LEVEL: u8 = 15;

/// LOD level used for terrain cells in the outer viewer region.
const OUTER_LEVEL: u8 = 12;

/// Horizontal margin around mission placements rendered at core detail.
const CORE_MARGIN: f32 = 400.0;

/// Horizontal margin around mission placements rendered at outer detail.
const OUTER_MARGIN: f32 = 2500.0;

/// Maximum control-tree traversal depth supported by the recovered layout.
const MAX_CELL_LEVEL: u8 = 30;

/// Horizontal render bounds used to prune and select terrain LOD cells.
struct TerrainRegion {
    /// Core minimum X coordinate in render-local metres.
    min_x: f32,

    /// Core maximum X coordinate in render-local metres.
    max_x: f32,

    /// Core minimum Z coordinate in render-local metres.
    min_z: f32,

    /// Core maximum Z coordinate in render-local metres.
    max_z: f32,
}

impl TerrainRegion {
    /// Expands mission placement bounds into core and outer terrain regions.
    fn from_bounds(bounds: &AxisAlignedBounds) -> Self {
        Self {
            min_x: bounds.min.x.min(0.0) - CORE_MARGIN,
            max_x: bounds.max.x.max(0.0) + CORE_MARGIN,
            min_z: bounds.min.z.min(0.0) - CORE_MARGIN,
            max_z: bounds.max.z.max(0.0) + CORE_MARGIN,
        }
    }

    /// Reports whether a terrain cell bounds box overlaps the prism.
    fn intersects(&self, bounds: &AxisAlignedBounds, margin: f32) -> bool {
        bounds.max.x >= self.min_x - margin
            && bounds.min.x <= self.max_x + margin
            && bounds.max.z >= self.min_z - margin
            && bounds.min.z <= self.max_z + margin
    }
}

/// Walks the shared control DAG spatially and emits a disjoint LOD cell cut.
pub(crate) fn build_render_cells(
    tree: &TerrainControlTree<'_>,
    origin_raw: RawPosition,
    region_bounds: &AxisAlignedBounds,
    block_indices: &HashMap<usize, usize>,
) -> Result<Vec<TerrainCell>, WorldError> {
    let region = TerrainRegion::from_bounds(region_bounds);
    let mut render_cells = Vec::new();
    let root = WalkFrame {
        index: 1,
        parent: None,
        level: 0,
        orientation: 0,
        center_raw: RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
    };

    visit_frame(
        tree,
        origin_raw,
        &region,
        block_indices,
        root,
        &mut render_cells,
    )?;

    Ok(render_cells)
}

/// Emits one spatial cut cell or descends into its active child slots.
fn visit_frame(
    tree: &TerrainControlTree<'_>,
    origin_raw: RawPosition,
    region: &TerrainRegion,
    block_indices: &HashMap<usize, usize>,
    frame: WalkFrame,
    render_cells: &mut Vec<TerrainCell>,
) -> Result<(), WorldError> {
    let record = tree.cell(frame.index).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.ctr",
            format!("render traversal reached out-of-range cell {}", frame.index),
        )
    })?;
    let (center_local, half_extent, bounds) =
        cell_geometry(frame.center_raw, frame.level, origin_raw)?;

    if !region.intersects(&bounds, OUTER_MARGIN - CORE_MARGIN) {
        return Ok(());
    }

    let target_level = if region.intersects(&bounds, 0.0) {
        CORE_LEVEL
    } else {
        OUTER_LEVEL
    };
    let stop =
        record.active_mask() == 0 || frame.level >= target_level || frame.level >= MAX_CELL_LEVEL;

    if stop {
        render_cells.push(render_cell(
            record,
            frame,
            center_local,
            half_extent,
            bounds,
            block_indices,
        ));

        return Ok(());
    }

    for slot in 0..8 {
        let Some(child) = build_child_frame(record, &frame, slot, tree.cells().len())? else {
            continue;
        };

        visit_frame(tree, origin_raw, region, block_indices, child, render_cells)?;
    }

    Ok(())
}

/// Builds one spatial cell instance selected by the terrain LOD cut.
fn render_cell(
    record: &ControlRecord<'_>,
    frame: WalkFrame,
    center_local: igix_core::RenderPosition,
    half_extent: f32,
    bounds: AxisAlignedBounds,
    block_indices: &HashMap<usize, usize>,
) -> TerrainCell {
    let geometry_offset = record.geometry_offset();

    TerrainCell {
        index: frame.index,
        parent: frame.parent,
        level: frame.level,
        orientation: frame.orientation,
        active_mask: record.active_mask(),
        center_raw: frame.center_raw,
        center_local,
        half_extent,
        bounds,
        geometry_offset: Some(geometry_offset),
        geometry_block_index: block_indices.get(&(geometry_offset as usize)).copied(),
        leaf: record.active_mask() == 0,
    }
}
