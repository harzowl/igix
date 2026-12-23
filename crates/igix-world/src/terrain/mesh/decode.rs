//! Terrain packed-vertex decoding, morph endpoints and normal accumulation.

use igix_core::RawPosition;

use crate::error::WorldError;
use crate::geometry::SceneNormal;
use crate::terrain::source::GeometryBlockData;
use crate::terrain::{TerrainCell, TerrainHeightMapPlacement, heights};

use super::MeshInputs;

mod normals;

pub(super) use normals::subtract;
use normals::{RawNormal, RotatedCoordinates};

/// Lowest scene grid size clamped by the recovered terrain morph formula.
#[cfg(test)]
const MIN_MORPH_GRID_SIZE: i32 = 66;

/// One decoded cell vertex with live-morph endpoints and material data.
pub(super) struct DecodedVertex {
    /// Raw world position at morph weight zero.
    pub(super) detail_raw: RawPosition,

    /// Raw world position at morph weight one.
    pub(super) coarse_raw: RawPosition,

    /// Raw reference position used to evaluate the live morph weight.
    pub(super) weight_origin_raw: RawPosition,

    /// Reference group-A heightmap displacement in raw units for level 14.
    pub(super) morph_displacement_raw: f32,

    /// Two-bit UV plane selector from packed word bits 6..7.
    pub(super) selector_a: u8,

    /// Two-bit UV plane selector from packed word bits 8..9.
    pub(super) selector_b: u8,

    /// Material index selected at this vertex before morph inheritance.
    pub(super) material: i32,

    /// Reference group-A material when a group-B vertex crossed a boundary.
    pub(super) parent_material: Option<i32>,

    /// Normalized engine-space normal accumulated from detail endpoints.
    pub(super) normal: SceneNormal,
}

impl DecodedVertex {
    /// Decodes packed vertices, heightmap displacement and morph endpoints.
    pub(super) fn decode_cell(
        cell: &TerrainCell,
        block: &GeometryBlockData,
        context: &MeshInputs<'_>,
    ) -> Result<Vec<Self>, WorldError> {
        let vertex_count = block.vertices.len();
        let decoded_positions = decode_positions(cell, block, context);
        let base_positions = decoded_positions.positions;
        let materials = decoded_positions.materials;
        let group_a_count = block.group_a_count.min(vertex_count);
        let displacements = sample_height_displacements(cell, context, &base_positions);
        let references = block.resolve_references(group_a_count);
        let endpoints = build_endpoints(
            cell.level,
            group_a_count,
            &base_positions,
            &displacements,
            &references,
        );
        let parent_materials = parent_materials(&references, group_a_count, &materials);
        let normals = RawNormal::accumulate(&endpoints.detail, &block.triangles);

        Ok(block
            .vertices
            .iter()
            .enumerate()
            .map(|(index, vertex)| Self {
                detail_raw: endpoints.detail[index],
                coarse_raw: endpoints.coarse[index],
                weight_origin_raw: endpoints.origins[index],
                morph_displacement_raw: endpoints.morph_displacements[index],
                selector_a: vertex.uv_selector_a,
                selector_b: vertex.uv_selector_b,
                material: materials[index],
                parent_material: parent_materials[index],
                normal: normals[index].to_scene_normal(),
            })
            .collect())
    }
}

/// Raw base positions paired with sampled per-vertex material assignments.
struct DecodedPositions {
    /// Decoded base vertex positions in raw world units.
    positions: Vec<RawPosition>,

    /// Material index selected at each decoded vertex.
    materials: Vec<i32>,
}

/// Decodes raw base positions and samples per-vertex material assignments.
fn decode_positions(
    cell: &TerrainCell,
    block: &GeometryBlockData,
    context: &MeshInputs<'_>,
) -> DecodedPositions {
    let positions = cell.decode_raw_positions(block);
    let materials = positions
        .iter()
        .map(|raw| context.setup.sample_material(context.bitmaps, raw.x, raw.y))
        .collect();

    DecodedPositions {
        positions,
        materials,
    }
}

impl TerrainCell {
    /// Decodes raw base vertex positions for one terrain cell geometry block.
    pub(super) fn decode_raw_positions(&self, block: &GeometryBlockData) -> Vec<RawPosition> {
        decode_raw_positions_at(self.level, self.center_raw, self.orientation, block)
    }
}

/// Decodes raw base positions for one spatial cell frame and geometry block.
pub(super) fn decode_raw_positions_at(
    level: u8,
    center_raw: RawPosition,
    orientation: u8,
    block: &GeometryBlockData,
) -> Vec<RawPosition> {
    let scale = (1_u64 << (30 - u32::from(level))) as f64 / 24.0;
    let packed = &block.vertices;
    let mut positions = Vec::with_capacity(packed.len());

    for vertex in packed {
        let rotated =
            RotatedCoordinates::rotate(f64::from(vertex.x), f64::from(vertex.y), orientation);

        positions.push(RawPosition {
            x: center_raw.x + rotated.x * scale,
            y: center_raw.y + rotated.y * scale,
            z: center_raw.z + f64::from(vertex.z) * scale,
        });
    }

    positions
}

/// Samples raw heightmap displacement for every vertex of one cell.
fn sample_height_displacements(
    cell: &TerrainCell,
    context: &MeshInputs<'_>,
    positions: &[RawPosition],
) -> Vec<f32> {
    let mut displacements = vec![0.0_f32; positions.len()];

    if cell.level < 14 {
        return displacements;
    }

    let Some(heights) = context.heights else {
        return displacements;
    };
    let Some(placement) =
        TerrainHeightMapPlacement::find_covering(&context.setup.height_maps, cell.center_raw)
    else {
        return displacements;
    };

    for (index, position) in positions.iter().enumerate() {
        if let Some(displacement) =
            heights::sample_displacement(heights, placement, position.x, position.y)
        {
            displacements[index] = displacement;
        }
    }

    displacements
}

/// Mutable morph endpoint arrays built for one cell.
struct MorphEndpoints {
    /// Detail positions at morph weight zero.
    detail: Vec<RawPosition>,

    /// Coarse positions at morph weight one.
    coarse: Vec<RawPosition>,

    /// Reference positions used to evaluate live morph weights.
    origins: Vec<RawPosition>,

    /// Reference group-A raw heightmap displacements for level 14.
    morph_displacements: Vec<f32>,
}

impl MorphEndpoints {
    /// Allocates zeroed endpoint arrays for one vertex count.
    fn new(count: usize) -> Self {
        Self {
            detail: vec![RawPosition::ZERO; count],
            coarse: vec![RawPosition::ZERO; count],
            origins: vec![RawPosition::ZERO; count],
            morph_displacements: vec![0.0_f32; count],
        }
    }
}

/// Builds detail/coarse endpoints and weight origins for every vertex.
fn build_endpoints(
    level: u8,
    group_a_count: usize,
    base: &[RawPosition],
    displacements: &[f32],
    references: &[Option<usize>],
) -> MorphEndpoints {
    let mut endpoints = MorphEndpoints::new(base.len());

    build_group_a_endpoints(level, group_a_count, base, displacements, &mut endpoints);
    build_group_b_endpoints(
        level,
        group_a_count,
        base,
        displacements,
        references,
        &mut endpoints,
    );

    endpoints
}

/// Builds morph endpoints for base group-A vertices.
fn build_group_a_endpoints(
    level: u8,
    group_a_count: usize,
    base: &[RawPosition],
    displacements: &[f32],
    endpoints: &mut MorphEndpoints,
) {
    for index in 0..group_a_count {
        let base_position = base[index];
        let displacement = displacements[index];
        let mut detail_position = base_position;
        let mut origin_position = base_position;

        if level >= 14 {
            detail_position.z += f64::from(displacement);
        }

        if level > 14 {
            origin_position.z += f64::from(displacement);
            endpoints.coarse[index] = detail_position;
        } else {
            endpoints.coarse[index] = base_position;
        }

        endpoints.detail[index] = detail_position;
        endpoints.origins[index] = origin_position;
    }
}

/// Builds morph endpoints for group-B vertices referencing group A.
fn build_group_b_endpoints(
    level: u8,
    group_a_count: usize,
    base: &[RawPosition],
    displacements: &[f32],
    references: &[Option<usize>],
    endpoints: &mut MorphEndpoints,
) {
    for index in group_a_count..base.len() {
        let mut own = base[index];

        if level >= 14 {
            own.z += f64::from(displacements[index]);
        }

        let Some(reference) = references[index] else {
            endpoints.detail[index] = own;
            endpoints.coarse[index] = own;
            endpoints.origins[index] = own;

            continue;
        };

        if reference >= group_a_count {
            endpoints.detail[index] = own;
            endpoints.coarse[index] = own;
            endpoints.origins[index] = own;

            continue;
        }

        endpoints.detail[index] = own;
        endpoints.origins[index] = endpoints.origins[reference];

        if level == 14 {
            endpoints.coarse[index] = endpoints.coarse[reference];
            endpoints.morph_displacements[index] = displacements[reference];
        } else if level > 14 {
            endpoints.coarse[index] = endpoints.detail[reference];
        } else {
            endpoints.coarse[index] = endpoints.coarse[reference];
        }
    }
}

/// Resolves parent group-A materials for crossing group-B vertices.
fn parent_materials(
    references: &[Option<usize>],
    group_a_count: usize,
    materials: &[i32],
) -> Vec<Option<i32>> {
    let mut parents = vec![None; references.len()];

    for index in group_a_count..references.len() {
        let Some(reference) = references[index] else {
            continue;
        };

        if reference < group_a_count && materials[reference] != materials[index] {
            parents[index] = Some(materials[reference]);
        }
    }

    parents
}

/// Computes the recovered terrain LOD morph weight from the active camera.
///
/// Uses the full raw-space Chebyshev separation (X, Y and Z), matching the
/// recovered morph-weight helper.
#[cfg(test)]
pub(super) fn morph_weight(
    raw: RawPosition,
    level: u8,
    camera_raw: RawPosition,
    grid_size: i32,
) -> f32 {
    let grid_size = grid_size.max(MIN_MORPH_GRID_SIZE);
    let offset =
        crate::terrain::materials::round_half_away(f64::from(grid_size + 64) * 0.375) as f32;
    let factor = 2.666_666_7_f32 / (grid_size - 64) as f32;
    let exponent = (25_i32 - i32::from(level)) & 31;
    let unit = 0.375_f32 / (1_u64 << exponent) as f32;
    let dx = ((raw.x - camera_raw.x) as f32).abs();
    let dy = ((raw.y - camera_raw.y) as f32).abs();
    let dz = ((raw.z - camera_raw.z) as f32).abs();
    let max_abs = dx.max(dy).max(dz);

    ((max_abs * unit - offset) * factor).clamp(0.0, 1.0)
}
