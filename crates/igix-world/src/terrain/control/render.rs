//! Spatial terrain LOD cut over the shared control DAG.

use std::collections::HashMap;

use igix_core::RawPosition;
use igix_formats_terrain::{TerrainCell as ControlRecord, TerrainControlTree};

use super::{WalkFrame, build_child_frame};
use crate::error::WorldError;
use crate::geometry::AxisAlignedBounds;
use crate::terrain::{TerrainCell, TerrainDiscardPlacement, cell_geometry};

/// LOD level used for terrain cells near the mission playable region.
const CORE_LEVEL: u8 = 16;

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

/// Horizontal relation between one spatial terrain cell and discard holes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscardRelation {
    /// Cell is disjoint from every discard region.
    None,

    /// Cell overlaps one or more discard regions without being contained.
    Partial,

    /// Cell lies fully inside one discard region.
    Contained,
}

/// Walks the shared control DAG spatially and emits a disjoint LOD cell cut.
pub(crate) fn build_render_cells(
    tree: &TerrainControlTree<'_>,
    discards: &[TerrainDiscardPlacement],
    origin_raw: RawPosition,
    region_bounds: &AxisAlignedBounds,
    block_indices: &HashMap<usize, usize>,
) -> Result<Vec<TerrainCell>, WorldError> {
    let mut cut = RenderCut {
        tree,
        discards,
        origin_raw,
        region: TerrainRegion::from_bounds(region_bounds),
        block_indices,
        render_cells: Vec::new(),
    };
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

    cut.visit(root)?;

    Ok(cut.render_cells)
}

/// Mutable spatial walk state for one terrain render cut.
struct RenderCut<'a, 'b> {
    /// Shared control tree being walked.
    tree: &'a TerrainControlTree<'b>,

    /// Snapped terrain discard hole placements.
    discards: &'a [TerrainDiscardPlacement],

    /// Player spawn raw origin used for render-local cell bounds.
    origin_raw: RawPosition,

    /// Core and outer horizontal region bounds.
    region: TerrainRegion,

    /// Geometry byte-offset to parsed block index lookup.
    block_indices: &'a HashMap<usize, usize>,

    /// Accumulated spatial cells in traversal order.
    render_cells: Vec<TerrainCell>,
}

impl RenderCut<'_, '_> {
    /// Emits one spatial cut cell or descends into its active child slots.
    fn visit(&mut self, frame: WalkFrame) -> Result<(), WorldError> {
        let record = self.tree.cell(frame.index).ok_or_else(|| {
            WorldError::terrain(
                "terrain/terrain.ctr",
                format!("render traversal reached out-of-range cell {}", frame.index),
            )
        })?;
        let (center_local, half_extent, bounds) =
            cell_geometry(frame.center_raw, frame.level, self.origin_raw)?;

        if !self.region.intersects(&bounds, OUTER_MARGIN - CORE_MARGIN) {
            return Ok(());
        }

        let discard = discard_relation(frame.center_raw, frame.level, self.discards);

        if discard == DiscardRelation::Contained {
            return Ok(());
        }

        let target_level = if self.region.intersects(&bounds, 0.0) {
            CORE_LEVEL
        } else {
            OUTER_LEVEL
        };
        let stop = record.active_mask() == 0
            || frame.level >= MAX_CELL_LEVEL
            || (frame.level >= target_level && discard == DiscardRelation::None);

        if stop {
            self.render_cells.push(render_cell(
                record,
                frame,
                center_local,
                half_extent,
                bounds,
                self.block_indices,
            ));

            return Ok(());
        }

        for slot in 0..8 {
            let Some(child) = build_child_frame(record, &frame, slot, self.tree.cells().len())?
            else {
                continue;
            };

            self.visit(child)?;
        }

        Ok(())
    }
}

/// Classifies one cell's horizontal footprint against all discard squares.
fn discard_relation(
    center_raw: RawPosition,
    level: u8,
    discards: &[TerrainDiscardPlacement],
) -> DiscardRelation {
    let half = (1_u64 << (30 - u32::from(level))) as f64;
    let min_x = center_raw.x - half;
    let max_x = center_raw.x + half;
    let min_y = center_raw.y - half;
    let max_y = center_raw.y + half;
    let mut relation = DiscardRelation::None;

    for discard in discards {
        let (discard_min_x, discard_max_x, discard_min_y, discard_max_y) =
            discard.horizontal_bounds();

        if max_x <= discard_min_x
            || min_x >= discard_max_x
            || max_y <= discard_min_y
            || min_y >= discard_max_y
        {
            continue;
        }

        if min_x >= discard_min_x
            && max_x <= discard_max_x
            && min_y >= discard_min_y
            && max_y <= discard_max_y
        {
            return DiscardRelation::Contained;
        }

        relation = DiscardRelation::Partial;
    }

    relation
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

#[cfg(test)]
mod tests {
    use igix_core::RawPosition;

    use super::*;

    fn discard(level: u8) -> TerrainDiscardPlacement {
        let half = (1_u64 << (30 - u32::from(level))) as f64;

        TerrainDiscardPlacement {
            task_index: 0,
            level,
            origin_raw: RawPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            center_raw: RawPosition {
                x: half,
                y: half,
                z: 0.0,
            },
        }
    }

    #[test]
    fn discard_relation_prunes_contained_cells_and_descends_around_holes() {
        let discards = [discard(15)];
        let half = (1_u64 << (30 - 15)) as f64;
        let contained = RawPosition {
            x: half,
            y: half,
            z: 0.0,
        };
        let finer = RawPosition {
            x: half * 0.5,
            y: half * 0.5,
            z: 0.0,
        };
        let neighbor = RawPosition {
            x: half * 3.0,
            y: half,
            z: 0.0,
        };
        let parent = RawPosition {
            x: half,
            y: half,
            z: 0.0,
        };

        assert_eq!(
            discard_relation(contained, 15, &discards),
            DiscardRelation::Contained
        );
        assert_eq!(
            discard_relation(finer, 16, &discards),
            DiscardRelation::Contained
        );
        assert_eq!(
            discard_relation(neighbor, 15, &discards),
            DiscardRelation::None
        );
        assert_eq!(
            discard_relation(parent, 14, &discards),
            DiscardRelation::Partial
        );
    }
}
