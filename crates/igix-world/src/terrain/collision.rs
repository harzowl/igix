//! On-demand control-tree terrain collision queries in render-local metres.

mod math;

use igix_core::{RawPosition, RenderPosition};
use igix_formats_terrain::TerrainControlTree;

use crate::error::WorldError;
use crate::geometry::{SceneDirection, raw_to_local};

use self::math::{convert_normal, intersect_raw_triangle, lerp_raw};
use crate::terrain::source::GeometryBlockData;
use crate::terrain::{TerrainDiscardPlacement, TerrainHeightMapPlacement, control, mesh};

/// Maximum control-tree depth used by retail terrain collision probes.
const MAX_COLLISION_LEVEL: u8 = 16;

/// Raw project units in one render-local metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// One terrain collision surface hit in render-local metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainCollisionHit {
    /// Render-local hit position.
    pub point: RenderPosition,

    /// Render-local engine-space surface normal.
    pub normal: SceneDirection,

    /// Segment distance to the hit point in metres.
    pub distance: f32,
}

/// Owned control cell record used by spatial terrain collision traversal.
#[derive(Debug, Clone)]
struct OwnedCell {
    /// Eight stored child cell indices.
    children: [u16; 8],

    /// Eight stored rotation bytes.
    rotations: [u8; 8],

    /// Active-child bit mask.
    active_mask: u8,

    /// Paired geometry block byte offset.
    geometry_offset: u32,
}

impl OwnedCell {
    /// Copies one parsed control cell into owned traversal storage.
    fn from_control(cell: &igix_formats_terrain::TerrainCell<'_>) -> Self {
        Self {
            children: *cell.children(),
            rotations: *cell.rotations(),
            active_mask: cell.active_mask(),
            geometry_offset: cell.geometry_offset(),
        }
    }

    /// Reports whether one child slot is active.
    fn is_active(&self, slot: usize) -> bool {
        slot < 8 && self.active_mask & (1_u8 << slot) != 0
    }
}

/// One spatial traversal frame during a terrain segment query.
#[derive(Debug, Clone, Copy)]
struct Frame {
    /// Control cell index.
    index: usize,

    /// Traversal depth with root at zero.
    level: u8,

    /// Accumulated three-bit orientation flags.
    orientation: u8,

    /// Raw cell centre.
    center_raw: RawPosition,
}

/// Raw-space query segment.
#[derive(Debug, Clone, Copy)]
struct RawSegment {
    /// Raw segment start.
    start: RawPosition,

    /// Raw segment end.
    end: RawPosition,
}

/// Mutable probe state shared by one segment traversal.
struct TerrainProbe<'a> {
    /// Raw-space query segment.
    segment: RawSegment,

    /// Whether only wall-like normals are accepted.
    wall_only: bool,

    /// Parsed optional height grid for this query.
    heights: Option<igix_formats_terrain::HeightGrid<'a>>,

    /// Render-local segment start used for hit distances.
    local_start: RenderPosition,

    /// Nearest accepted terrain hit so far.
    best: Option<TerrainCollisionHit>,

    /// Whether traversal may stop after finding the first blocking hit.
    stop_on_hit: bool,
}

/// Owned terrain collision structure backed by control-tree spatial queries.
#[derive(Debug, Clone)]
pub struct TerrainCollider {
    /// Player spawn raw origin used to rebase render-local positions.
    origin_raw: RawPosition,

    /// Owned control cells in table order.
    cells: Vec<OwnedCell>,

    /// Owned geometry blocks sorted by offset.
    blocks: Vec<GeometryBlockData>,

    /// Optional raw `.hmp` height grid bytes.
    height_bytes: Option<Vec<u8>>,

    /// Snapped heightmap placements.
    height_maps: Vec<TerrainHeightMapPlacement>,

    /// Snapped terrain discard holes.
    discards: Vec<TerrainDiscardPlacement>,
}

impl TerrainCollider {
    /// Builds a terrain collider from assembled terrain source data.
    pub(super) fn new(
        origin_raw: RawPosition,
        control_bytes: &[u8],
        height_bytes: Option<&[u8]>,
        blocks: &[GeometryBlockData],
        height_maps: &[TerrainHeightMapPlacement],
        discards: &[TerrainDiscardPlacement],
    ) -> Result<Self, WorldError> {
        let cells = if control_bytes.is_empty() {
            Vec::new()
        } else {
            let tree = TerrainControlTree::parse(control_bytes)
                .map_err(|error| WorldError::from_terrain("terrain/terrain.ctr", &error))?;

            tree.cells().iter().map(OwnedCell::from_control).collect()
        };

        Ok(Self {
            origin_raw,
            cells,
            blocks: blocks.to_vec(),
            height_bytes: height_bytes.map(<[u8]>::to_vec),
            height_maps: height_maps.to_vec(),
            discards: discards.to_vec(),
        })
    }

    /// Reports whether no terrain control cells or geometry blocks are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.len() <= 1 || self.blocks.is_empty()
    }

    /// Returns the closest terrain surface hit along one local-space segment.
    #[must_use]
    pub fn segment_hit(
        &self,
        start: RenderPosition,
        end: RenderPosition,
        wall_only: bool,
    ) -> Option<TerrainCollisionHit> {
        self.probe_segment(start, end, wall_only, false)
    }

    /// Reports whether any terrain surface blocks one local-space segment.
    #[must_use]
    pub fn segment_blocked(
        &self,
        start: RenderPosition,
        end: RenderPosition,
        wall_only: bool,
    ) -> bool {
        self.probe_segment(start, end, wall_only, true).is_some()
    }

    /// Traverses the control tree for one segment query.
    fn probe_segment(
        &self,
        start: RenderPosition,
        end: RenderPosition,
        wall_only: bool,
        stop_on_hit: bool,
    ) -> Option<TerrainCollisionHit> {
        if self.is_empty() {
            return None;
        }

        let raw_start = local_to_raw(start, self.origin_raw);
        let raw_end = local_to_raw(end, self.origin_raw);
        let segment = RawSegment::new(raw_start, raw_end);
        let heights =
            super::heights::parse_optional_height_grid(self.height_bytes.as_deref()).ok()?;
        let root = Frame {
            index: 1,
            level: 0,
            orientation: 0,
            center_raw: RawPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
        };
        let mut probe = TerrainProbe {
            segment,
            wall_only,
            heights,
            local_start: start,
            best: None,
            stop_on_hit,
        };

        self.visit(root, &mut probe);

        probe.best
    }

    /// Visits one spatial control frame whose bounds overlap the query segment.
    fn visit(&self, frame: Frame, probe: &mut TerrainProbe<'_>) {
        let Some(cell) = self.cells.get(frame.index) else {
            return;
        };

        if frame.index == 0 || !cell_intersects_segment(frame, probe.segment) {
            return;
        }

        if cell.active_mask == 0 || frame.level >= MAX_COLLISION_LEVEL {
            self.probe_cell(frame, cell, probe);

            return;
        }

        for slot in 0..8 {
            if !cell.is_active(slot) {
                continue;
            }

            if let Some(child) = self.child_frame(frame, cell, slot) {
                self.visit(child, probe);

                if probe.stop_on_hit && probe.best.is_some() {
                    return;
                }
            }
        }
    }

    /// Tests one terminal cell's geometry block against the query segment.
    fn probe_cell(&self, frame: Frame, cell: &OwnedCell, probe: &mut TerrainProbe<'_>) {
        if discard_contains(frame, &self.discards) {
            return;
        }

        let Ok(block_index) = self
            .blocks
            .binary_search_by_key(&(cell.geometry_offset as usize), |block| block.offset)
        else {
            return;
        };
        let block = &self.blocks[block_index];
        let positions = mesh::collision_positions(
            frame.level,
            frame.center_raw,
            frame.orientation,
            block,
            probe.heights.as_ref(),
            &self.height_maps,
        );
        let Some(hit) = self.intersect_block(&positions, block, probe) else {
            return;
        };

        if probe
            .best
            .is_none_or(|current| hit.distance < current.distance)
        {
            probe.best = Some(hit);
        }
    }

    /// Intersects the query segment against one decoded geometry block.
    fn intersect_block(
        &self,
        positions: &[RawPosition],
        block: &GeometryBlockData,
        probe: &TerrainProbe<'_>,
    ) -> Option<TerrainCollisionHit> {
        let mut best: Option<TerrainCollisionHit> = None;

        for triangle in &block.triangles {
            let first = positions.get(usize::from(triangle.first)).copied();
            let second = positions.get(usize::from(triangle.second)).copied();
            let third = positions.get(usize::from(triangle.third)).copied();
            let (Some(first), Some(second), Some(third)) = (first, second, third) else {
                continue;
            };

            let Some((parameter, raw_normal)) = intersect_raw_triangle(
                probe.segment.start,
                probe.segment.end,
                first,
                second,
                third,
            ) else {
                continue;
            };
            let Some(normal) = convert_normal(raw_normal, probe.wall_only) else {
                continue;
            };

            let raw_point = lerp_raw(probe.segment.start, probe.segment.end, parameter);
            let point = raw_to_local(raw_point, self.origin_raw);
            let distance = (point.x - probe.local_start.x)
                .hypot(point.y - probe.local_start.y)
                .hypot(point.z - probe.local_start.z);
            let hit = TerrainCollisionHit {
                point,
                normal,
                distance,
            };

            if probe.stop_on_hit {
                return Some(hit);
            }

            if best.is_none_or(|current| hit.distance < current.distance) {
                best = Some(hit);
            }
        }

        best
    }

    /// Builds one spatial child frame when its control slot is active.
    fn child_frame(&self, frame: Frame, cell: &OwnedCell, slot: usize) -> Option<Frame> {
        let bits = control::spatial_bits_for_slot(frame.orientation, slot)?;
        let rotation = cell.rotations[slot] & 7;
        let orientation = control::rotate_orientation(frame.orientation, rotation);
        let half_raw = (1_u64 << (30 - u32::from(frame.level))) as f64;
        let center_raw = control::child_center(frame.center_raw, bits, half_raw * 0.5);

        Some(Frame {
            index: usize::from(cell.children[slot]),
            level: frame.level + 1,
            orientation,
            center_raw,
        })
    }
}

impl RawSegment {
    /// Builds one raw query segment from its endpoints.
    fn new(start: RawPosition, end: RawPosition) -> Self {
        Self { start, end }
    }
}

/// Converts one render-local point into absolute raw z-up coordinates.
fn local_to_raw(position: RenderPosition, origin_raw: RawPosition) -> RawPosition {
    RawPosition {
        x: origin_raw.x + f64::from(position.x) * RAW_UNITS_PER_METRE,
        y: origin_raw.y - f64::from(position.z) * RAW_UNITS_PER_METRE,
        z: origin_raw.z + f64::from(position.y) * RAW_UNITS_PER_METRE,
    }
}

/// Reports whether one spatial frame intersects the query segment.
fn cell_intersects_segment(frame: Frame, segment: RawSegment) -> bool {
    let half = (1_u64 << (30 - u32::from(frame.level))) as f64;
    let min = RawPosition {
        x: frame.center_raw.x - half,
        y: frame.center_raw.y - half,
        z: frame.center_raw.z - half,
    };
    let max = RawPosition {
        x: frame.center_raw.x + half,
        y: frame.center_raw.y + half,
        z: frame.center_raw.z + half,
    };
    let mut enter = 0.0_f64;
    let mut exit = 1.0_f64;

    for (start, end, axis_min, axis_max) in [
        (segment.start.x, segment.end.x, min.x, max.x),
        (segment.start.y, segment.end.y, min.y, max.y),
        (segment.start.z, segment.end.z, min.z, max.z),
    ] {
        if !clip_segment_axis(start, end, axis_min, axis_max, &mut enter, &mut exit) {
            return false;
        }
    }

    true
}

/// Clips one segment parameter interval against one axis slab.
fn clip_segment_axis(
    start: f64,
    end: f64,
    axis_min: f64,
    axis_max: f64,
    enter: &mut f64,
    exit: &mut f64,
) -> bool {
    let delta = end - start;

    if delta.abs() <= f64::EPSILON {
        return start >= axis_min && start <= axis_max;
    }

    let first = (axis_min - start) / delta;
    let second = (axis_max - start) / delta;
    let near = first.min(second);
    let far = first.max(second);

    *enter = enter.max(near);
    *exit = exit.min(far);

    *enter <= *exit
}

/// Reports whether one terminal spatial cell lies inside a discard hole.
fn discard_contains(frame: Frame, discards: &[TerrainDiscardPlacement]) -> bool {
    let half = (1_u64 << (30 - u32::from(frame.level))) as f64;
    let min_x = frame.center_raw.x - half;
    let max_x = frame.center_raw.x + half;
    let min_y = frame.center_raw.y - half;
    let max_y = frame.center_raw.y + half;

    discards.iter().any(|discard| {
        let (discard_min_x, discard_max_x, discard_min_y, discard_max_y) =
            discard.horizontal_bounds();

        min_x >= discard_min_x
            && max_x <= discard_max_x
            && min_y >= discard_min_y
            && max_y <= discard_max_y
    })
}
