//! Terrain control-tree traversal, cell centres and geometry block indexing.

use std::collections::{HashMap, VecDeque};

use igix_core::RawPosition;
use igix_formats_terrain::{TerrainCell as ControlRecord, TerrainControlTree, TerrainGeometry};

use crate::error::WorldError;
use crate::geometry::raw_to_local;
use crate::terrain::{TerrainCell, cell_bounds, cell_geometry};

pub(crate) mod render;

/// Oriented child-slot permutation indexed by orientation and spatial corner bits.
const ORIENTED_CHILD_TABLE: [u8; 64] = [
    0, 1, 2, 3, 4, 5, 6, 7, 2, 0, 3, 1, 6, 4, 7, 5, 3, 2, 1, 0, 7, 6, 5, 4, 1, 3, 0, 2, 5, 7, 4, 6,
    1, 0, 3, 2, 5, 4, 7, 6, 3, 1, 2, 0, 7, 5, 6, 4, 2, 3, 0, 1, 6, 7, 4, 5, 0, 2, 1, 3, 4, 6, 5, 7,
];

/// Maximum control-tree traversal depth supported by the recovered layout.
const MAX_CELL_LEVEL: u8 = 30;

/// Traversed control-cell state before table-order assembly.
#[derive(Debug, Clone, Copy)]
struct TraversalState {
    /// Parent cell index, absent for the root.
    parent: Option<usize>,

    /// Computed traversal depth.
    level: u8,

    /// Accumulated orientation flags.
    orientation: u8,

    /// Whether the cell has no active children.
    leaf: bool,

    /// Computed raw cell centre.
    center_raw: RawPosition,
}

/// One pending traversal frame carrying the child state to visit.
#[derive(Debug, Clone, Copy)]
struct WalkFrame {
    /// Cell index to process.
    index: usize,

    /// Parent of this cell.
    parent: Option<usize>,

    /// Traversal depth of this cell.
    level: u8,

    /// Accumulated orientation for this cell.
    orientation: u8,

    /// Raw centre of this cell.
    center_raw: RawPosition,
}

/// Traversal result used by terrain mesh assembly.
pub(crate) struct ControlBuild {
    /// All control cells in table order including index zero.
    pub cells: Vec<TerrainCell>,

    /// Number of control-table cells including the null slot.
    pub control_cell_count: usize,

    /// Number of traversal leaf cells reached from the root.
    pub leaf_count: usize,
}

impl ControlBuild {
    /// Traverses the control tree into oriented cells and render-local bounds.
    pub(crate) fn build(
        tree: &TerrainControlTree<'_>,
        geometry: &TerrainGeometry<'_>,
        origin_raw: RawPosition,
    ) -> Result<Self, WorldError> {
        let cell_count = tree.cells().len();

        if cell_count < 2 {
            return Err(WorldError::terrain(
                "terrain/terrain.ctr",
                "control tree has no root cell at index one",
            ));
        }

        let block_indices = geometry
            .blocks()
            .iter()
            .enumerate()
            .map(|(index, block)| (block.offset(), index))
            .collect();
        let states = traverse(tree)?;
        let leaf_count = states
            .iter()
            .filter(|state| state.is_some_and(|entry| entry.leaf))
            .count();
        let cells = assemble_cells(tree, &states, &block_indices, origin_raw)?;

        Ok(Self {
            cells,
            control_cell_count: cell_count,
            leaf_count,
        })
    }
}

/// Traverses the shared control DAG breadth-first, keeping first parent state.
fn traverse(tree: &TerrainControlTree<'_>) -> Result<Vec<Option<TraversalState>>, WorldError> {
    let cell_count = tree.cells().len();
    let mut states = vec![None; cell_count];
    let mut visited = vec![false; cell_count];
    let mut queue = VecDeque::new();

    visited[1] = true;
    queue.push_back(WalkFrame {
        index: 1,
        parent: None,
        level: 0,
        orientation: 0,
        center_raw: RawPosition::ZERO,
    });

    while let Some(frame) = queue.pop_front() {
        visit_frame(tree, frame, &mut states, &mut visited, &mut queue)?;
    }

    Ok(states)
}

/// Visits one queued frame and enqueues unvisited active children.
fn visit_frame(
    tree: &TerrainControlTree<'_>,
    frame: WalkFrame,
    states: &mut [Option<TraversalState>],
    visited: &mut [bool],
    queue: &mut VecDeque<WalkFrame>,
) -> Result<(), WorldError> {
    let cell = tree.cell(frame.index).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.ctr",
            format!("traversal reached out-of-range cell {}", frame.index),
        )
    })?;

    states[frame.index] = Some(TraversalState {
        parent: frame.parent,
        level: frame.level,
        orientation: frame.orientation & 7,
        leaf: cell.active_mask() == 0,
        center_raw: frame.center_raw,
    });

    if cell.active_mask() == 0 {
        return Ok(());
    }

    if frame.level >= MAX_CELL_LEVEL {
        return Err(WorldError::terrain(
            "terrain/terrain.ctr",
            format!("cell {} is active at maximum level", frame.index),
        ));
    }

    for slot in 0..8 {
        let Some(child) = build_child_frame(cell, &frame, slot, states.len())? else {
            continue;
        };

        if visited[child.index] {
            continue;
        }

        visited[child.index] = true;
        queue.push_back(child);
    }

    Ok(())
}

/// Builds one active or duplicate child frame for a stored child slot.
fn build_child_frame(
    cell: &ControlRecord<'_>,
    frame: &WalkFrame,
    slot: usize,
    cell_count: usize,
) -> Result<Option<WalkFrame>, WorldError> {
    if !cell.is_active(slot) {
        return Ok(None);
    }

    let bits = SpatialBits::for_slot(frame.orientation, slot).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.ctr",
            format!("cell {} has no spatial side for slot {slot}", frame.index),
        )
    })?;
    let Some(entry) = cell.slot(slot) else {
        return Ok(None);
    };
    let child = usize::from(entry.child);

    if child == 0 || child >= cell_count {
        return Err(WorldError::terrain(
            "terrain/terrain.ctr",
            format!(
                "cell {} active slot {slot} names invalid child {child}",
                frame.index
            ),
        ));
    }

    let rotation = entry.rotation & 7;
    let orientation = rotate_orientation(frame.orientation, rotation);
    let half_raw = (1_u64 << (30 - u32::from(frame.level))) as f64;
    let center_raw = child_center(frame.center_raw, bits, half_raw * 0.5);

    Ok(Some(WalkFrame {
        index: child,
        parent: Some(frame.index),
        level: frame.level + 1,
        orientation,
        center_raw,
    }))
}

/// Builds table-order cells, using traversal state for reachable entries.
fn assemble_cells(
    tree: &TerrainControlTree<'_>,
    states: &[Option<TraversalState>],
    block_indices: &HashMap<usize, usize>,
    origin_raw: RawPosition,
) -> Result<Vec<TerrainCell>, WorldError> {
    let mut cells = Vec::with_capacity(tree.cells().len());

    for (index, record) in tree.cells().iter().enumerate() {
        let geometry_offset = (index != 0).then_some(record.geometry_offset());
        let geometry_block_index =
            geometry_offset.and_then(|offset| block_indices.get(&(offset as usize)).copied());

        if index == 0 {
            cells.push(null_cell(origin_raw, record.active_mask()));

            continue;
        }

        let state = states[index].ok_or_else(|| {
            WorldError::terrain(
                "terrain/terrain.ctr",
                format!("controlled cell {index} is unreachable from the root"),
            )
        })?;
        let geometry = cell_geometry(state.center_raw, state.level, origin_raw)?;

        cells.push(TerrainCell {
            index,
            parent: state.parent,
            level: state.level,
            orientation: state.orientation,
            active_mask: record.active_mask(),
            half_extent: geometry.half_extent,
            geometry_offset,
            geometry_block_index,
            leaf: state.leaf,
            center_raw: state.center_raw,
            center_local: geometry.center_local,
            bounds: geometry.bounds,
        });
    }

    Ok(cells)
}

/// Builds the placeholder entry for unused control-table slot zero.
fn null_cell(origin_raw: RawPosition, active_mask: u8) -> TerrainCell {
    let center_raw = RawPosition::ZERO;
    let center_local = raw_to_local(center_raw, origin_raw);

    TerrainCell {
        index: 0,
        parent: None,
        level: 0,
        orientation: 0,
        active_mask,
        half_extent: 0.0,
        geometry_offset: None,
        geometry_block_index: None,
        leaf: false,
        center_raw,
        center_local,
        bounds: cell_bounds(center_local, 0.0),
    }
}

/// Maps spatial corner bits to the stored child slot for one orientation.
fn oriented_child(orientation: u8, x_bit: u8, y_bit: u8, z_bit: u8) -> u8 {
    let base = usize::from(orientation & 7) * 8 + usize::from((y_bit << 1) | x_bit);
    let slot = ORIENTED_CHILD_TABLE[base & 63];

    slot | (z_bit << 2)
}

/// Spatial side selection flags used to offset one child cell from its parent.
#[derive(Debug, Clone, Copy)]
pub(super) struct SpatialBits {
    /// Non-zero to offset the child along positive raw X, zero for negative.
    pub(super) x: u8,

    /// Non-zero to offset the child along positive raw Y, zero for negative.
    pub(super) y: u8,

    /// Non-zero to offset the child along positive raw Z, zero for negative.
    pub(super) z: u8,
}

impl SpatialBits {
    /// Finds the spatial side bits producing one stored child slot.
    pub(super) fn for_slot(orientation: u8, slot: usize) -> Option<Self> {
        for bits in 0..8 {
            let x_bit = bits & 1;
            let y_bit = (bits >> 1) & 1;
            let z_bit = (bits >> 2) & 1;

            if usize::from(oriented_child(orientation, x_bit, y_bit, z_bit)) == slot {
                return Some(Self {
                    x: x_bit,
                    y: y_bit,
                    z: z_bit,
                });
            }
        }

        None
    }
}

/// Combines a parent orientation with one stored child rotation byte.
pub(super) fn rotate_orientation(orientation: u8, rotation: u8) -> u8 {
    let angle = orientation & 7;
    let rotation = rotation & 7;

    if angle < 4 {
        return ((angle + rotation) & 3) + (rotation & 4);
    }

    ((angle.wrapping_sub(rotation & 3)) & 3) + ((rotation ^ angle) & 4)
}

/// Computes a child raw centre from the parent centre and spatial side bits.
pub(super) fn child_center(center: RawPosition, bits: SpatialBits, offset: f64) -> RawPosition {
    RawPosition {
        x: center.x + if bits.x != 0 { offset } else { -offset },
        y: center.y + if bits.y != 0 { offset } else { -offset },
        z: center.z + if bits.z != 0 { offset } else { -offset },
    }
}
