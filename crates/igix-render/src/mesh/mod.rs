//! CPU mesh builders for model sections, terrain passes, sky dome and clouds.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh};
use bevy::render::render_resource::PrimitiveTopology;
use igix_core::RenderPosition;
use igix_world::{ModelMeshSection, SceneNormal, TerrainMeshGroup, TerrainPass};

mod sky;

pub(crate) use sky::sky_dome_mesh;

#[cfg(test)]
pub(crate) use sky::sky_gradient;

/// Builds one shared Bevy mesh for a single MEF material section.
#[must_use]
pub(crate) fn model_section_mesh(section: &ModelMeshSection) -> Mesh {
    let mut buffers = VertexBuffers::with_capacity(section.vertices.len());

    for vertex in &section.vertices {
        buffers.push_geometry(vertex.position, vertex.normal);
        buffers.push_uv_a(vertex.uv.u, vertex.uv.v);

        if let Some(uv) = vertex.secondary_uv {
            buffers.push_uv_b(uv.u, uv.v);
        } else {
            buffers.push_uv_b(0.0, 0.0);
        }

        let colour = vertex.colour;

        buffers.push_colour([
            f32::from(colour.red) / 255.0,
            f32::from(colour.green) / 255.0,
            f32::from(colour.blue) / 255.0,
            f32::from(colour.alpha) / 255.0,
        ]);
    }

    buffers.finish(reverse_winding(&section.indices))
}

/// Reverses triangle winding from legacy clockwise front faces to GPU counter-clockwise.
fn reverse_winding(indices: &[u32]) -> Vec<u32> {
    let mut reversed = indices.to_vec();
    let (triangles, _remainder) = reversed.as_chunks_mut::<3>();

    for triangle in triangles {
        triangle.swap(1, 2);
    }

    reversed
}

/// Builds one terrain mesh group for its base, additive or lightmap pass.
#[cfg(test)]
#[must_use]
pub(crate) fn terrain_group_mesh(group: &TerrainMeshGroup, pass: TerrainPass) -> Mesh {
    terrain_batch_mesh(&[group], pass)
}

/// Builds one terrain batch mesh from groups sharing a pass and texture.
#[must_use]
pub(crate) fn terrain_batch_mesh(groups: &[&TerrainMeshGroup], pass: TerrainPass) -> Mesh {
    let vertex_count: usize = groups.iter().map(|group| group.vertices.len()).sum();
    let index_count: usize = groups.iter().map(|group| group.indices.len()).sum();
    let mut buffers = VertexBuffers::with_capacity(vertex_count);
    let mut indices = Vec::with_capacity(index_count);

    for group in groups {
        let base = buffers.len();

        for vertex in &group.vertices {
            buffers.push_geometry(vertex.position, vertex.normal);

            if pass == TerrainPass::Lightmap {
                buffers.push_uv_a(vertex.lightmap_uv.u, vertex.lightmap_uv.v);
                buffers.push_uv_b(0.0, 0.0);
                buffers.push_colour([1.0, 1.0, 1.0, 1.0]);
            } else {
                buffers.push_uv_a(vertex.base_uv.u, vertex.base_uv.v);
                buffers.push_uv_b(vertex.secondary_uv.u, vertex.secondary_uv.v);
                buffers.push_colour([
                    f32::from(vertex.base_mask) / 255.0,
                    f32::from(vertex.secondary_mask) / 255.0,
                    1.0,
                    1.0,
                ]);
            }
        }

        indices.extend(
            group
                .indices
                .iter()
                .map(|index| *index + u32::try_from(base).unwrap_or(u32::MAX)),
        );
    }

    buffers.finish(indices)
}

/// Growable CPU vertex attribute arrays for one triangle-list mesh.
struct VertexBuffers {
    /// Vertex positions in metres.
    positions: Vec<[f32; 3]>,

    /// Normalized vertex normals.
    normals: Vec<[f32; 3]>,

    /// Primary texture UV pairs.
    uv_a: Vec<[f32; 2]>,

    /// Secondary texture UV pairs.
    uv_b: Vec<[f32; 2]>,

    /// Normalized RGBA vertex colours.
    colours: Vec<[f32; 4]>,
}

impl VertexBuffers {
    /// Allocates buffers sized for one vertex count.
    fn with_capacity(capacity: usize) -> Self {
        Self {
            positions: Vec::with_capacity(capacity),
            normals: Vec::with_capacity(capacity),
            uv_a: Vec::with_capacity(capacity),
            uv_b: Vec::with_capacity(capacity),
            colours: Vec::with_capacity(capacity),
        }
    }

    /// Returns the number of vertices appended so far.
    fn len(&self) -> usize {
        self.positions.len()
    }

    /// Appends one position and normal pair.
    fn push_geometry(&mut self, position: RenderPosition, normal: SceneNormal) {
        self.positions.push([position.x, position.y, position.z]);
        self.normals.push([normal.x, normal.y, normal.z]);
    }

    /// Appends one primary texture coordinate pair.
    fn push_uv_a(&mut self, u: f32, v: f32) {
        self.uv_a.push([u, v]);
    }

    /// Appends one secondary texture coordinate pair.
    fn push_uv_b(&mut self, u: f32, v: f32) {
        self.uv_b.push([u, v]);
    }

    /// Appends one normalized RGBA vertex colour.
    fn push_colour(&mut self, colour: [f32; 4]) {
        self.colours.push(colour);
    }

    /// Builds the triangle-list mesh with the supplied index buffer.
    fn finish(self, indices: Vec<u32>) -> Mesh {
        let mut mesh = empty_triangle_mesh();

        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv_a);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, self.uv_b);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colours);
        mesh.insert_indices(Indices::U32(indices));

        mesh
    }
}

/// Creates an empty triangle-list mesh with standard render asset usage.
pub(crate) fn empty_triangle_mesh() -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
}

/// Builds the shared clip-space quad mesh used by full-screen cloud layers.
#[must_use]
pub(crate) fn cloud_quad_mesh() -> Mesh {
    let mut mesh = empty_triangle_mesh();

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-1.0_f32, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 2, 1, 3]));

    mesh
}
