//! Structural counters reported by the render scene plan.

/// Counts describing the Bevy assets and entities prepared from a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RenderStats {
    /// Number of merged world-space model batch meshes created.
    pub model_section_mesh_count: usize,

    /// Total triangles across merged world-space model batches.
    pub model_section_triangle_count: usize,

    /// Number of source static model placements represented in batches.
    pub model_placement_count: usize,

    /// Number of placements rendered through separate runtime entities.
    pub dynamic_placement_count: usize,

    /// Number of merged model batch entities spawned.
    pub model_section_entity_count: usize,

    /// Number of empty source model sections skipped across unique models.
    pub skipped_empty_section_count: usize,

    /// Number of terrain draw entities across all passes.
    pub terrain_draw_count: usize,

    /// Number of opaque terrain base draw entities.
    pub terrain_base_draw_count: usize,

    /// Number of additive terrain secondary draw entities.
    pub terrain_additive_draw_count: usize,

    /// Number of multiplicative terrain lightmap draw entities.
    pub terrain_lightmap_draw_count: usize,

    /// Total triangles across terrain base and additive groups.
    pub terrain_draw_triangle_count: usize,

    /// Number of decoded terrain atlas textures uploaded.
    pub terrain_texture_count: usize,

    /// Number of decoded lightmap chunk textures uploaded.
    pub lightmap_texture_count: usize,

    /// Number of decoded sky cloud textures uploaded.
    pub sky_texture_count: usize,

    /// Number of projected cloud layer entities planned.
    pub sky_cloud_layer_count: usize,

    /// Total image assets including the white fallback and packed lightmap atlas.
    pub texture_image_count: usize,

    /// Total material assets planned across models, terrain, sky and clouds.
    pub material_asset_count: usize,

    /// Number of selectable presentation objects with model variants.
    pub presentation_object_count: usize,

    /// Number of selectable object variant batch entities planned.
    pub presentation_variant_count: usize,

    /// Number of non-fatal renderer warnings accumulated during planning.
    pub warning_count: usize,

    /// Number of fatal renderer errors accumulated during planning.
    pub error_count: usize,
}
