//! Terrain leaf-cell geometry decoding into multi-pass mesh groups.

mod decode;
mod groups;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use igix_core::RawPosition;
use igix_formats_terrain::{BitmapGrid, TerrainGeometry, TerrainGeometryBlock};

use crate::error::WorldError;
use crate::material::TerrainPass;
use crate::terrain::lightmaps::find_covering_placement;
use crate::terrain::materials::{MaterialSetup, project_material};
use crate::terrain::{
    TerrainCell, TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup,
};

use decode::{DecodedVertex, decode_vertices};
use groups::{GroupRequest, TerrainLayer, build_group, validate_projection};

/// Shared immutable inputs for leaf-cell mesh group construction.
struct MeshContext<'a> {
    /// Validated material tables and modifier samplers.
    setup: &'a MaterialSetup,

    /// Parsed bitmap masks sampled for vertex material assignment.
    bitmaps: &'a BitmapGrid<'a>,

    /// Resolved lightmap placements covering leaf cells.
    lightmaps: &'a [TerrainLightmapPlacement],

    /// Player spawn raw origin used for render-local rebasing.
    origin_raw: RawPosition,
}

/// Per-cell state tracking pass and lightmap emission across material groups.
struct CellEmitter<'a, 'ctx> {
    /// Cell supplied to every emitted group.
    cell: &'a TerrainCell,

    /// Shared cell construction inputs.
    context: &'a MeshContext<'ctx>,

    /// Decoded vertices for this cell.
    decoded: &'a [DecodedVertex],

    /// Flattened cell triangle triples.
    triangles: &'a [[usize; 3]],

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

        let draw_b = self.decoded.iter().any(|vertex| vertex.weight < 0.99);
        let draw_a = self.decoded.iter().any(|vertex| vertex.weight > 0.01);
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

/// Builds base/additive mesh groups for every leaf control cell.
pub(crate) fn build_mesh_groups(
    cells: &[TerrainCell],
    geometry: &TerrainGeometry<'_>,
    setup: &MaterialSetup,
    bitmaps: &BitmapGrid<'_>,
    lightmaps: &[TerrainLightmapPlacement],
    origin_raw: RawPosition,
) -> Result<Vec<TerrainMeshGroup>, WorldError> {
    let context = MeshContext {
        setup,
        bitmaps,
        lightmaps,
        origin_raw,
    };
    let mut groups = Vec::new();

    for cell in cells {
        build_cell_groups(cell, geometry, &context, &mut groups)?;
    }

    Ok(groups)
}

/// Decodes one leaf cell and appends each unique material layer group.
fn build_cell_groups(
    cell: &TerrainCell,
    geometry: &TerrainGeometry<'_>,
    context: &MeshContext<'_>,
    groups: &mut Vec<TerrainMeshGroup>,
) -> Result<(), WorldError> {
    let block = cell_block(cell, geometry)?;
    let decoded = decode_vertices(cell, block, context)?;
    let raw_positions: Vec<RawPosition> = decoded.iter().map(|vertex| vertex.raw).collect();
    let triangles = cell_triangles(block, &raw_positions);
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

/// Resolves and returns the geometry block owned by one leaf cell.
fn cell_block<'a, 'b>(
    cell: &TerrainCell,
    geometry: &'a TerrainGeometry<'b>,
) -> Result<&'a TerrainGeometryBlock<'b>, WorldError> {
    let offset = cell.geometry_offset.ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.cmd",
            format!("leaf cell {} has no geometry offset", cell.index),
        )
    })?;

    geometry.block_at(offset as usize).ok_or_else(|| {
        WorldError::terrain(
            "terrain/terrain.cmd",
            format!(
                "leaf cell {} offset {offset} is not a block start",
                cell.index
            ),
        )
    })
}

/// Collects upward-oriented vertex-index triples for every triangle in the block.
fn cell_triangles(
    block: &TerrainGeometryBlock<'_>,
    raw_positions: &[RawPosition],
) -> Vec<[usize; 3]> {
    block
        .triangles()
        .iter()
        .map(|triangle| {
            let indices = triangle.indices();

            orient_triangle(
                raw_positions,
                [
                    usize::from(indices[0]),
                    usize::from(indices[1]),
                    usize::from(indices[2]),
                ],
            )
        })
        .collect()
}

/// Reorders one triangle so its counter-clockwise face points toward raw +Z.
fn orient_triangle(raw_positions: &[RawPosition], mut triangle: [usize; 3]) -> [usize; 3] {
    let (Some(first), Some(second), Some(third)) = (
        raw_positions.get(triangle[0]).copied(),
        raw_positions.get(triangle[1]).copied(),
        raw_positions.get(triangle[2]).copied(),
    ) else {
        return triangle;
    };
    let normal_z =
        (second.x - first.x) * (third.y - first.y) - (second.y - first.y) * (third.x - first.x);

    if normal_z < 0.0 {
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
