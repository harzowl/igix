//! Shared vertex accumulation for static and dynamic model meshes.

use igix_core::RenderPosition;
use igix_world::{
    BlendMode, MaterialDrawState, ModelMeshSection, ModelPlacement, Rgba8, TextureCoordinate,
};

use crate::mesh::{BatchAtlasRect, BatchColour, ModelBatchVertex};
use crate::scene::build::images::{TextureAtlasUv, TextureTable};

/// Secondary UV sentinel indicating an unlightmapped sprite vertex.
const NO_LIGHTMAP_UV: TextureCoordinate = TextureCoordinate { u: -1.0, v: -1.0 };

/// Accumulating geometry and bounds for one model material batch or section.
pub(super) struct BatchBuilder {
    /// Legacy draw state with uniform lighting disabled.
    pub(super) state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    pub(super) lightmapped: bool,

    /// World-space or model-local vertices.
    pub(super) vertices: Vec<ModelBatchVertex>,

    /// Batch-local triangle indices.
    pub(super) indices: Vec<u32>,

    /// Minimum bounds corner.
    pub(super) min: RenderPosition,

    /// Maximum bounds corner.
    pub(super) max: RenderPosition,
}

impl BatchBuilder {
    /// Creates an empty builder for one material key.
    pub(super) fn new(state: MaterialDrawState, lightmapped: bool) -> Self {
        Self {
            state,
            lightmapped,
            vertices: Vec::new(),
            indices: Vec::new(),
            min: RenderPosition {
                x: f32::MAX,
                y: f32::MAX,
                z: f32::MAX,
            },
            max: RenderPosition {
                x: -f32::MAX,
                y: -f32::MAX,
                z: -f32::MAX,
            },
        }
    }

    /// Appends one vertex and expands the bounds.
    fn push_vertex(&mut self, vertex: ModelBatchVertex) {
        let point = vertex.position;

        self.min = RenderPosition {
            x: f32::min(self.min.x, point.x),
            y: f32::min(self.min.y, point.y),
            z: f32::min(self.min.z, point.z),
        };
        self.max = RenderPosition {
            x: f32::max(self.max.x, point.x),
            y: f32::max(self.max.y, point.y),
            z: f32::max(self.max.z, point.z),
        };
        self.vertices.push(vertex);
    }
}

/// Prepared texture, state and lighting inputs for one model section.
pub(super) struct SectionBinding<'a> {
    /// Legacy draw state with uniform lighting disabled.
    pub(super) state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    pub(super) lightmapped: bool,

    /// Base-texture atlas rectangle.
    pub(super) base_uv: TextureAtlasUv,

    /// Resolved object-lightmap page UV transform when lightmapped.
    pub(super) page_uv: Option<TextureAtlasUv>,

    /// Per-vertex baked colours for unbound non-lightmapped placement sections.
    pub(super) baked_colours: Option<&'a [Rgba8]>,
}

/// Advances one rolling vertex offset and returns the section's baked colour slice.
pub(super) fn section_baked_colours<'a>(
    placement: &'a ModelPlacement,
    section: &ModelMeshSection,
    vertex_offset: &mut usize,
) -> Option<Option<&'a [Rgba8]>> {
    let start = *vertex_offset;
    let end = start + section.vertices.len();

    *vertex_offset = end;

    if section.vertices.is_empty() || section.indices.is_empty() {
        return None;
    }

    Some(
        placement
            .baked_vertex_colours
            .as_ref()
            .and_then(|colours| colours.get(start..end)),
    )
}

/// Advances the rolling offset and resolves one section's render binding.
pub(super) fn prepare_section<'a>(
    placement: &'a ModelPlacement,
    section: &ModelMeshSection,
    textures: &TextureTable,
    vertex_offset: &mut usize,
) -> Option<SectionBinding<'a>> {
    let baked = section_baked_colours(placement, section, vertex_offset)?;

    Some(section_binding(placement, section, textures, baked))
}

/// Resolves section state, atlas rectangles and lightmap page UVs.
pub(super) fn section_binding<'a>(
    placement: &ModelPlacement,
    section: &ModelMeshSection,
    textures: &TextureTable,
    baked_colours: Option<&'a [Rgba8]>,
) -> SectionBinding<'a> {
    let mut state = section.draw_state;

    state.lighting_enabled = false;

    let page_uv = lightmap_page_uv(placement, section, textures);
    let lightmapped = page_uv.is_some();

    SectionBinding {
        state,
        lightmapped,
        base_uv: textures.model_atlas_uv(section.texture_index),
        page_uv,
        baked_colours: if lightmapped { None } else { baked_colours },
    }
}

/// Appends one section's transformed or model-local vertices to a builder.
pub(super) fn append_section(
    batch: &mut BatchBuilder,
    placement: &ModelPlacement,
    section: &ModelMeshSection,
    binding: &SectionBinding<'_>,
    transform_points: bool,
) {
    let base = u32::try_from(batch.vertices.len()).unwrap_or(u32::MAX);

    for (vertex_index, vertex) in section.vertices.iter().enumerate() {
        let position = if transform_points {
            placement.transform.transform_point(vertex.position)
        } else {
            vertex.position
        };
        let secondary_uv = if binding.state.blend == BlendMode::AlphaBlend && !binding.lightmapped {
            NO_LIGHTMAP_UV
        } else {
            secondary_uv(vertex, binding.page_uv)
        };
        let colour = section_colour(vertex, binding, vertex_index);

        batch.push_vertex(ModelBatchVertex {
            position,
            rect: BatchAtlasRect {
                offset_u: binding.base_uv.offset_u,
                offset_v: binding.base_uv.offset_v,
                scale_u: binding.base_uv.scale_u,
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
                alpha: binding.base_uv.scale_v,
            },
        });
    }

    batch
        .indices
        .extend(section.indices.iter().map(|index| base + index));
}

/// Resolves one section vertex's secondary lightmap-atlas UV pair.
fn secondary_uv(
    vertex: &igix_world::ModelVertex,
    page_uv: Option<TextureAtlasUv>,
) -> TextureCoordinate {
    page_uv.map_or_else(TextureCoordinate::zero, |uv| {
        let source = vertex.secondary_uv.unwrap_or_else(TextureCoordinate::zero);

        TextureCoordinate {
            u: uv.offset_u + source.u * uv.scale_u,
            v: uv.offset_v + source.v * uv.scale_v,
        }
    })
}

/// Selects the source colour for one section vertex.
fn section_colour(
    vertex: &igix_world::ModelVertex,
    binding: &SectionBinding<'_>,
    vertex_index: usize,
) -> Rgba8 {
    if binding.lightmapped {
        return vertex.colour;
    }

    binding
        .baked_colours
        .and_then(|colours| colours.get(vertex_index).copied())
        .unwrap_or(vertex.colour)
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
