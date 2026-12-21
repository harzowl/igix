//! Structural world statistics collected from assembled world parts.

use igix_mission::MissionData;

use crate::WorldStats;
use crate::sky::SkyScene;
use crate::terrain::{TerrainLoadStats, TerrainTextures};

/// Collects measured structural counters from assembled world parts.
pub(crate) fn assemble_stats(
    mission: &MissionData,
    terrain: &TerrainLoadStats,
    textures: &TerrainTextures,
    models: &crate::model::ModelLoad,
    sky: &SkyScene,
    object_lightmap_texture_count: usize,
) -> WorldStats {
    let placement_counts = crate::static_objects::PlacementKindCounts::from_model_load(models);

    WorldStats {
        raw_task_count: mission.raw_tasks.len(),
        building_count: mission.buildings.len(),
        rigid_object_count: mission.rigid_objects.len(),
        door_count: mission.doors.len(),
        static_object_count: placement_counts.static_objects,
        spline_segment_count: placement_counts.spline_segments,
        wire_count: placement_counts.wires,
        static_placement_count: mission.buildings.len()
            + mission.rigid_objects.len()
            + mission.doors.len(),
        human_player_count: mission.human_players.len(),
        terrain_cell_count: terrain.control_cells,
        terrain_leaf_count: terrain.leaves,
        terrain_geometry_block_count: terrain.geometry_blocks,
        terrain_triangle_count: terrain.triangles,
        terrain_vertex_count: terrain.vertices,
        terrain_group_b_vertex_count: terrain.group_b_vertices,
        terrain_mesh_group_count: terrain.mesh_groups,
        terrain_mesh_triangle_count: terrain.mesh_triangles,
        terrain_material_count: mission.terrain.materials.len(),
        terrain_tile_map_count: mission.terrain.tile_maps.len(),
        terrain_texture_count: textures.atlas.len(),
        terrain_modifier_count: mission.texture_modifiers.len(),
        terrain_height_map_count: mission.height_maps.len(),
        terrain_lightmap_count: mission.terrain_light_maps.len(),
        lightmap_texture_count: textures.lightmaps.len(),
        sky_layer_count: sky.cloud_layers.len(),
        sky_texture_count: sky.textures.len(),
        object_lightmap_texture_count,
        loaded_model_count: models.models.len(),
        loaded_texture_count: models.textures.len(),
        loaded_mesh_section_count: models.section_count,
        warning_count: 0,
        error_count: 0,
    }
}
