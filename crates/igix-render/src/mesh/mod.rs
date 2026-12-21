//! CPU mesh builders for model sections, terrain passes, sky dome and clouds.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, Mesh};
use bevy::render::render_resource::PrimitiveTopology;
use igix_core::RenderPosition;
use igix_world::{SceneNormal, TerrainMeshGroup, TerrainPass, TextureCoordinate};

#[cfg(test)]
use igix_world::{ModelMeshSection, ModelVertex, Rgba8};

mod sky;

pub(crate) use sky::sky_dome_mesh;

#[cfg(test)]
pub(crate) use sky::sky_gradient;

/// Builds one shared Bevy mesh for a single MEF material section.
#[cfg(test)]
#[must_use]
pub(crate) fn model_section_mesh(section: &ModelMeshSection) -> Mesh {
    model_section_group_mesh(&[section])
}

/// Builds one shared Bevy mesh from same-material MEF material sections.
#[cfg(test)]
#[must_use]
pub(crate) fn model_section_group_mesh(sections: &[&ModelMeshSection]) -> Mesh {
    let vertex_count: usize = sections.iter().map(|section| section.vertices.len()).sum();
    let index_count: usize = sections.iter().map(|section| section.indices.len()).sum();
    let mut buffers = VertexBuffers::with_capacity(vertex_count);
    let mut indices = Vec::with_capacity(index_count);

    for section in sections {
        let base = buffers.len();

        for vertex in &section.vertices {
            push_model_vertex(&mut buffers, vertex);
        }

        append_reversed_indices(&mut indices, &section.indices, base);
    }

    buffers.finish(indices)
}

/// Packed base-texture atlas rectangle stored in the batch normal attribute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BatchAtlasRect {
    /// Horizontal atlas offset in normalized texture units.
    pub(crate) offset_u: f32,

    /// Vertical atlas offset in normalized texture units.
    pub(crate) offset_v: f32,

    /// Horizontal page width in normalized texture units.
    pub(crate) scale_u: f32,
}

/// Baked batch vertex colour with packed base-atlas scale V in alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BatchColour {
    /// Red component in display space.
    pub(crate) red: f32,

    /// Green component in display space.
    pub(crate) green: f32,

    /// Blue component in display space.
    pub(crate) blue: f32,

    /// Packed base-atlas scale V.
    pub(crate) alpha: f32,
}

/// One world-space model batch vertex carrying a base-texture atlas rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ModelBatchVertex {
    /// Render-local position in metres.
    pub(crate) position: RenderPosition,

    /// Surface normal in batch space used for directional vertex lighting.
    pub(crate) normal: SceneNormal,

    /// Packed atlas rectangle encoded as offset U, offset V and scale U.
    pub(crate) rect: BatchAtlasRect,

    /// Primary texture coordinates.
    pub(crate) uv: TextureCoordinate,

    /// Secondary lightmap-atlas texture coordinates.
    pub(crate) uv_b: TextureCoordinate,

    /// RGB baked colour and packed base-atlas scale V in alpha.
    pub(crate) colour: BatchColour,
}

/// Builds one merged world-space model batch mesh from prepared vertices.
#[must_use]
pub(crate) fn model_batch_mesh(vertices: &[ModelBatchVertex], indices: &[u32]) -> Mesh {
    let mut buffers = VertexBuffers::with_capacity(vertices.len());

    for vertex in vertices {
        buffers.push_geometry(
            vertex.position,
            SceneNormal {
                x: vertex.rect.offset_u,
                y: vertex.rect.offset_v,
                z: vertex.rect.scale_u,
            },
        );
        buffers.push_uv_a(vertex.uv.u, vertex.uv.v);
        buffers.push_uv_b(vertex.uv_b.u, vertex.uv_b.v);
        buffers.push_tangent(
            RenderPosition {
                x: vertex.normal.x,
                y: vertex.normal.y,
                z: vertex.normal.z,
            },
            0.0,
        );
        buffers.push_colour(VertexColour::new(
            vertex.colour.red,
            vertex.colour.green,
            vertex.colour.blue,
            vertex.colour.alpha,
        ));
    }

    let mut reversed = Vec::with_capacity(indices.len());

    append_reversed_indices(&mut reversed, indices, 0);

    buffers.finish(reversed)
}

/// Appends legacy-clockwise indices as counter-clockwise GPU triangles with a base offset.
fn append_reversed_indices(target: &mut Vec<u32>, indices: &[u32], base: usize) {
    let (triangles, remainder) = indices.as_chunks::<3>();
    let resolve = |index: u32| u32::try_from(base).unwrap_or(u32::MAX) + index;

    for triangle in triangles {
        target.extend_from_slice(&[
            resolve(triangle[0]),
            resolve(triangle[2]),
            resolve(triangle[1]),
        ]);
    }

    for index in remainder {
        target.push(resolve(*index));
    }
}

/// Appends one model vertex into CPU attribute buffers.
#[cfg(test)]
fn push_model_vertex(buffers: &mut VertexBuffers, vertex: &ModelVertex) {
    buffers.push_geometry(vertex.position, vertex.normal);
    buffers.push_uv_a(vertex.uv.u, vertex.uv.v);

    if let Some(uv) = vertex.secondary_uv {
        buffers.push_uv_b(uv.u, uv.v);
    } else {
        buffers.push_uv_b(0.0, 0.0);
    }

    let colour = vertex.colour;

    buffers.push_colour(VertexColour::from_rgba8(colour));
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
            let coarse = vertex.coarse_position;

            buffers.push_geometry(
                vertex.position,
                SceneNormal {
                    x: coarse.x,
                    y: coarse.y,
                    z: coarse.z,
                },
            );

            if pass == TerrainPass::Lightmap {
                buffers.push_uv_a(vertex.lightmap_uv.u, vertex.lightmap_uv.v);
                buffers.push_colour(VertexColour::new(1.0, vertex.morph_displacement, 0.0, 0.0));
                buffers.push_uv_b(vertex.lightmap_uv_scale, 0.0);
            } else {
                buffers.push_uv_a(vertex.base_uv.u, vertex.base_uv.v);
                buffers.push_colour(VertexColour::new(
                    f32::from(vertex.mask_mode),
                    vertex.morph_displacement,
                    0.0,
                    0.0,
                ));
                buffers.push_uv_b(vertex.uv_scale, f32::from(vertex.uv_axis_mode));
            }

            buffers.push_tangent(vertex.morph_origin, vertex.morph_unit);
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

/// Normalized RGBA vertex colour written into the mesh colour attribute.
#[derive(Debug, Clone, Copy)]
struct VertexColour {
    /// Red channel in normalized display range.
    red: f32,

    /// Green channel in normalized display range.
    green: f32,

    /// Blue channel in normalized display range.
    blue: f32,

    /// Alpha channel in normalized display range.
    alpha: f32,
}

impl VertexColour {
    /// Packs normalized RGBA channels for one mesh vertex attribute.
    const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Converts 8-bit display-space channels into normalized float components.
    #[cfg(test)]
    fn from_rgba8(colour: Rgba8) -> Self {
        Self {
            red: normalize_channel(colour.red),
            green: normalize_channel(colour.green),
            blue: normalize_channel(colour.blue),
            alpha: normalize_channel(colour.alpha),
        }
    }
}

/// Divides an 8-bit display channel by the full channel range for mesh upload.
#[cfg(test)]
fn normalize_channel(value: u8) -> f32 {
    f32::from(value) / 255.0
}

/// Tangent-channel payload encoding a model normal or terrain morph origin.
#[derive(Debug, Clone, Copy)]
struct TangentSlot {
    /// Position payload written into the tangent X, Y and Z components.
    origin: RenderPosition,

    /// Fourth tangent component holding terrain morph scale or zero for normals.
    morph_unit: f32,
}

/// Growable CPU vertex attribute arrays for one triangle-list mesh.
struct VertexBuffers {
    /// Vertex positions in metres.
    positions: Vec<RenderPosition>,

    /// Normalized vertex normals.
    normals: Vec<SceneNormal>,

    /// Primary texture UV pairs.
    uv_a: Vec<TextureCoordinate>,

    /// Secondary texture UV or morph-parameter pairs.
    uv_b: Vec<TextureCoordinate>,

    /// Terrain morph origins or model surface normals stored in the tangent slot.
    tangents: Vec<TangentSlot>,

    /// Normalized RGBA vertex colours or terrain mask mode codes.
    colours: Vec<VertexColour>,
}

impl VertexBuffers {
    /// Allocates buffers sized for one vertex count.
    fn with_capacity(capacity: usize) -> Self {
        Self {
            positions: Vec::with_capacity(capacity),
            normals: Vec::with_capacity(capacity),
            uv_a: Vec::with_capacity(capacity),
            uv_b: Vec::with_capacity(capacity),
            tangents: Vec::new(),
            colours: Vec::with_capacity(capacity),
        }
    }

    /// Returns the number of vertices appended so far.
    fn len(&self) -> usize {
        self.positions.len()
    }

    /// Appends one position and normal pair.
    fn push_geometry(&mut self, position: RenderPosition, normal: SceneNormal) {
        self.positions.push(position);
        self.normals.push(normal);
    }

    /// Appends one primary texture coordinate pair.
    fn push_uv_a(&mut self, u: f32, v: f32) {
        self.uv_a.push(TextureCoordinate { u, v });
    }

    /// Appends one secondary texture coordinate pair.
    fn push_uv_b(&mut self, u: f32, v: f32) {
        self.uv_b.push(TextureCoordinate { u, v });
    }

    /// Appends one terrain morph origin and cell scale tangent-slot value.
    fn push_tangent(&mut self, origin: RenderPosition, morph_unit: f32) {
        self.tangents.push(TangentSlot { origin, morph_unit });
    }

    /// Appends one normalized RGBA vertex colour.
    fn push_colour(&mut self, colour: VertexColour) {
        self.colours.push(colour);
    }

    /// Builds the triangle-list mesh with the supplied index buffer.
    fn finish(self, indices: Vec<u32>) -> Mesh {
        let mut mesh = empty_triangle_mesh();
        let has_tangents = self.tangents.len() == self.positions.len();
        let positions: Vec<[f32; 3]> = self
            .positions
            .iter()
            .map(|position| [position.x, position.y, position.z])
            .collect();
        let normals: Vec<[f32; 3]> = self
            .normals
            .iter()
            .map(|normal| [normal.x, normal.y, normal.z])
            .collect();
        let uv_a: Vec<[f32; 2]> = self.uv_a.iter().map(|uv| [uv.u, uv.v]).collect();
        let uv_b: Vec<[f32; 2]> = self.uv_b.iter().map(|uv| [uv.u, uv.v]).collect();
        let colours: Vec<[f32; 4]> = self
            .colours
            .iter()
            .map(|colour| [colour.red, colour.green, colour.blue, colour.alpha])
            .collect();

        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv_a);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv_b);

        if has_tangents {
            let tangents: Vec<[f32; 4]> = self
                .tangents
                .iter()
                .map(|tangent| {
                    [
                        tangent.origin.x,
                        tangent.origin.y,
                        tangent.origin.z,
                        tangent.morph_unit,
                    ]
                })
                .collect();

            mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
        }

        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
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
