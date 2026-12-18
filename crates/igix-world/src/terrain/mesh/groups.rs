//! Terrain material-layer group emission, masks and projection UVs.

use igix_core::{RawPosition, RenderPosition};

use crate::error::WorldError;
use crate::geometry::{AxisAlignedBounds, raw_to_local};
use crate::material::TerrainPass;
use crate::terrain::lightmaps::lightmap_uv;
use crate::terrain::materials::{MaterialProjection, MaterialSetup};
use crate::terrain::{
    TerrainCell, TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup,
    TerrainMeshVertex,
};
use crate::texture::TextureCoordinate;

use super::MeshContext;
use super::decode::{DecodedVertex, subtract};

/// Selects which projection layer a terrain mesh group renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TerrainLayer {
    /// Projection-B layer using the second material projection pair.
    Base,

    /// Projection-A layer using the first material projection pair.
    Secondary,
}

/// Inputs for building one material/projection mesh group.
pub(super) struct GroupRequest<'a> {
    /// Material index owning this group.
    pub(super) material_index: i32,

    /// Base or additive draw role for the group.
    pub(super) pass: TerrainPass,

    /// Projection layer rendered by the group.
    pub(super) layer: TerrainLayer,

    /// Primary projection for this layer.
    pub(super) layer_projection: &'a MaterialProjection,

    /// Other projection retained as secondary UV input.
    pub(super) other_projection: &'a MaterialProjection,

    /// Lightmap binding applied to this group when first in the cell.
    pub(super) lightmap: Option<TerrainLightmapBinding>,

    /// Whether this group is the first emitted geometry copy for the cell.
    pub(super) primary: bool,
}

/// Inputs for constructing one group's render vertices.
struct VertexBuild<'a> {
    /// Material index owning this group.
    material_index: i32,

    /// Primary projection for this layer.
    layer_projection: &'a MaterialProjection,

    /// Other projection retained as secondary UV input.
    other_projection: &'a MaterialProjection,

    /// Projection layer rendered by the group.
    layer: TerrainLayer,

    /// Resolved lightmap placement covering the cell.
    covariance: Option<&'a TerrainLightmapPlacement>,

    /// Player spawn raw origin used for render-local rebasing.
    origin_raw: RawPosition,
}

/// Checks one projection texture index against the decoded atlas length.
pub(super) fn validate_projection(
    setup: &MaterialSetup,
    projection: MaterialProjection,
) -> Result<(), WorldError> {
    if projection.texture_index >= setup.terrain_texture_count {
        return Err(WorldError::terrain(
            "terrain/terrain.qvm",
            format!(
                "projection texture {} exceeds {} atlas blocks",
                projection.texture_index, setup.terrain_texture_count
            ),
        ));
    }

    Ok(())
}

/// Builds one material layer group containing all cell vertices and triangles.
pub(super) fn build_group(
    cell: &TerrainCell,
    context: &MeshContext<'_>,
    decoded: &[DecodedVertex],
    triangles: &[[usize; 3]],
    request: GroupRequest<'_>,
) -> TerrainMeshGroup {
    let covariance = request.lightmap.and_then(|binding| {
        context
            .lightmaps
            .iter()
            .find(|placement| placement.task_index == binding.task_index)
    });
    let vertices = build_vertices(
        cell,
        decoded,
        &VertexBuild {
            material_index: request.material_index,
            layer_projection: request.layer_projection,
            other_projection: request.other_projection,
            layer: request.layer,
            covariance,
            origin_raw: context.origin_raw,
        },
    );
    let positions: Vec<RenderPosition> = vertices.iter().map(|vertex| vertex.position).collect();
    let bounds = AxisAlignedBounds::from_positions(&positions).unwrap_or(cell.bounds);
    let indices = triangles
        .iter()
        .flat_map(|triangle| triangle.iter().map(|index| *index as u32))
        .collect();

    TerrainMeshGroup {
        cell_index: cell.index,
        material_index: request.material_index,
        level: cell.level,
        pass: request.pass,
        base_texture_index: request.layer_projection.texture_index,
        secondary_texture_index: request.other_projection.texture_index,
        lightmap: request.lightmap,
        cell_primary: request.primary,
        vertices,
        indices,
        bounds,
    }
}

/// Builds render-local group vertices with the layer mask and projection UVs.
fn build_vertices(
    cell: &TerrainCell,
    decoded: &[DecodedVertex],
    request: &VertexBuild<'_>,
) -> Vec<TerrainMeshVertex> {
    decoded
        .iter()
        .map(|vertex| {
            let (base_uv, secondary_uv, mask) = vertex_projection(cell, vertex, request);

            TerrainMeshVertex {
                position: raw_to_local(vertex.raw, request.origin_raw),
                normal: vertex.normal,
                base_uv,
                secondary_uv,
                lightmap_uv: request
                    .covariance
                    .map_or_else(TextureCoordinate::zero, |placement| {
                        lightmap_uv(placement, vertex.raw.x, vertex.raw.y)
                    }),
                base_mask: mask,
                secondary_mask: 0,
            }
        })
        .collect()
}

/// Selects a vertex's primary/secondary UVs and group mask for one layer.
fn vertex_projection(
    cell: &TerrainCell,
    vertex: &DecodedVertex,
    request: &VertexBuild<'_>,
) -> (TextureCoordinate, TextureCoordinate, u8) {
    let relative = subtract(vertex.raw, cell.center_raw);
    let (mask_b, mask_a) = vertex_masks(
        request.material_index,
        vertex.material,
        vertex.parent_material,
        vertex.weight,
    );

    match request.layer {
        TerrainLayer::Base => (
            layer_uv(
                request.layer_projection,
                relative,
                vertex.selector_b,
                cell.orientation,
            ),
            layer_uv(
                request.other_projection,
                relative,
                vertex.selector_a,
                cell.orientation,
            ),
            mask_b,
        ),
        TerrainLayer::Secondary => (
            layer_uv(
                request.layer_projection,
                relative,
                vertex.selector_a,
                cell.orientation,
            ),
            layer_uv(
                request.other_projection,
                relative,
                vertex.selector_b,
                cell.orientation,
            ),
            mask_a,
        ),
    }
}

/// Computes projection-B and projection-A grayscale masks for one material group.
pub(super) fn vertex_masks(
    group_material: i32,
    vertex_material: i32,
    parent_material: Option<i32>,
    weight: f32,
) -> (u8, u8) {
    let weight = weight.clamp(0.0, 1.0);
    let s = 1.0 - weight;
    let g1 = (s * 255.0 + 0.5) as i32;
    let g2 = (s * s * 255.0 + 0.5) as i32;

    let (mask_b, mask_a) = if parent_material.is_some_and(|parent| group_material == parent) {
        (g1 - g2, 255 - 2 * g1 + g2)
    } else if group_material == vertex_material {
        if parent_material.is_some() {
            (g2, g1 - g2)
        } else {
            (g1, 255 - g1)
        }
    } else {
        (0, 0)
    };

    (mask_b.clamp(0, 255) as u8, mask_a.clamp(0, 255) as u8)
}

/// Computes one layer UV selecting among XY, YZ and XZ projection planes.
fn layer_uv(
    projection: &MaterialProjection,
    relative: RawPosition,
    selector: u8,
    orientation: u8,
) -> TextureCoordinate {
    let x = relative.x as f32;
    let y = relative.y as f32;
    let z = relative.z as f32;
    let weight = projection.weight;

    if selector == 0 {
        return TextureCoordinate {
            u: x * weight + projection.base_x,
            v: y * weight + projection.base_y,
        };
    }

    if ((selector ^ (orientation & 1)) & 1) != 0 {
        return TextureCoordinate {
            u: y * weight + projection.base_y,
            v: z * weight + projection.base_z,
        };
    }

    TextureCoordinate {
        u: x * weight + projection.base_x,
        v: z * weight + projection.base_z,
    }
}
