//! Structural counters reported by the render scene plan.

/// Counts describing the Bevy assets and entities prepared from a world scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RenderStats {
    /// Number of non-empty shared model section meshes created.
    pub model_section_mesh_count: usize,

    /// Total triangles across shared model section meshes.
    pub model_section_triangle_count: usize,

    /// Number of static model placement roots spawned.
    pub model_placement_count: usize,

    /// Number of non-empty model section entities spawned under placements.
    pub model_section_entity_count: usize,

    /// Number of model sections skipped because they carried no geometry.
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

    /// Total image assets including the white untextured fallback.
    pub texture_image_count: usize,

    /// Total material assets planned across models, terrain, sky and clouds.
    pub material_asset_count: usize,

    /// Number of non-fatal renderer warnings accumulated during planning.
    pub warning_count: usize,

    /// Number of fatal renderer errors accumulated during planning.
    pub error_count: usize,
}
