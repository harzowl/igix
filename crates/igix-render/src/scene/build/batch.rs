//! Shared vertex accumulation for static and dynamic model meshes.

use igix_core::RenderPosition;
use igix_world::{
    BlendMode, MaterialDrawState, ModelMeshSection, ModelPlacement, PlacementLightingEffect, Rgba8,
    SceneDirection, SceneNormal, TextureCoordinate,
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

    /// Authored per-object dirlight response for vertices in this batch.
    pub(super) lighting_effect: PlacementLightingEffect,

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
    pub(super) fn new(
        state: MaterialDrawState,
        lightmapped: bool,
        lighting_effect: PlacementLightingEffect,
    ) -> Self {
        Self {
            state,
            lightmapped,
            lighting_effect,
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

    /// Appends one section's transformed or model-local vertices to this builder.
    pub(super) fn append_section(
        &mut self,
        placement: &ModelPlacement,
        section: &ModelMeshSection,
        binding: &SectionBinding,
        transform_points: bool,
    ) {
        self.append_section_vertices(Some(placement), section, binding, transform_points);
    }

    /// Appends one transient effect model section in model-local coordinates.
    pub(super) fn append_transient_section(
        &mut self,
        section: &ModelMeshSection,
        binding: &SectionBinding,
    ) {
        self.append_section_vertices(None, section, binding, false);
    }

    /// Appends section vertices with an optional placement transform.
    fn append_section_vertices(
        &mut self,
        placement: Option<&ModelPlacement>,
        section: &ModelMeshSection,
        binding: &SectionBinding,
        transform_points: bool,
    ) {
        let base = u32::try_from(self.vertices.len()).unwrap_or(u32::MAX);

        for vertex in &section.vertices {
            let position = if transform_points {
                placement.map_or(vertex.position, |value| {
                    value.transform.transform_point(vertex.position)
                })
            } else {
                vertex.position
            };
            let secondary_uv =
                if binding.state.blend == BlendMode::AlphaBlend && !binding.lightmapped {
                    NO_LIGHTMAP_UV
                } else {
                    secondary_uv(vertex, binding.page_uv)
                };
            let normal = placement.map_or(vertex.normal, |value| {
                batch_normal(vertex.normal, value, transform_points)
            });
            let colour = vertex.colour;

            self.push_vertex(ModelBatchVertex::new(
                position,
                normal,
                binding.base_uv,
                vertex.uv,
                secondary_uv,
                colour,
            ));
        }

        self.indices
            .extend(section.indices.iter().map(|index| base + index));
    }
}

/// Prepared texture, state and lighting inputs for one model section.
pub(super) struct SectionBinding {
    /// Legacy draw state, with object-lightmap sections rendered unlit.
    pub(super) state: MaterialDrawState,

    /// Whether geometry samples the packed object lightmap atlas.
    pub(super) lightmapped: bool,

    /// Resolved object-lightmap page UV transform when lightmapped.
    pub(super) page_uv: Option<TextureAtlasUv>,

    /// Base-texture atlas rectangle.
    pub(super) base_uv: TextureAtlasUv,
}

impl SectionBinding {
    /// Resolves one section's render binding.
    pub(super) fn prepare(
        placement: &ModelPlacement,
        section: &ModelMeshSection,
        textures: &TextureTable,
    ) -> Option<Self> {
        section_has_geometry(section).then(|| Self::new(placement, section, textures))
    }

    /// Resolves one transient effect model section without object lightmaps.
    pub(super) fn prepare_transient(
        section: &ModelMeshSection,
        textures: &TextureTable,
    ) -> Option<Self> {
        section_has_geometry(section).then(|| Self {
            state: section.draw_state,
            lightmapped: false,
            page_uv: None,
            base_uv: textures.model_atlas_uv(section.texture_index),
        })
    }

    /// Resolves section state, atlas rectangles and lightmap page UVs.
    pub(super) fn new(
        placement: &ModelPlacement,
        section: &ModelMeshSection,
        textures: &TextureTable,
    ) -> Self {
        let mut state = section.draw_state;
        let page_uv = lightmap_page_uv(placement, section, textures);
        let lightmapped = page_uv.is_some();

        if lightmapped && state.blend != BlendMode::AlphaBlend {
            state.lighting_enabled = false;
        }

        Self {
            state,
            lightmapped,
            page_uv,
            base_uv: textures.model_atlas_uv(section.texture_index),
        }
    }
}

impl ModelBatchVertex {
    /// Builds one prepared batch vertex with packed atlas rectangle and colour.
    pub(super) fn new(
        position: RenderPosition,
        normal: SceneNormal,
        base_uv: TextureAtlasUv,
        uv: TextureCoordinate,
        secondary_uv: TextureCoordinate,
        colour: Rgba8,
    ) -> Self {
        Self {
            position,
            normal,
            rect: BatchAtlasRect {
                offset_u: base_uv.offset_u,
                offset_v: base_uv.offset_v,
                scale_u: base_uv.scale_u,
            },
            uv,
            uv_b: secondary_uv,
            colour: BatchColour::from_rgba8_alpha(colour, base_uv.scale_v),
        }
    }
}

/// Rotates a model-space normal when vertices are baked into world space.
fn batch_normal(
    normal: SceneNormal,
    placement: &ModelPlacement,
    transform_points: bool,
) -> SceneNormal {
    if !transform_points {
        return normal;
    }

    let rotated = placement
        .transform
        .rotation
        .rotate_direction(SceneDirection {
            x: normal.x,
            y: normal.y,
            z: normal.z,
        });

    SceneNormal {
        x: rotated.x,
        y: rotated.y,
        z: rotated.z,
    }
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

/// Reports whether one model section contains drawable geometry.
fn section_has_geometry(section: &ModelMeshSection) -> bool {
    !section.vertices.is_empty() && !section.indices.is_empty()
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
