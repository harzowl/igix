//! Canonical group-B morph references across shared terrain cell boundaries.

use igix_core::RawPosition;

use crate::terrain::TerrainCell;
use crate::terrain::source::GeometryBlockData;

/// Raw-unit boundary relation of one group-B vertex to its cell edges.
struct BoundaryEdges {
    /// Matching minimum or maximum raw X edge, when the vertex lies on one.
    x: Option<f64>,

    /// Matching minimum or maximum raw Y edge, when the vertex lies on one.
    y: Option<f64>,

    /// Raw-unit distance tolerance for boundary snaps.
    tolerance: f64,
}

impl BoundaryEdges {
    /// Checks whether a cell corner matches all required boundary edges.
    fn contains(&self, position: RawPosition) -> bool {
        self.x
            .is_none_or(|edge| (position.x - edge).abs() <= self.tolerance)
            && self
                .y
                .is_none_or(|edge| (position.y - edge).abs() <= self.tolerance)
    }
}

/// Resolves group-B reference indices, canonicalising shared cell boundaries.
///
/// Adjacent cells can choose opposite edge corners in the source blocks, which
/// pulls shared boundary vertices apart during morphing and opens seams.
/// Boundary group-B vertices target one deterministic corner of their edge so
/// both cells blend the same vertex toward the same endpoint.
pub(super) fn resolve_references(
    cell: &TerrainCell,
    block: &GeometryBlockData,
    group_a_count: usize,
    base: &[RawPosition],
) -> Vec<Option<usize>> {
    let mut references: Vec<Option<usize>> = block
        .vertices
        .iter()
        .map(|vertex| {
            vertex
                .reference
                .map(usize::from)
                .filter(|reference| *reference < group_a_count)
        })
        .collect();

    if group_a_count == 0 || base.len() <= group_a_count {
        return references;
    }

    let half_raw = (1_u64 << (30 - u32::from(cell.level))) as f64;

    for (index, position) in base.iter().enumerate().skip(group_a_count) {
        let edges = boundary_edges(cell, *position, half_raw);

        if edges.x.is_none() && edges.y.is_none() {
            continue;
        }

        if let Some(corner) = canonical_corner(&edges, group_a_count, base, *position) {
            references[index] = Some(corner);
        }
    }

    references
}

/// Resolves which cell boundary edges contain one raw vertex position.
fn boundary_edges(cell: &TerrainCell, position: RawPosition, half_raw: f64) -> BoundaryEdges {
    let tolerance = (half_raw * 1.0e-5).max(1.0e-6);

    BoundaryEdges {
        x: matching_edge(
            position.x,
            cell.center_raw.x - half_raw,
            cell.center_raw.x + half_raw,
            tolerance,
        ),
        y: matching_edge(
            position.y,
            cell.center_raw.y - half_raw,
            cell.center_raw.y + half_raw,
            tolerance,
        ),
        tolerance,
    }
}

/// Returns the cell edge coordinate matching one raw position component.
fn matching_edge(value: f64, minimum: f64, maximum: f64, tolerance: f64) -> Option<f64> {
    if (value - minimum).abs() <= tolerance {
        Some(minimum)
    } else if (value - maximum).abs() <= tolerance {
        Some(maximum)
    } else {
        None
    }
}

/// Selects one deterministic group-A corner on the vertex's boundary edges.
fn canonical_corner(
    edges: &BoundaryEdges,
    group_a_count: usize,
    base: &[RawPosition],
    position: RawPosition,
) -> Option<usize> {
    let mut best: Option<(usize, f64, f64, f64)> = None;

    for (corner, corner_position) in base.iter().enumerate().take(group_a_count) {
        if !edges.contains(*corner_position) {
            continue;
        }

        let dx = corner_position.x - position.x;
        let dy = corner_position.y - position.y;
        let candidate = (
            corner,
            dx * dx + dy * dy,
            corner_position.x,
            corner_position.y,
        );

        if is_better_candidate(candidate, best) {
            best = Some(candidate);
        }
    }

    best.map(|(corner, ..)| corner)
}

/// Compares two corner candidates by XY distance then deterministic position.
fn is_better_candidate(
    candidate: (usize, f64, f64, f64),
    best: Option<(usize, f64, f64, f64)>,
) -> bool {
    let Some((_, best_distance, best_x, best_y)) = best else {
        return true;
    };

    let (_, distance, x, y) = candidate;

    distance < best_distance
        || (distance == best_distance && (x < best_x || (x == best_x && y < best_y)))
}
