//! Terrain cell geometry decoding into multi-pass mesh groups.

/// Decodes collision vertex positions for one cell frame with heightmap displacement.
pub(crate) fn collision_positions(
    level: u8,
    center_raw: RawPosition,
    orientation: u8,
    block: &GeometryBlockData,
    heights: Option<&HeightGrid<'_>>,
    height_maps: &[TerrainHeightMapPlacement],
) -> Vec<RawPosition> {
    let mut positions = decode::decode_raw_positions_at(level, center_raw, orientation, block);

    if level < 14 {
        return positions;
    }

    let Some(heights) = heights else {
        return positions;
    };
    let Some(placement) = heights::find_covering_placement(height_maps, center_raw) else {
        return positions;
    };

    for position in &mut positions {
        if let Some(displacement) =
            heights::sample_displacement(heights, placement, position.x, position.y)
        {
            position.z += f64::from(displacement);
        }
    }

    positions
}

mod decode;
mod groups;
mod references;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use igix_core::RawPosition;
use igix_formats_terrain::{BitmapGrid, HeightGrid};

use crate::error::WorldError;
use crate::material::TerrainPass;
use crate::terrain::heights;
use crate::terrain::lightmaps::find_covering_placement;
use crate::terrain::materials::{MaterialSetup, project_material};
use crate::terrain::source::{GeometryBlockData, GeometryTriangle};
use crate::terrain::{
    TerrainCell, TerrainHeightMapPlacement, TerrainLightmapBinding, TerrainLightmapPlacement,
    TerrainMeshGroup,
};

use decode::{DecodedVertex, decode_vertices};
use groups::{GroupRequest, TerrainLayer, build_group, validate_projection};

/// One cell triangle with named vertex corner indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellTriangle {
    /// Index of the first triangle corner in the decoded cell vertex list.
    pub(super) first: usize,

    /// Index of the second triangle corner in the decoded cell vertex list.
    pub(super) second: usize,

    /// Index of the third triangle corner in the decoded cell vertex list.
    pub(super) third: usize,
}

impl From<&GeometryTriangle> for CellTriangle {
    fn from(triangle: &GeometryTriangle) -> Self {
        Self {
            first: usize::from(triangle.first),
            second: usize::from(triangle.second),
            third: usize::from(triangle.third),
        }
    }
}

/// Shared immutable inputs for cell mesh group construction.
pub(crate) struct MeshInputs<'a> {
    /// Validated material tables and modifier samplers.
    pub(crate) setup: &'a MaterialSetup,

    /// Parsed bitmap masks sampled for vertex material assignment.
    pub(crate) bitmaps: &'a BitmapGrid<'a>,

    /// Optional parsed height grid sampled for level-14+ displacement.
    pub(crate) heights: Option<&'a HeightGrid<'a>>,

    /// Resolved lightmap placements covering cells.
    pub(crate) lightmaps: &'a [TerrainLightmapPlacement],

    /// Player spawn raw origin used for render-local rebasing.
    pub(crate) origin_raw: RawPosition,
}

/// Per-cell state tracking pass and lightmap emission across material groups.
struct CellEmitter<'a, 'ctx> {
    /// Cell supplied to every emitted group.
    cell: &'a TerrainCell,

    /// Shared cell construction inputs.
    context: &'a MeshInputs<'ctx>,

    /// Decoded vertices for this cell.
    decoded: &'a [DecodedVertex],

    /// Cell triangles with oriented corner indices.
    triangles: &'a [CellTriangle],

    /// Lightmap placement covering the cell centre.
    covariance: Option<&'a TerrainLightmapPlacement>,

    /// Whether a material layer group has already been emitted.
    first: bool,

    /// Whether this cell's lightmap has already been emitted.
    lightmap_emitted: bool,
}

impl CellEmitter<'_, '_> {
    /// Emits projection-B and projection-A groups for one sorted material index.
    fn emit_material(
        &mut self,
        material: i32,
        groups: &mut Vec<TerrainMeshGroup>,
    ) -> Result<(), WorldError> {
        let cell = self.cell;
        let setup = self.context.setup;
        let layer_a = project_material(setup, material, cell.level, cell.center_raw, 0)?;
        let layer_b = project_material(setup, material, cell.level, cell.center_raw, 1)?;

        validate_projection(setup, layer_a)?;
        validate_projection(setup, layer_b)?;

        let primary = self.first;
        let b_pass = if primary {
            TerrainPass::Base
        } else {
            TerrainPass::Additive
        };

        self.first = false;

        groups.push(build_group(
            cell,
            self.context,
            self.decoded,
            self.triangles,
            GroupRequest {
                material_index: material,
                pass: b_pass,
                layer: TerrainLayer::Base,
                layer_projection: &layer_b,
                other_projection: &layer_a,
                lightmap: self.next_lightmap(),
                primary,
            },
        ));
        groups.push(build_group(
            cell,
            self.context,
            self.decoded,
            self.triangles,
            GroupRequest {
                material_index: material,
                pass: TerrainPass::Additive,
                layer: TerrainLayer::Secondary,
                layer_projection: &layer_a,
                other_projection: &layer_b,
                lightmap: None,
                primary: false,
            },
        ));

        Ok(())
    }

    /// Returns the lightmap binding once for this cell's first emitted group.
    fn next_lightmap(&mut self) -> Option<TerrainLightmapBinding> {
        if self.lightmap_emitted {
            return None;
        }

        self.lightmap_emitted = self.covariance.is_some();

        self.covariance.map(|placement| TerrainLightmapBinding {
            texture_index: placement.chunk_index,
            task_index: placement.task_index,
        })
    }
}

/// Builds base/additive mesh groups for a camera-selected terrain cut.
pub(crate) fn build_mesh_groups(
    cells: &[TerrainCell],
    blocks: &[GeometryBlockData],
    context: &MeshInputs<'_>,
) -> Result<Vec<TerrainMeshGroup>, WorldError> {
    let mut groups = Vec::new();

    for cell in cells {
        build_cell_groups(cell, blocks, context, &mut groups)?;
    }

    Ok(groups)
}

/// Decodes one selected cell and appends each unique material layer group.
fn build_cell_groups(
    cell: &TerrainCell,
    blocks: &[GeometryBlockData],
    context: &MeshInputs<'_>,
    groups: &mut Vec<TerrainMeshGroup>,
) -> Result<(), WorldError> {
    let block = cell_block(cell, blocks)?;
    let decoded = decode_vertices(cell, block, context)?;
    let triangles = cell_triangles(block, cell.orientation);
    let materials = collect_materials(&decoded, &triangles);

    if triangles.is_empty() || materials.is_empty() {
        return Ok(());
    }

    let covariance = find_covering_placement(context.lightmaps, cell.center_raw);
    let mut emitter = CellEmitter {
        cell,
        context,
        decoded: &decoded,
        triangles: &triangles,
        covariance,
        first: true,
        lightmap_emitted: false,
    };

    for material in materials {
        emitter.emit_material(material, groups)?;
    }

    Ok(())
}

/// Resolves and returns the owned geometry block referenced by one cell.
fn cell_block<'a>(
    cell: &TerrainCell,
    blocks: &'a [GeometryBlockData],
) -> Result<&'a GeometryBlockData, WorldError> {
    let index = cell.geometry_block_index.ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.cmd",
            format!("cell {} has no geometry block index", cell.index),
        )
    })?;

    blocks.get(index).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.cmd",
            format!(
                "cell {} geometry block index {index} is out of range",
                cell.index
            ),
        )
    })
}

/// Collects source-wound vertex-index triangles for every block triangle.
fn cell_triangles(block: &GeometryBlockData, orientation: u8) -> Vec<CellTriangle> {
    block
        .triangles
        .iter()
        .map(|triangle| orient_triangle(orientation, CellTriangle::from(triangle)))
        .collect()
}

/// Reverses source triangle winding when the cell orientation is reflective.
fn orient_triangle(orientation: u8, mut triangle: CellTriangle) -> CellTriangle {
    if orientation & 4 != 0 {
        std::mem::swap(&mut triangle.second, &mut triangle.third);
    }

    triangle
}

/// Collects sorted unique material indices referenced by decoded vertices.
fn collect_materials(vertices: &[DecodedVertex], triangles: &[CellTriangle]) -> Vec<i32> {
    let mut materials = BTreeSet::new();

    for triangle in triangles {
        for index in [triangle.first, triangle.second, triangle.third] {
            if let Some(vertex) = vertices.get(index) {
                materials.insert(vertex.material);
            }
        }
    }

    materials.into_iter().collect()
}
