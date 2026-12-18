//! Terrain packed-vertex decoding, morph weights and normal accumulation.

use igix_core::RawPosition;
use igix_formats_terrain::TerrainGeometryBlock;

use crate::error::WorldError;
use crate::geometry::SceneNormal;
use crate::terrain::TerrainCell;
use crate::terrain::materials::sample_material;

use super::MeshContext;

/// Default scene grid size recovered for terrain LOD morph weighting.
const MORPH_GRID_SIZE: i32 = 115;

/// Minimum scene grid size clamped by the recovered terrain morph formula.
const MORPH_MIN_GRID_SIZE: i32 = 70;

/// One decoded cell vertex in raw world coordinates after morph blending.
pub(super) struct DecodedVertex {
    /// Raw world position in z-up units after group-B morph blending.
    pub(super) raw: RawPosition,

    /// Two-bit UV plane selector from packed word bits 6..7.
    pub(super) selector_a: u8,

    /// Two-bit UV plane selector from packed word bits 8..9.
    pub(super) selector_b: u8,

    /// Material index selected at this vertex before morph inheritance.
    pub(super) material: i32,

    /// Reference group-A material when a group-B vertex crossed a boundary.
    pub(super) parent_material: Option<i32>,

    /// Terrain LOD morph weight in 0..=1 for this vertex.
    pub(super) weight: f32,

    /// Normalized engine-space normal accumulated from morphed cell triangles.
    pub(super) normal: SceneNormal,
}

/// Raw normal accumulator in z-up coordinates.
#[derive(Debug, Clone, Copy, Default)]
struct RawNormal {
    /// X component accumulated from triangle cross products.
    x: f64,

    /// Y component accumulated from triangle cross products.
    y: f64,

    /// Z component accumulated from triangle cross products.
    z: f64,
}

/// Decodes packed vertices, morph-blends group B, and assigns final materials.
pub(super) fn decode_vertices(
    cell: &TerrainCell,
    block: &TerrainGeometryBlock<'_>,
    context: &MeshContext<'_>,
) -> Result<Vec<DecodedVertex>, WorldError> {
    let vertex_count = block.vertices().len();
    let (mut raw_positions, materials) = decode_positions(cell, block, context);
    let mut weights = vec![0.0_f32; vertex_count];
    let mut parent_materials = vec![None; vertex_count];
    let group_a_count = block.group_a_count().min(vertex_count);

    assign_group_a_weights(
        &raw_positions,
        group_a_count,
        cell.level,
        cell.center_raw,
        &mut weights,
    );
    blend_group_b(
        block,
        group_a_count,
        &mut raw_positions,
        &materials,
        &mut weights,
        &mut parent_materials,
    );

    let normals = accumulate_normals(&raw_positions, block.triangles());
    let vertices = block
        .vertices()
        .iter()
        .enumerate()
        .map(|(index, vertex)| DecodedVertex {
            raw: raw_positions[index],
            selector_a: vertex.uv_selector_a,
            selector_b: vertex.uv_selector_b,
            material: materials[index],
            parent_material: parent_materials[index],
            weight: weights[index],
            normal: raw_normal_to_engine(normals[index]),
        })
        .collect();

    Ok(vertices)
}

/// Decodes raw positions and samples per-vertex material assignments.
fn decode_positions(
    cell: &TerrainCell,
    block: &TerrainGeometryBlock<'_>,
    context: &MeshContext<'_>,
) -> (Vec<RawPosition>, Vec<i32>) {
    let scale = (1_u64 << (30 - u32::from(cell.level))) as f64 / 24.0;
    let packed = block.vertices();
    let mut positions = Vec::with_capacity(packed.len());
    let mut materials = Vec::with_capacity(packed.len());

    for vertex in packed {
        let (x, y) = rotate_raw_xy(f64::from(vertex.x), f64::from(vertex.y), cell.orientation);
        let raw = RawPosition {
            x: cell.center_raw.x + x * scale,
            y: cell.center_raw.y + y * scale,
            z: cell.center_raw.z + f64::from(vertex.z) * scale,
        };
        let material = sample_material(context.setup, context.bitmaps, raw.x, raw.y);

        materials.push(material);
        positions.push(raw);
    }

    (positions, materials)
}

/// Assigns near-camera morph weights to base group-A vertices from the cell centre.
fn assign_group_a_weights(
    positions: &[RawPosition],
    group_a_count: usize,
    level: u8,
    origin_raw: RawPosition,
    weights: &mut [f32],
) {
    for index in 0..group_a_count {
        weights[index] = morph_weight(positions[index], level, origin_raw);
    }
}

/// Blends group-B vertices toward their group-A references and parent materials.
fn blend_group_b(
    block: &TerrainGeometryBlock<'_>,
    group_a_count: usize,
    positions: &mut [RawPosition],
    materials: &[i32],
    weights: &mut [f32],
    parent_materials: &mut [Option<i32>],
) {
    let packed = block.vertices();

    for index in group_a_count..packed.len() {
        let Some(reference) = packed[index].reference.map(usize::from) else {
            weights[index] = 0.0;
            continue;
        };

        if reference >= group_a_count {
            weights[index] = 0.0;
            continue;
        }

        let weight = weights[reference];
        let reference_position = positions[reference];
        let current = positions[index];

        weights[index] = weight;
        positions[index] = RawPosition {
            x: current.x + (reference_position.x - current.x) * f64::from(weight),
            y: current.y + (reference_position.y - current.y) * f64::from(weight),
            z: current.z + (reference_position.z - current.z) * f64::from(weight),
        };

        if materials[reference] != materials[index] {
            parent_materials[index] = Some(materials[reference]);
        }
    }
}

/// Computes the recovered terrain LOD morph weight from a reference camera position.
pub(super) fn morph_weight(raw: RawPosition, level: u8, origin_raw: RawPosition) -> f32 {
    let grid_size = MORPH_GRID_SIZE.max(MORPH_MIN_GRID_SIZE);
    let offset = ((grid_size + 64) as f64 * 0.375).round() as f32;
    let factor = 2.666_666_7_f32 / (grid_size - 64) as f32;
    let exponent = (25_i32 - i32::from(level)) & 31;
    let unit = 0.375_f32 / (1_u64 << exponent) as f32;
    let dx = ((raw.x - origin_raw.x) as f32).abs();
    let dy = ((raw.y - origin_raw.y) as f32).abs();
    let dz = ((raw.z - origin_raw.z) as f32).abs();
    let max_abs = dx.max(dy).max(dz);

    ((max_abs * unit - offset) * factor).clamp(0.0, 1.0)
}

/// Rotates packed raw X/Y deltas by the recovered three-bit orientation flags.
fn rotate_raw_xy(mut x: f64, mut y: f64, flags: u8) -> (f64, f64) {
    if (flags & 4) != 0 {
        x = -x;
    }

    if (flags & 1) == 0 {
        if (flags & 2) != 0 {
            x = -x;
            y = -y;
        }
    } else if (flags & 2) == 0 {
        let temporary = y;

        y = x;
        x = -temporary;
    } else {
        let temporary = y;

        y = -x;
        x = temporary;
    }

    (x, y)
}

/// Accumulates raw face normals over valid triangle words.
fn accumulate_normals(
    positions: &[RawPosition],
    triangles: &[igix_formats_terrain::TerrainTriangle],
) -> Vec<RawNormal> {
    let mut normals = vec![RawNormal::default(); positions.len()];

    for triangle in triangles {
        let indices = triangle.indices().map(usize::from);

        if indices.iter().any(|index| *index >= positions.len()) {
            continue;
        }

        add_triangle_normal(positions, indices, &mut normals);
    }

    normals
}

/// Adds one triangle cross product to its three vertex normals.
fn add_triangle_normal(positions: &[RawPosition], indices: [usize; 3], normals: &mut [RawNormal]) {
    let first = positions[indices[0]];
    let second = positions[indices[1]];
    let third = positions[indices[2]];
    let edge_one = subtract(second, first);
    let edge_two = subtract(third, first);
    let mut normal = RawNormal {
        x: edge_one.y * edge_two.z - edge_one.z * edge_two.y,
        y: edge_one.z * edge_two.x - edge_one.x * edge_two.z,
        z: edge_one.x * edge_two.y - edge_one.y * edge_two.x,
    };

    if normal.z < 0.0 {
        normal.x = -normal.x;
        normal.y = -normal.y;
        normal.z = -normal.z;
    }

    for index in indices {
        normals[index].x += normal.x;
        normals[index].y += normal.y;
        normals[index].z += normal.z;
    }
}

/// Subtracts two raw positions for edge vector computation.
pub(super) fn subtract(right: RawPosition, left: RawPosition) -> RawPosition {
    RawPosition {
        x: right.x - left.x,
        y: right.y - left.y,
        z: right.z - left.z,
    }
}

/// Converts one raw z-up normal into a normalized engine-space normal.
fn raw_normal_to_engine(normal: RawNormal) -> SceneNormal {
    SceneNormal {
        x: normal.x as f32,
        y: normal.z as f32,
        z: -normal.y as f32,
    }
    .normalized()
}
