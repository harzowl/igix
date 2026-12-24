//! Breakable glass and fence placement extraction with precomputed shards.

use std::collections::HashMap;

use igix_core::RenderPosition;
use igix_gameplay::definitions::GameplayDefinitions;

use crate::breakable::{BreakableKind, BreakableObject, BreakableShard, BreakableSource};
use crate::effect_model::EffectModelScene;
use crate::geometry::AxisAlignedBounds;
use crate::material::CullMode;
use crate::model::{
    ModelLoad, ModelMesh, ModelMeshSection, ModelPlacement, ModelVertex, PlacementKind,
};

/// Maximum precomputed shard models generated per breakable source model.
const MAX_BREAKABLE_SHARDS: usize = 24;

/// Minimum triangle subdivision depth used before shard selection.
const MIN_SHARD_SUBDIVISION_DEPTH: u32 = 1;

/// Maximum triangle subdivision depth used before shard selection.
const MAX_SHARD_SUBDIVISION_DEPTH: u32 = 2;

/// Collects breakable glass and fence placements and loads their shard models.
pub(super) fn collect_breakable_objects(
    load: &mut ModelLoad,
    definitions: Option<&GameplayDefinitions>,
) {
    let glass_material = definitions
        .and_then(|definitions| definitions.material_by_name("Glass"))
        .and_then(|material| i16::try_from(material.index).ok());
    let placements = load.placements.clone();
    let mut shard_cache: HashMap<usize, Vec<BreakableShard>> = HashMap::new();
    let mut objects = Vec::new();

    for (placement_index, placement) in placements.iter().enumerate() {
        let kind = breakable_kind(&load.models, placement, glass_material);

        let Some(kind) = kind else {
            continue;
        };
        let shards = shard_cache
            .entry(placement.mesh_index)
            .or_insert_with(|| {
                load.models
                    .get(placement.mesh_index)
                    .map_or_else(Vec::new, |mesh| {
                        generate_shards(mesh, &mut load.effect_models)
                    })
            })
            .clone();

        objects.push(BreakableObject {
            placement_index,
            kind,
            source: BreakableSource {
                raw_task_index: placement.raw_task_index,
                model_instance_index: placement.model_instance_index,
                attachment_path: placement.attachment_path.clone(),
                shards,
            },
        });
    }

    load.effect_models.breakable_objects = objects;
}

/// Resolves whether one placement is breakable glass or fence geometry.
fn breakable_kind(
    models: &[ModelMesh],
    placement: &ModelPlacement,
    glass_material: Option<i16>,
) -> Option<BreakableKind> {
    if placement.kind == PlacementKind::Fence && placement.attachment_path.is_empty() {
        return Some(BreakableKind::Fence);
    }

    if placement.attachment_path.is_empty() {
        return None;
    }

    let material = glass_material?;
    let mesh = models.get(placement.mesh_index)?;

    mesh.uses_collision_material(material)
        .then_some(BreakableKind::Glass)
}

/// One valid source triangle referencing section vertex indices.
#[derive(Clone, Copy)]
struct RawShardTriangle {
    /// Source section index.
    section_index: usize,

    /// First source vertex index.
    first: u32,

    /// Second source vertex index.
    second: u32,

    /// Third source vertex index.
    third: u32,
}

/// One subdivided source triangle carrying interpolated vertices.
#[derive(Clone, Copy)]
struct ShardTriangle {
    /// Source section index.
    section_index: usize,

    /// First triangle corner vertex.
    first: ModelVertex,

    /// Second triangle corner vertex.
    second: ModelVertex,

    /// Third triangle corner vertex.
    third: ModelVertex,
}

/// Generates local-space shard effect models from one source model mesh.
fn generate_shards(mesh: &ModelMesh, effect_models: &mut EffectModelScene) -> Vec<BreakableShard> {
    let triangles = collect_shard_triangles(mesh);

    if triangles.is_empty() {
        return Vec::new();
    }

    let selected = select_triangle_indices(triangles.len());

    selected
        .into_iter()
        .enumerate()
        .filter_map(|(shard_index, triangle_index)| {
            build_shard_model(mesh, triangles[triangle_index], shard_index, effect_models)
        })
        .collect()
}

/// Collects subdivided valid render triangles from every mesh section.
fn collect_shard_triangles(mesh: &ModelMesh) -> Vec<ShardTriangle> {
    let raw = collect_raw_triangles(mesh);

    if raw.is_empty() {
        return Vec::new();
    }

    let depth = shard_subdivision_depth(raw.len());
    let mut triangles = Vec::new();

    for triangle in raw {
        let Some(section) = mesh.sections.get(triangle.section_index) else {
            continue;
        };
        let Some(first) = section.vertices.get(triangle.first as usize).copied() else {
            continue;
        };
        let Some(second) = section.vertices.get(triangle.second as usize).copied() else {
            continue;
        };
        let Some(third) = section.vertices.get(triangle.third as usize).copied() else {
            continue;
        };

        subdivide_triangle(
            ShardTriangle {
                section_index: triangle.section_index,
                first,
                second,
                third,
            },
            depth,
            &mut triangles,
        );
    }

    triangles
}

/// Collects valid render triangles with their source section indexes.
fn collect_raw_triangles(mesh: &ModelMesh) -> Vec<RawShardTriangle> {
    let mut triangles = Vec::new();

    for (section_index, section) in mesh.sections.iter().enumerate() {
        collect_raw_section_triangles(section_index, section, &mut triangles);
    }

    triangles
}

/// Appends every valid triangle of one section using its source section index.
fn collect_raw_section_triangles(
    section_index: usize,
    section: &ModelMeshSection,
    triangles: &mut Vec<RawShardTriangle>,
) {
    for triangle in section.indices.chunks_exact(3) {
        let Some([first, second, third]) = triangle.first_chunk::<3>() else {
            continue;
        };

        if [*first, *second, *third]
            .iter()
            .all(|index| (*index as usize) < section.vertices.len())
        {
            triangles.push(RawShardTriangle {
                section_index,
                first: *first,
                second: *second,
                third: *third,
            });
        }
    }
}

/// Selects a subdivision depth yielding enough small shard triangles.
fn shard_subdivision_depth(count: usize) -> u32 {
    let mut depth = MIN_SHARD_SUBDIVISION_DEPTH;

    while depth < MAX_SHARD_SUBDIVISION_DEPTH
        && count.saturating_mul(4usize.saturating_pow(depth)) < MAX_BREAKABLE_SHARDS
    {
        depth += 1;
    }

    depth
}

/// Recursively subdivides one triangle into four smaller triangles.
fn subdivide_triangle(triangle: ShardTriangle, depth: u32, out: &mut Vec<ShardTriangle>) {
    if depth == 0 {
        out.push(triangle);

        return;
    }

    let first_second = midpoint_vertex(triangle.first, triangle.second);
    let second_third = midpoint_vertex(triangle.second, triangle.third);
    let third_first = midpoint_vertex(triangle.third, triangle.first);
    let section_index = triangle.section_index;
    let children = [
        ShardTriangle {
            section_index,
            first: triangle.first,
            second: first_second,
            third: third_first,
        },
        ShardTriangle {
            section_index,
            first: first_second,
            second: triangle.second,
            third: second_third,
        },
        ShardTriangle {
            section_index,
            first: third_first,
            second: second_third,
            third: triangle.third,
        },
        ShardTriangle {
            section_index,
            first: first_second,
            second: second_third,
            third: third_first,
        },
    ];

    for child in children {
        subdivide_triangle(child, depth - 1, out);
    }
}

/// Interpolates one midpoint vertex along a triangle edge.
fn midpoint_vertex(first: ModelVertex, second: ModelVertex) -> ModelVertex {
    let mut vertex = first;
    vertex.position = midpoint_position(first.position, second.position);
    vertex.uv = midpoint_uv(first.uv, second.uv);
    vertex.secondary_uv = first
        .secondary_uv
        .zip(second.secondary_uv)
        .map(|(first_uv, second_uv)| midpoint_uv(first_uv, second_uv));

    vertex
}

/// Computes the midpoint between two vertex positions.
fn midpoint_position(first: RenderPosition, second: RenderPosition) -> RenderPosition {
    RenderPosition {
        x: (first.x + second.x) * 0.5,
        y: (first.y + second.y) * 0.5,
        z: (first.z + second.z) * 0.5,
    }
}

/// Computes the midpoint between two texture coordinates.
fn midpoint_uv(
    first: crate::texture::TextureCoordinate,
    second: crate::texture::TextureCoordinate,
) -> crate::texture::TextureCoordinate {
    crate::texture::TextureCoordinate {
        u: (first.u + second.u) * 0.5,
        v: (first.v + second.v) * 0.5,
    }
}

/// Builds and registers one centred shard effect model.
fn build_shard_model(
    mesh: &ModelMesh,
    triangle: ShardTriangle,
    shard_index: usize,
    effect_models: &mut EffectModelScene,
) -> Option<BreakableShard> {
    let source = mesh.sections.get(triangle.section_index)?;
    let vertices = vec![triangle.first, triangle.second, triangle.third];
    let centroid = centroid_of(&vertices);
    let shard = centred_shard_section(source, vertices, centroid);
    let model_name = format!("{}__shard_{shard_index:02}", mesh.model_name);
    let mut shard_mesh = ModelMesh::empty(model_name.clone());
    shard_mesh.sections = vec![shard.section];
    shard_mesh.bounds = shard.bounds;
    shard_mesh.bounding_radius = shard.bounds.map_or(0.0, |bounds| bounds.bounding_radius());
    effect_models.insert(&model_name, shard_mesh);

    Some(BreakableShard {
        model_name,
        local_offset: centroid,
    })
}

/// Rewritten shard geometry section and its local bounds.
struct CentredShardSection {
    /// Three-vertex section centred around the shard centroid.
    section: crate::model::ModelMeshSection,

    /// Local bounds enclosing the centred vertices.
    bounds: Option<AxisAlignedBounds>,
}

/// Rewrites one source section as a three-vertex shard around its centroid.
fn centred_shard_section(
    source: &crate::model::ModelMeshSection,
    mut vertices: Vec<crate::ModelVertex>,
    centroid: RenderPosition,
) -> CentredShardSection {
    for vertex in &mut vertices {
        vertex.position.x -= centroid.x;
        vertex.position.y -= centroid.y;
        vertex.position.z -= centroid.z;
    }

    let bounds = bounds_of_vertices(&vertices);
    let mut section = source.clone();
    section.vertices = vertices;
    section.indices = vec![0, 1, 2];
    section.bounds = bounds;
    section.draw_state.cull = CullMode::None;

    CentredShardSection { section, bounds }
}

/// Computes bounds enclosing a slice of model vertices.
fn bounds_of_vertices(vertices: &[crate::ModelVertex]) -> Option<AxisAlignedBounds> {
    let positions: Vec<_> = vertices.iter().map(|vertex| vertex.position).collect();

    AxisAlignedBounds::from_positions(&positions)
}

/// Selects up to the shard cap evenly across all source mesh triangles.
fn select_triangle_indices(count: usize) -> Vec<usize> {
    let selected_count = count.min(MAX_BREAKABLE_SHARDS);

    (0..selected_count)
        .map(|index| index * count / selected_count)
        .collect()
}

/// Computes the average position of one shard's three corners.
fn centroid_of(vertices: &[crate::ModelVertex]) -> RenderPosition {
    let scale = 1.0 / vertices.len().max(1) as f32;

    RenderPosition {
        x: vertices.iter().map(|vertex| vertex.position.x).sum::<f32>() * scale,
        y: vertices.iter().map(|vertex| vertex.position.y).sum::<f32>() * scale,
        z: vertices.iter().map(|vertex| vertex.position.z).sum::<f32>() * scale,
    }
}

#[cfg(test)]
mod tests {
    use igix_formats_loop::Rgba8;

    use super::*;
    use crate::geometry::SceneNormal;
    use crate::material::MaterialDrawState;
    use crate::model::{ModelMeshSection, ModelVertex};
    use crate::texture::TextureCoordinate;

    /// Builds one model vertex with the supplied position.
    fn test_vertex(x: f32, y: f32, z: f32) -> ModelVertex {
        ModelVertex {
            colour: Rgba8::opaque(255, 255, 255),
            secondary_uv: None,
            uv: TextureCoordinate::zero(),
            normal: SceneNormal {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            position: RenderPosition { x, y, z },
        }
    }

    /// Builds one textured triangle mesh for shard-generation tests.
    fn triangle_mesh() -> ModelMesh {
        let vertices = vec![
            test_vertex(1.0, 0.0, 0.0),
            test_vertex(0.0, 1.0, 0.0),
            test_vertex(0.0, 0.0, 1.0),
        ];
        let bounds = bounds_of_vertices(&vertices);
        let section = ModelMeshSection {
            draw_state: MaterialDrawState::model_section(),
            raw_header: Vec::new(),
            lightmap_page: None,
            bounds,
            indices: vec![0, 1, 2],
            vertices,
            texture_index: Some(3),
            texture_name: Some("glass".to_owned()),
            texture_slot: Some(0),
        };
        let mut mesh = ModelMesh::empty("400_15_1".to_owned());
        mesh.sections = vec![section];
        mesh.bounds = bounds;
        mesh.bounding_radius = bounds.map_or(0.0, |bounds| bounds.bounding_radius());

        mesh
    }

    /// Asserts that a shard vertex set is centred on the local origin.
    fn assert_zero_centroid(vertices: &[ModelVertex]) {
        let average = vertices.iter().map(|vertex| vertex.position).fold(
            RenderPosition::new(0.0, 0.0, 0.0),
            |sum, position| {
                RenderPosition::new(sum.x + position.x, sum.y + position.y, sum.z + position.z)
            },
        );

        assert!(average.x.abs() < 1.0e-6);
        assert!(average.y.abs() < 1.0e-6);
        assert!(average.z.abs() < 1.0e-6);
    }

    #[test]
    fn shard_generation_subdivides_and_centres_registered_effect_models() {
        let mesh = triangle_mesh();
        let mut effects = EffectModelScene::default();
        let shards = generate_shards(&mesh, &mut effects);

        assert_eq!(shards.len(), 16);
        assert!(shards[0].model_name.starts_with("400_15_1__shard_"));

        for shard in &shards {
            let shard_mesh = effects
                .mesh(&shard.model_name)
                .expect("registered shard model");

            assert_eq!(shard_mesh.sections.len(), 1);
            assert_eq!(shard_mesh.sections[0].texture_index, Some(3));
            assert_eq!(shard_mesh.sections[0].draw_state.cull, CullMode::None);
            assert_zero_centroid(&shard_mesh.sections[0].vertices);
        }
    }
}
