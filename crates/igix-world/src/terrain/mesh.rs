//! Terrain leaf-cell geometry decoding into multi-pass mesh groups.

use std::collections::BTreeSet;

use igix_core::{RawPosition, RenderPosition};
use igix_formats_terrain::{BitmapGrid, TerrainGeometry, TerrainGeometryBlock};

use crate::error::WorldError;
use crate::geometry::{AxisAlignedBounds, SceneNormal, raw_to_local};
use crate::material::TerrainPass;
use crate::terrain::lightmaps::{find_covering_placement, lightmap_uv};
use crate::terrain::materials::{
    MaterialProjection, MaterialSetup, project_material, sample_material,
};
use crate::terrain::{
    TerrainCell, TerrainLightmapBinding, TerrainLightmapPlacement, TerrainMeshGroup,
    TerrainMeshVertex,
};
use crate::texture::TextureCoordinate;

/// One decoded cell vertex in raw world coordinates before engine mapping.
struct DecodedVertex {
    /// Raw world position in z-up units.
    raw: RawPosition,

    /// Two-bit UV plane selector from packed word bits 6..7.
    selector_a: u8,

    /// Two-bit UV plane selector from packed word bits 8..9.
    selector_b: u8,

    /// Material index selected by the modifier bilinear test.
    material: i32,

    /// Normalized engine-space normal accumulated from cell triangles.
    normal: SceneNormal,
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

    for cell in cells.iter().filter(|cell| cell.leaf) {
        build_cell_groups(cell, geometry, &context, &mut groups)?;
    }

    Ok(groups)
}

/// Decodes one leaf cell and appends each unique material group.
fn build_cell_groups(
    cell: &TerrainCell,
    geometry: &TerrainGeometry<'_>,
    context: &MeshContext<'_>,
    groups: &mut Vec<TerrainMeshGroup>,
) -> Result<(), WorldError> {
    let block = cell_block(cell, geometry)?;
    let decoded = decode_vertices(cell, block, context.setup, context.bitmaps)?;
    let triangles = cell_triangles(block);
    let materials = collect_materials(&decoded, &triangles);

    if triangles.is_empty() || materials.is_empty() {
        return Ok(());
    }

    let covariance = find_covering_placement(context.lightmaps, cell.center_raw);
    let mut first = true;

    for material in materials {
        let group = build_group(
            cell, context, &decoded, &triangles, material, first, covariance,
        )?;

        groups.push(group);
        first = false;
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

/// Decodes packed vertices and normals for one cell into raw world coordinates.
fn decode_vertices(
    cell: &TerrainCell,
    block: &TerrainGeometryBlock<'_>,
    setup: &MaterialSetup,
    bitmaps: &BitmapGrid<'_>,
) -> Result<Vec<DecodedVertex>, WorldError> {
    let scale = (1_u64 << (30 - u32::from(cell.level))) as f64 / 24.0;
    let packed = block.vertices();
    let mut raw_positions = Vec::with_capacity(packed.len());

    for vertex in packed {
        let (x, y) = rotate_raw_xy(f64::from(vertex.x), f64::from(vertex.y), cell.orientation);

        raw_positions.push(RawPosition {
            x: cell.center_raw.x + x * scale,
            y: cell.center_raw.y + y * scale,
            z: cell.center_raw.z + f64::from(vertex.z) * scale,
        });
    }

    let normals = accumulate_normals(&raw_positions, block.triangles());
    let mut vertices = Vec::with_capacity(packed.len());

    for (index, vertex) in packed.iter().enumerate() {
        let raw = raw_positions[index];
        let normal = raw_normal_to_engine(normals[index]);
        let material = sample_material(setup, bitmaps, raw.x, raw.y);

        vertices.push(DecodedVertex {
            raw,
            selector_a: vertex.uv_selector_a,
            selector_b: vertex.uv_selector_b,
            material,
            normal,
        });
    }

    Ok(vertices)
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
fn subtract(right: RawPosition, left: RawPosition) -> RawPosition {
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

/// Collects flattened vertex-index triples for every triangle in the block.
fn cell_triangles(block: &TerrainGeometryBlock<'_>) -> Vec<[usize; 3]> {
    block
        .triangles()
        .iter()
        .map(|triangle| {
            let indices = triangle.indices();

            [
                usize::from(indices[0]),
                usize::from(indices[1]),
                usize::from(indices[2]),
            ]
        })
        .collect()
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

/// Builds one material group containing all cell vertices and triangles.
fn build_group(
    cell: &TerrainCell,
    context: &MeshContext<'_>,
    decoded: &[DecodedVertex],
    triangles: &[[usize; 3]],
    material_index: i32,
    first_group: bool,
    covariance: Option<&TerrainLightmapPlacement>,
) -> Result<TerrainMeshGroup, WorldError> {
    let setup = context.setup;
    let layer_a = project_material(setup, material_index, cell.level, cell.center_raw, 0)?;
    let layer_b = project_material(setup, material_index, cell.level, cell.center_raw, 1)?;

    validate_projection(setup, layer_a)?;
    validate_projection(setup, layer_b)?;

    let vertices = build_vertices(
        cell,
        decoded,
        material_index,
        &layer_a,
        &layer_b,
        covariance,
        context.origin_raw,
    );
    let positions: Vec<RenderPosition> = vertices.iter().map(|vertex| vertex.position).collect();
    let bounds = AxisAlignedBounds::from_positions(&positions).unwrap_or(cell.bounds);
    let indices = triangles
        .iter()
        .flat_map(|triangle| triangle.iter().map(|index| *index as u32))
        .collect();
    let lightmap = covariance.map(|placement| TerrainLightmapBinding {
        texture_index: placement.chunk_index,
        task_index: placement.task_index,
    });

    Ok(TerrainMeshGroup {
        cell_index: cell.index,
        material_index,
        level: cell.level,
        pass: if first_group {
            TerrainPass::Base
        } else {
            TerrainPass::Additive
        },
        base_texture_index: layer_b.texture_index,
        secondary_texture_index: layer_a.texture_index,
        lightmap,
        vertices,
        indices,
        bounds,
    })
}

/// Checks one projection texture index against the decoded atlas length.
fn validate_projection(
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

/// Builds render-local group vertices from decoded cell vertices and projections.
fn build_vertices(
    cell: &TerrainCell,
    decoded: &[DecodedVertex],
    material_index: i32,
    layer_a: &MaterialProjection,
    layer_b: &MaterialProjection,
    covariance: Option<&TerrainLightmapPlacement>,
    origin_raw: RawPosition,
) -> Vec<TerrainMeshVertex> {
    decoded
        .iter()
        .map(|vertex| {
            let relative = subtract(vertex.raw, cell.center_raw);

            TerrainMeshVertex {
                position: raw_to_local(vertex.raw, origin_raw),
                normal: vertex.normal,
                base_uv: layer_uv(layer_b, relative, vertex.selector_b, cell.orientation),
                secondary_uv: layer_uv(layer_a, relative, vertex.selector_a, cell.orientation),
                lightmap_uv: covariance.map_or_else(TextureCoordinate::zero, |placement| {
                    lightmap_uv(placement, vertex.raw.x, vertex.raw.y)
                }),
                base_mask: if vertex.material == material_index {
                    255
                } else {
                    0
                },
                secondary_mask: 0,
            }
        })
        .collect()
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
