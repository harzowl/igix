//! Terrain packed-vertex decoding, morph weights and normal accumulation.

use igix_core::RawPosition;

use crate::error::WorldError;
use crate::geometry::SceneNormal;
use crate::terrain::materials::{round_half_away, sample_material};
use crate::terrain::source::{GeometryBlockData, GeometryTriangle};
use crate::terrain::{TerrainCell, heights};

use super::MeshInputs;

/// Lowest scene grid size clamped by the recovered terrain morph formula.
const MIN_MORPH_GRID_SIZE: i32 = 66;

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
    block: &GeometryBlockData,
    context: &MeshInputs<'_>,
) -> Result<Vec<DecodedVertex>, WorldError> {
    let vertex_count = block.vertices.len();
    let (mut raw_positions, materials) = decode_positions(cell, block, context);
    let mut weights = vec![0.0_f32; vertex_count];
    let mut parent_materials = vec![None; vertex_count];
    let group_a_count = block.group_a_count.min(vertex_count);
    let mut base_height_delta = vec![0.0_f32; vertex_count];

    apply_height_displacement(
        cell,
        group_a_count,
        context,
        &mut raw_positions,
        &mut base_height_delta,
    );
    assign_group_a_weights(
        &raw_positions,
        group_a_count,
        cell.level,
        context.camera_raw,
        context.grid_size,
        &mut weights,
    );
    fade_level_fourteen_displacement(
        cell.level,
        group_a_count,
        &base_height_delta,
        &weights,
        &mut raw_positions,
    );
    blend_group_b(
        block,
        group_a_count,
        &mut raw_positions,
        &materials,
        &mut weights,
        &mut parent_materials,
    );

    Ok(finish_vertices(
        block,
        raw_positions,
        materials,
        parent_materials,
        weights,
    ))
}

/// Fades level-14 group-A heightmap displacement by the morph weight.
fn fade_level_fourteen_displacement(
    level: u8,
    group_a_count: usize,
    base_height_delta: &[f32],
    weights: &[f32],
    positions: &mut [RawPosition],
) {
    if level != 14 {
        return;
    }

    for index in 0..group_a_count {
        if base_height_delta[index] != 0.0 {
            positions[index].z += f64::from((1.0 - weights[index]) * base_height_delta[index]);
        }
    }
}

/// Builds decoded vertex records and accumulated normals after morphing.
fn finish_vertices(
    block: &GeometryBlockData,
    raw_positions: Vec<RawPosition>,
    materials: Vec<i32>,
    parent_materials: Vec<Option<i32>>,
    weights: Vec<f32>,
) -> Vec<DecodedVertex> {
    let normals = accumulate_normals(&raw_positions, &block.triangles);

    block
        .vertices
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
        .collect()
}

/// Decodes raw positions and samples per-vertex material assignments.
fn decode_positions(
    cell: &TerrainCell,
    block: &GeometryBlockData,
    context: &MeshInputs<'_>,
) -> (Vec<RawPosition>, Vec<i32>) {
    let scale = (1_u64 << (30 - u32::from(cell.level))) as f64 / 24.0;
    let packed = &block.vertices;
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

/// Applies level-14+ heightmap displacement to cell vertices.
fn apply_height_displacement(
    cell: &TerrainCell,
    group_a_count: usize,
    context: &MeshInputs<'_>,
    positions: &mut [RawPosition],
    base_height_delta: &mut [f32],
) {
    if cell.level < 14 {
        return;
    }

    let Some(heights) = context.heights else {
        return;
    };
    let Some(placement) =
        heights::find_covering_placement(&context.setup.height_maps, cell.center_raw)
    else {
        return;
    };

    for (index, position) in positions.iter_mut().enumerate() {
        let Some(displacement) =
            heights::sample_displacement(heights, placement, position.x, position.y)
        else {
            continue;
        };

        if index < group_a_count {
            if cell.level > 14 {
                position.z += f64::from(displacement);
            } else {
                base_height_delta[index] = displacement;
            }
        } else {
            position.z += f64::from(displacement);
        }
    }
}

/// Assigns near-camera morph weights to base group-A vertices.
fn assign_group_a_weights(
    positions: &[RawPosition],
    group_a_count: usize,
    level: u8,
    camera_raw: RawPosition,
    grid_size: i32,
    weights: &mut [f32],
) {
    for index in 0..group_a_count {
        weights[index] = morph_weight(positions[index], level, camera_raw, grid_size);
    }
}

/// Blends group-B vertices toward their group-A references and parent materials.
fn blend_group_b(
    block: &GeometryBlockData,
    group_a_count: usize,
    positions: &mut [RawPosition],
    materials: &[i32],
    weights: &mut [f32],
    parent_materials: &mut [Option<i32>],
) {
    for index in group_a_count..block.vertices.len() {
        let Some(reference) = block.vertices[index].reference.map(usize::from) else {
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

/// Computes the recovered terrain LOD morph weight from the active camera.
pub(super) fn morph_weight(
    raw: RawPosition,
    level: u8,
    camera_raw: RawPosition,
    grid_size: i32,
) -> f32 {
    let grid_size = grid_size.max(MIN_MORPH_GRID_SIZE);
    let offset = round_half_away(f64::from(grid_size + 64) * 0.375) as f32;
    let factor = 2.666_666_7_f32 / (grid_size - 64) as f32;
    let exponent = (25_i32 - i32::from(level)) & 31;
    let unit = 0.375_f32 / (1_u64 << exponent) as f32;
    let dx = ((raw.x - camera_raw.x) as f32).abs();
    let dy = ((raw.y - camera_raw.y) as f32).abs();
    let dz = ((raw.z - camera_raw.z) as f32).abs();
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
fn accumulate_normals(positions: &[RawPosition], triangles: &[GeometryTriangle]) -> Vec<RawNormal> {
    let mut normals = vec![RawNormal::default(); positions.len()];

    for triangle in triangles {
        let indices = [
            usize::from(triangle.first),
            usize::from(triangle.second),
            usize::from(triangle.third),
        ];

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
