//! Terrain cell geometry decoding into multi-pass mesh groups.

mod decode;
mod groups;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use igix_core::RawPosition;
use igix_formats_terrain::{BitmapGrid, HeightGrid};

use crate::error::WorldError;
use crate::material::TerrainPass;
use crate::terrain::lightmaps::find_covering_placement;
use crate::terrain::materials::{MaterialSetup, project_material};
use crate::terrain::source::GeometryBlockData;
use crate::terrain::{
    TerrainCell, TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup,
};

use decode::{DecodedVertex, decode_vertices};
use groups::{GroupRequest, TerrainLayer, build_group, validate_projection};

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

    /// Rounded absolute raw camera position driving LOD morph weights.
    pub(crate) camera_raw: RawPosition,

    /// Scene grid size controlling morph band distances.
    pub(crate) grid_size: i32,
}

/// Per-cell state tracking pass and lightmap emission across material groups.
struct CellEmitter<'a, 'ctx> {
    /// Cell supplied to every emitted group.
    cell: &'a TerrainCell,

    /// Shared cell construction inputs.
    context: &'a MeshInputs<'ctx>,

    /// Decoded vertices for this cell.
    decoded: &'a [DecodedVertex],

    /// Flattened cell triangle triples.
    triangles: &'a [[usize; 3]],

    /// Number of base group-A vertices driving morph flags.
    group_a_count: usize,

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

        let group_a = &self.decoded[..self.group_a_count.min(self.decoded.len())];
        let draw_b = group_a.iter().any(|vertex| vertex.weight < 0.99);
        let draw_a = group_a.iter().any(|vertex| vertex.weight > 0.01);
        let primary = self.first;
        let (emit_b, mut emit_a, b_pass, a_pass) = self.passes(draw_b, draw_a);

        if !emit_b && !emit_a {
            emit_a = true;
        }

        if emit_b {
            let request = GroupRequest {
                material_index: material,
                pass: b_pass,
                layer: TerrainLayer::Base,
                layer_projection: &layer_b,
                other_projection: &layer_a,
                lightmap: self.next_lightmap(),
                primary,
            };

            groups.push(build_group(
                cell,
                self.context,
                self.decoded,
                self.triangles,
                request,
            ));
        }

        if emit_a {
            let request = GroupRequest {
                material_index: material,
                pass: a_pass,
                layer: TerrainLayer::Secondary,
                layer_projection: &layer_a,
                other_projection: &layer_b,
                lightmap: self.next_lightmap(),
                primary: primary && !emit_b,
            };

            groups.push(build_group(
                cell,
                self.context,
                self.decoded,
                self.triangles,
                request,
            ));
        }

        Ok(())
    }

    /// Resolves which layer emits base and additive passes for the next material.
    fn passes(&mut self, draw_b: bool, draw_a: bool) -> (bool, bool, TerrainPass, TerrainPass) {
        let (mut emit_b, emit_a) = (draw_b, draw_a);

        if !self.first {
            return (emit_b, emit_a, TerrainPass::Additive, TerrainPass::Additive);
        }

        self.first = false;

        if draw_b {
            return (emit_b, emit_a, TerrainPass::Base, TerrainPass::Additive);
        }

        emit_b = false;

        (emit_b, emit_a, TerrainPass::Additive, TerrainPass::Base)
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
        group_a_count: block.group_a_count,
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

/// Collects source-wound vertex-index triples for every triangle in the block.
fn cell_triangles(block: &GeometryBlockData, orientation: u8) -> Vec<[usize; 3]> {
    block
        .triangles
        .iter()
        .map(|triangle| {
            orient_triangle(
                orientation,
                [
                    usize::from(triangle.first),
                    usize::from(triangle.second),
                    usize::from(triangle.third),
                ],
            )
        })
        .collect()
}

/// Reverses source triangle winding when the cell orientation is reflective.
fn orient_triangle(orientation: u8, mut triangle: [usize; 3]) -> [usize; 3] {
    if orientation & 4 != 0 {
        triangle.swap(1, 2);
    }

    triangle
}

/// Collects sorted unique material indices referenced by decoded vertices.
fn collect_materials(vertices: &[DecodedVertex], triangles: &[[usize; 3]]) -> Vec<i32> {
    let mut materials = BTreeSet::new();

    for triangle in triangles {
        for index in *triangle {
            if let Some(vertex) = vertices.get(index) {
                materials.insert(vertex.material);
            }
        }
    }

    materials.into_iter().collect()
}
