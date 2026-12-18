//! Merged static model batches with baked vertex lighting and atlas UVs.

use bevy::math::Vec3;
use bevy::mesh::Mesh;
use igix_world::{
    MaterialDrawState, ModelMeshSection, ModelPlacement, Rgba8, TextureCoordinate, WorldScene,
};

use crate::mesh::{BatchAtlasRect, BatchColour, ModelBatchVertex, model_batch_mesh};
use crate::scene::build::images::{TextureAtlasUv, TextureTable};
use crate::scene::data::ModelBatchPlan;

/// Outputs from building merged static model batches.
pub(crate) struct ModelBuildResult {
    /// Merged world-space model batch meshes.
    pub meshes: Vec<Mesh>,

    /// Material and culling plans for each model batch.
    pub batches: Vec<ModelBatchPlan>,

    /// Number of merged model batch meshes created.
    pub mesh_count: usize,

    /// Total triangles across merged model batches.
    pub triangle_count: usize,

    /// Number of source placements represented in the batches.
    pub placement_count: usize,

    /// Number of model batch entities planned.
    pub entity_count: usize,

    /// Number of empty source sections skipped across unique models.
    pub skipped_count: usize,

    /// Number of shared model materials planned.
    pub material_count: usize,
}

/// Accumulating geometry and bounds for one model material batch.
struct BatchBuilder {
    /// Legacy draw state with uniform lighting disabled.
    state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    lightmapped: bool,

    /// World-space vertices in placement order.
    vertices: Vec<ModelBatchVertex>,

    /// Batch-local triangle indices.
    indices: Vec<u32>,

    /// Minimum world-space bounds corner.
    min: [f32; 3],

    /// Maximum world-space bounds corner.
    max: [f32; 3],
}

impl BatchBuilder {
    /// Creates an empty batch for one material key.
    fn new(state: MaterialDrawState, lightmapped: bool) -> Self {
        Self {
            state,
            lightmapped,
            vertices: Vec::new(),
            indices: Vec::new(),
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
        }
    }

    /// Appends one transformed vertex and expands the batch bounds.
    fn push_vertex(&mut self, vertex: ModelBatchVertex) {
        let position = vertex.position;

        self.min[0] = self.min[0].min(position.x);
        self.min[1] = self.min[1].min(position.y);
        self.min[2] = self.min[2].min(position.z);
        self.max[0] = self.max[0].max(position.x);
        self.max[1] = self.max[1].max(position.y);
        self.max[2] = self.max[2].max(position.z);
        self.vertices.push(vertex);
    }
}

/// Builds merged world-space model meshes and material batch plans.
pub(crate) fn build_models(world: &WorldScene, textures: &TextureTable) -> ModelBuildResult {
    let mut builders: Vec<BatchBuilder> = Vec::new();
    let triangle_count = collect_batches(world, textures, &mut builders);
    let mut result = ModelBuildResult {
        meshes: Vec::with_capacity(builders.len()),
        batches: Vec::with_capacity(builders.len()),
        mesh_count: 0,
        triangle_count,
        placement_count: world.placements.len(),
        entity_count: 0,
        skipped_count: count_empty_sections(world),
        material_count: 0,
    };

    finish_batches(builders, &mut result);
    result.entity_count = result.mesh_count;
    result.material_count = result.mesh_count;

    result
}

/// Accumulates all placement sections into shared material batch builders.
fn collect_batches(
    world: &WorldScene,
    textures: &TextureTable,
    builders: &mut Vec<BatchBuilder>,
) -> usize {
    let mut triangle_count = 0;

    for placement in &world.placements {
        let Some(model) = world.models.get(placement.mesh_index) else {
            continue;
        };

        let mut vertex_offset = 0_usize;

        for section in &model.sections {
            let section_start = vertex_offset;
            let section_end = section_start + section.vertices.len();

            vertex_offset = section_end;

            if section.vertices.is_empty() || section.indices.is_empty() {
                continue;
            }

            let base_uv = textures.model_atlas_uv(section.texture_index);
            let mut state = section.draw_state;

            state.lighting_enabled = false;

            let page_uv = lightmap_page_uv(placement, section, textures);
            let lightmapped = page_uv.is_some();
            let baked_colours = placement
                .baked_vertex_colours
                .as_ref()
                .and_then(|colours| colours.get(section_start..section_end));
            let batch_index = find_or_create_builder(builders, state, lightmapped);

            append_section(
                &mut builders[batch_index],
                placement,
                section,
                base_uv,
                page_uv,
                lightmapped,
                baked_colours,
            );
            triangle_count += section.indices.len() / 3;
        }
    }

    triangle_count
}

/// Finds a matching batch builder or appends a new one.
fn find_or_create_builder(
    builders: &mut Vec<BatchBuilder>,
    state: MaterialDrawState,
    lightmapped: bool,
) -> usize {
    if let Some(index) = builders
        .iter()
        .position(|batch| batch.state == state && batch.lightmapped == lightmapped)
    {
        return index;
    }

    builders.push(BatchBuilder::new(state, lightmapped));

    builders.len() - 1
}

/// Converts builders into meshes, batch plans and culling bounds.
fn finish_batches(builders: Vec<BatchBuilder>, result: &mut ModelBuildResult) {
    for builder in builders {
        let mesh_index = result.meshes.len();
        let (cull_center, cull_radius) = cull_bounds(builder.min, builder.max);

        result
            .meshes
            .push(model_batch_mesh(&builder.vertices, &builder.indices));
        result.batches.push(ModelBatchPlan {
            mesh_index,
            state: builder.state,
            lightmapped: builder.lightmapped,
            cull_center,
            cull_radius,
        });
        result.mesh_count += 1;
    }
}

/// Computes bounding-sphere centre and radius from min and max corners.
fn cull_bounds(min: [f32; 3], max: [f32; 3]) -> (Vec3, f32) {
    let center = Vec3::new(
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    );
    let radius = Vec3::new(
        (max[0] - min[0]) * 0.5,
        (max[1] - min[1]) * 0.5,
        (max[2] - min[2]) * 0.5,
    )
    .length();

    (center, radius)
}

/// Counts empty sections across unique world models.
fn count_empty_sections(world: &WorldScene) -> usize {
    world
        .models
        .iter()
        .flat_map(|model| model.sections.iter())
        .filter(|section| section.vertices.is_empty() || section.indices.is_empty())
        .count()
}

/// Resolves one section's page UV transform into the packed lightmap atlas.
fn lightmap_page_uv(
    placement: &ModelPlacement,
    section: &ModelMeshSection,
    textures: &TextureTable,
) -> Option<TextureAtlasUv> {
    let page = section.lightmap_page?;
    let binding = placement.lightmap.as_ref()?;
    let page_index = *binding.page_texture_indices.get(usize::from(page))?;

    textures.object_lightmap_uv(page_index)
}

/// Transforms and appends one section into a merged model batch.
fn append_section(
    batch: &mut BatchBuilder,
    placement: &ModelPlacement,
    section: &ModelMeshSection,
    base_uv: TextureAtlasUv,
    page_uv: Option<TextureAtlasUv>,
    lightmapped: bool,
    baked_colours: Option<&[Rgba8]>,
) {
    let base = u32::try_from(batch.vertices.len()).unwrap_or(u32::MAX);

    for (vertex_index, vertex) in section.vertices.iter().enumerate() {
        let position = placement.transform.transform_point(vertex.position);
        let secondary_uv = page_uv.map_or_else(TextureCoordinate::zero, |uv| {
            let source = vertex.secondary_uv.unwrap_or_else(TextureCoordinate::zero);

            TextureCoordinate {
                u: uv.offset_u + source.u * uv.scale_u,
                v: uv.offset_v + source.v * uv.scale_v,
            }
        });
        let colour = if lightmapped {
            vertex.colour
        } else {
            baked_colours
                .and_then(|colours| colours.get(vertex_index).copied())
                .unwrap_or(vertex.colour)
        };

        batch.push_vertex(ModelBatchVertex {
            position,
            rect: BatchAtlasRect {
                offset_u: base_uv.offset_u,
                offset_v: base_uv.offset_v,
                scale_u: base_uv.scale_u,
            },
            uv: TextureCoordinate {
                u: vertex.uv.u,
                v: vertex.uv.v,
            },
            uv_b: secondary_uv,
            colour: BatchColour {
                red: f32::from(colour.red) / 255.0,
                green: f32::from(colour.green) / 255.0,
                blue: f32::from(colour.blue) / 255.0,
                alpha: base_uv.scale_v,
            },
        });
    }

    batch
        .indices
        .extend(section.indices.iter().map(|index| base + index));
}
