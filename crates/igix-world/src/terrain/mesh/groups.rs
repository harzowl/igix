//! Terrain material-layer group emission, masks and projection UVs.

use igix_core::{RawPosition, RenderPosition};

use crate::error::WorldError;
use crate::geometry::{AxisAlignedBounds, raw_to_local};
use crate::material::TerrainPass;
use crate::terrain::materials::{MaterialProjection, MaterialSetup};
use crate::terrain::{
    TerrainCell, TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup,
    TerrainMeshVertex,
};
use crate::texture::TextureCoordinate;

use super::decode::{DecodedVertex, subtract};
use super::{CellTriangle, MeshInputs};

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

    /// Lightmap binding applied to this group when first in the cell.
    pub(super) lightmap: Option<TerrainLightmapBinding>,

    /// Whether this group is the first emitted geometry copy for the cell.
    pub(super) primary: bool,

    /// Base or additive draw role for the group.
    pub(super) pass: TerrainPass,

    /// Projection layer rendered by the group.
    pub(super) layer: TerrainLayer,

    /// Primary projection for this layer.
    pub(super) layer_projection: &'a MaterialProjection,

    /// Other projection retained as secondary UV input.
    pub(super) other_projection: &'a MaterialProjection,
}

/// Inputs for constructing one group's render vertices.
struct VertexBuild<'a> {
    /// Material index owning this group.
    material_index: i32,

    /// Resolved lightmap placement covering the cell.
    covariance: Option<&'a TerrainLightmapPlacement>,

    /// Raw morph scale per metre for this cell level.
    morph_unit: f32,

    /// Primary projection for this layer.
    layer_projection: &'a MaterialProjection,

    /// Projection layer rendered by the group.
    layer: TerrainLayer,

    /// Player spawn raw origin used for render-local rebasing.
    origin_raw: RawPosition,
}

impl MaterialSetup {
    /// Checks one projection texture index against the decoded atlas length.
    pub(super) fn validate_projection(
        &self,
        projection: MaterialProjection,
    ) -> Result<(), WorldError> {
        if projection.texture_index >= self.terrain_texture_count {
            return Err(WorldError::terrain(
                "terrain/terrain.qvm",
                format!(
                    "projection texture {} exceeds {} atlas blocks",
                    projection.texture_index, self.terrain_texture_count
                ),
            ));
        }

        Ok(())
    }
}

impl TerrainMeshGroup {
    /// Builds one material layer group containing all cell vertices and triangles.
    pub(super) fn build(
        cell: &TerrainCell,
        context: &MeshInputs<'_>,
        decoded: &[DecodedVertex],
        triangles: &[CellTriangle],
        request: GroupRequest<'_>,
    ) -> Self {
        let covariance = request.lightmap.and_then(|binding| {
            context
                .lightmaps
                .iter()
                .find(|placement| placement.task_index == binding.task_index)
        });
        let exponent = (25_i32 - i32::from(cell.level)) & 31;
        let morph_unit = 4096.0_f32 * 0.375_f32 / (1_u64 << exponent) as f32;
        let vertices = build_vertices(
            cell,
            decoded,
            &VertexBuild {
                material_index: request.material_index,
                covariance,
                morph_unit,
                layer_projection: request.layer_projection,
                layer: request.layer,
                origin_raw: context.origin_raw,
            },
        );
        let positions: Vec<RenderPosition> = vertices
            .iter()
            .flat_map(|vertex| [vertex.position, vertex.coarse_position])
            .collect();
        let bounds = AxisAlignedBounds::from_positions(&positions).unwrap_or(cell.bounds);
        let indices = triangles
            .iter()
            .flat_map(|triangle| {
                [triangle.first, triangle.second, triangle.third].map(|index| index as u32)
            })
            .collect();

        Self {
            cell_index: cell.index,
            material_index: request.material_index,
            level: cell.level,
            base_texture_index: request.layer_projection.texture_index,
            secondary_texture_index: request.other_projection.texture_index,
            lightmap: request.lightmap,
            cell_primary: request.primary,
            vertices,
            indices,
            pass: request.pass,
            bounds,
        }
    }
}

/// Resolved surface projection values for one vertex group.
struct SurfaceProjection {
    /// Texture coordinate at the detail morph endpoint.
    uv: TextureCoordinate,

    /// UV change per render-local metre of live morph movement.
    scale: f32,

    /// Axis selection flags for live UV recomputation.
    axis_mode: u8,

    /// Crossfade mask formula mode evaluated by the shader.
    mask_mode: u8,
}

/// Builds render-local group vertices with the layer mask and projection UVs.
fn build_vertices(
    cell: &TerrainCell,
    decoded: &[DecodedVertex],
    request: &VertexBuild<'_>,
) -> Vec<TerrainMeshVertex> {
    decoded
        .iter()
        .map(|vertex| build_vertex(cell, vertex, request))
        .collect()
}

/// Builds one render-local terrain vertex from decoded and projected data.
fn build_vertex(
    cell: &TerrainCell,
    vertex: &DecodedVertex,
    request: &VertexBuild<'_>,
) -> TerrainMeshVertex {
    let projection = vertex_projection(cell, vertex, request);
    let lightmap_uv = request
        .covariance
        .map_or_else(TextureCoordinate::zero, |placement| {
            placement.lightmap_uv(vertex.detail_raw.x, vertex.detail_raw.y)
        });
    let lightmap_uv_scale = request
        .covariance
        .map_or(0.0, |placement| placement.world_uv_scale * 4096.0);

    TerrainMeshVertex {
        position: raw_to_local(vertex.detail_raw, request.origin_raw),
        coarse_position: raw_to_local(vertex.coarse_raw, request.origin_raw),
        normal: vertex.normal,
        base_uv: projection.uv,
        lightmap_uv,
        morph_origin: raw_to_local(vertex.weight_origin_raw, request.origin_raw),
        morph_unit: request.morph_unit,
        morph_displacement: vertex.morph_displacement_raw / 4096.0,
        mask_mode: projection.mask_mode,
        uv_scale: projection.scale,
        uv_axis_mode: projection.axis_mode,
        lightmap_uv_scale,
    }
}

/// Selects a vertex's projection UV, scale, axis mode and layer mask mode.
fn vertex_projection(
    cell: &TerrainCell,
    vertex: &DecodedVertex,
    request: &VertexBuild<'_>,
) -> SurfaceProjection {
    let relative = subtract(vertex.detail_raw, cell.center_raw);
    let selector = match request.layer {
        TerrainLayer::Base => vertex.selector_b,
        TerrainLayer::Secondary => vertex.selector_a,
    };

    SurfaceProjection {
        uv: layer_uv(
            request.layer_projection,
            relative,
            selector,
            cell.orientation,
        ),
        scale: request.layer_projection.weight * 4096.0,
        axis_mode: uv_axis_mode(selector, cell.orientation),
        mask_mode: request.layer.mask_mode(
            request.material_index,
            vertex.material,
            vertex.parent_material,
        ),
    }
}

/// Selects the engine-axis basis for shader-side live UV recomputation.
pub(super) fn uv_axis_mode(selector: u8, orientation: u8) -> u8 {
    if selector == 0 {
        return 0;
    }

    if ((selector ^ (orientation & 1)) & 1) != 0 {
        return 3;
    }

    2
}

impl TerrainLayer {
    /// Encodes the crossfade mask formula for one layer and material relation.
    pub(super) fn mask_mode(
        self,
        group_material: i32,
        vertex_material: i32,
        parent_material: Option<i32>,
    ) -> u8 {
        if parent_material.is_some_and(|parent| group_material == parent) {
            return match self {
                Self::Base => 5,
                Self::Secondary => 4,
            };
        }

        if group_material != vertex_material {
            return 0;
        }

        if parent_material.is_some() {
            return match self {
                Self::Base => 2,
                Self::Secondary => 5,
            };
        }

        match self {
            Self::Base => 1,
            Self::Secondary => 3,
        }
    }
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
