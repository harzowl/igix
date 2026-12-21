//! Camera-distance terrain LOD cut over the shared control DAG.

use igix_core::RawPosition;
use igix_formats_terrain::{TerrainCell as ControlRecord, TerrainControlTree};

use super::{MAX_CELL_LEVEL, WalkFrame, build_child_frame};
use crate::error::WorldError;
use crate::terrain::source::GeometryBlockData;
use crate::terrain::{TerrainCell, TerrainDiscardPlacement, cell_geometry};

/// Maximum control-tree level emitted by the retail terrain LOD traversal.
const MAX_RENDER_LEVEL: u8 = 16;

/// Maximum child evaluations per camera cut, matching the recovered traverse cap.
const MAX_VISITS: usize = 32_768;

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

/// Mutable camera-distance walk state for one terrain LOD cut.
pub(crate) struct RenderCut<'a, 'b> {
    /// Shared control tree being walked.
    tree: &'a TerrainControlTree<'b>,

    /// Owned geometry blocks used to resolve control geometry offsets.
    blocks: &'a [GeometryBlockData],

    /// Snapped terrain discard hole placements.
    discards: &'a [TerrainDiscardPlacement],

    /// Scene grid size controlling the distance descent threshold.
    grid_size: i64,

    /// Accumulated terminal cells in traversal order.
    render_cells: Vec<TerrainCell>,

    /// Number of child evaluations performed so far.
    visits: usize,

    /// Player spawn raw origin used for render-local cell bounds.
    origin_raw: RawPosition,

    /// Rounded absolute raw camera position driving LOD selection.
    camera_raw: RawPosition,
}

impl<'a, 'b> RenderCut<'a, 'b> {
    /// Prepares a camera-distance walk state for one terrain LOD cut.
    pub(crate) fn new(
        tree: &'a TerrainControlTree<'b>,
        blocks: &'a [GeometryBlockData],
        discards: &'a [TerrainDiscardPlacement],
        origin_raw: RawPosition,
        camera_raw: RawPosition,
        grid_size: i32,
    ) -> Self {
        let camera_raw = RawPosition {
            x: round_raw(camera_raw.x),
            y: round_raw(camera_raw.y),
            z: round_raw(camera_raw.z),
        };

        Self {
            tree,
            blocks,
            discards,
            grid_size: i64::from(grid_size.max(1)),
            render_cells: Vec::new(),
            visits: 0,
            origin_raw,
            camera_raw,
        }
    }

    /// Walks the shared control DAG from the camera and emits one disjoint LOD cut.
    pub(crate) fn cut_cells(&mut self) -> Result<Vec<TerrainCell>, WorldError> {
        let root = WalkFrame {
            index: 1,
            parent: None,
            level: 0,
            orientation: 0,
            center_raw: RawPosition::ZERO,
        };

        self.walk(root)?;

        Ok(std::mem::take(&mut self.render_cells))
    }

    /// Walks one spatial control cell and emits its terminal descendants.
    fn walk(&mut self, frame: WalkFrame) -> Result<(), WorldError> {
        let record = self.tree.cell(frame.index).ok_or_else(|| {
            WorldError::terrain(
                "terrain/terrain.ctr",
                format!("render traversal reached out-of-range cell {}", frame.index),
            )
        })?;

        if record.active_mask() == 0 || frame.level >= MAX_CELL_LEVEL {
            self.emit(frame, record)?;

            return Ok(());
        }

        for slot in 0..8 {
            if self.visits >= MAX_VISITS {
                return Ok(());
            }

            let Some(child) = build_child_frame(record, &frame, slot, self.tree.cells().len())?
            else {
                continue;
            };

            self.visits += 1;

            let discard = discard_relation(child.center_raw, child.level, self.discards);

            if discard == DiscardRelation::Contained {
                continue;
            }

            let stop_by_distance = child.level > MAX_RENDER_LEVEL - 1
                || self.grid_size <= child_lod_level(frame.level, &child, &self.camera_raw);

            // Keep stop-distance cells terminal even when they only partially
            // overlap a discard square. Forcing partial cells to descend splits
            // the coarse cell into finer neighbours and opens morph-height
            // seams around discard openings; contained terminal cells are
            // still pruned above.
            let terminal = stop_by_distance || child.level >= MAX_CELL_LEVEL;

            if terminal {
                let child_record = self.tree.cell(child.index).ok_or_else(|| {
                    WorldError::terrain(
                        "terrain/terrain.ctr",
                        format!("render traversal reached out-of-range cell {}", child.index),
                    )
                })?;

                self.emit(child, child_record)?;
            } else {
                self.walk(child)?;
            }
        }

        Ok(())
    }

    /// Emits one spatial control cell at its tree depth as terminal geometry.
    fn emit(&mut self, frame: WalkFrame, record: &ControlRecord<'_>) -> Result<(), WorldError> {
        // Retail visibility only records render cubes once the traversal depth
        // passes six; shallower terminal cells cover no rendered terrain.
        if frame.level <= 6 {
            return Ok(());
        }

        let geometry = cell_geometry(frame.center_raw, frame.level, self.origin_raw)?;
        let geometry_offset = record.geometry_offset() as usize;
        let geometry_block_index = self
            .blocks
            .binary_search_by_key(&geometry_offset, |block| block.offset)
            .map_err(|_| {
                WorldError::terrain(
                    "terrain/terrain.cmd",
                    format!(
                        "cell {} geometry offset {geometry_offset} is not a block start",
                        frame.index
                    ),
                )
            })?;

        self.render_cells.push(TerrainCell {
            index: frame.index,
            parent: frame.parent,
            level: frame.level,
            orientation: frame.orientation,
            active_mask: record.active_mask(),
            half_extent: geometry.half_extent,
            geometry_offset: Some(record.geometry_offset()),
            geometry_block_index: Some(geometry_block_index),
            leaf: record.active_mask() == 0,
            center_raw: frame.center_raw,
            center_local: geometry.center_local,
            bounds: geometry.bounds,
        });

        Ok(())
    }
}

/// Computes the recovered integer LOD metric for one child cell.
///
/// Uses the horizontal raw XY separation so LOD selection stays synchronized
/// with the horizontal-distance morph weights and does not open mixed-level
/// seams from elevated camera positions.
fn child_lod_level(parent_level: u8, child: &WalkFrame, camera_raw: &RawPosition) -> i64 {
    let child_half = (1_u64 << (30 - u32::from(child.level))) as f64;
    let dx = (child.center_raw.x - camera_raw.x).abs();
    let dy = (child.center_raw.y - camera_raw.y).abs();
    let max_abs = dx.max(dy);
    let shift = (24_i32 - i32::from(parent_level)) & 31;

    ((max_abs - child_half) as i64) >> shift
}

/// Rounds a raw camera coordinate half away from zero like the recovered code.
fn round_raw(value: f64) -> f64 {
    if value >= 0.0 {
        (value + 0.5).floor()
    } else {
        (value - 0.5).ceil()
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
        let bounds = discard.horizontal_bounds();

        if max_x <= bounds.min_x
            || min_x >= bounds.max_x
            || max_y <= bounds.min_y
            || min_y >= bounds.max_y
        {
            continue;
        }

        if min_x >= bounds.min_x
            && max_x <= bounds.max_x
            && min_y >= bounds.min_y
            && max_y <= bounds.max_y
        {
            return DiscardRelation::Contained;
        }

        relation = DiscardRelation::Partial;
    }

    relation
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
            origin_raw: RawPosition::ZERO,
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

    #[test]
    fn child_lod_level_matches_retail_shift_formula() {
        let camera = RawPosition::ZERO;
        let level_one_child = WalkFrame {
            index: 2,
            parent: Some(1),
            level: 1,
            orientation: 0,
            center_raw: RawPosition {
                x: 536_870_912.0,
                y: 0.0,
                z: 0.0,
            },
        };
        let second = WalkFrame {
            level: 15,
            center_raw: RawPosition {
                x: 2_000_000.0,
                y: 0.0,
                z: 0.0,
            },
            ..level_one_child
        };

        let first_half = (1_u64 << (30 - 1)) as f64;
        let first_expected = ((536_870_912.0_f64 - first_half) as i64) >> (24_i32 & 31);
        let second_half = (1_u64 << (30 - 15)) as f64;
        let second_expected = ((2_000_000.0_f64 - second_half) as i64) >> ((24_i32 - 14) & 31);

        assert_eq!(
            child_lod_level(0, &level_one_child, &camera),
            first_expected
        );
        assert_eq!(child_lod_level(14, &second, &camera), second_expected);
        assert_elevated_camera_lod(second, second_expected);
    }

    /// Asserts elevated camera Z does not change horizontal LOD selection.
    fn assert_elevated_camera_lod(second: WalkFrame, second_expected: i64) {
        let elevated_camera = RawPosition {
            x: 0.0,
            y: 0.0,
            z: 10_000_000.0,
        };
        let elevated_child = WalkFrame {
            center_raw: RawPosition {
                x: 2_000_000.0,
                y: 0.0,
                z: 10_000_000.0,
            },
            ..second
        };

        assert_eq!(
            child_lod_level(14, &elevated_child, &elevated_camera),
            second_expected
        );
    }
}
