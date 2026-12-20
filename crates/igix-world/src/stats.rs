//! Structural world statistics collected from assembled world parts.

use igix_mission::MissionData;

use crate::WorldStats;
use crate::sky::SkyScene;

/// Collects measured structural counters from assembled world parts.
pub(crate) fn assemble_stats(
    mission: &MissionData,
    terrain: &crate::terrain::TerrainLoad,
    models: &crate::model::ModelLoad,
    sky: &SkyScene,
    object_lightmap_texture_count: usize,
) -> WorldStats {
    let (static_object_count, spline_segment_count, wire_count) =
        crate::static_objects::placement_kind_counts(models);

    WorldStats {
        raw_task_count: mission.raw_tasks.len(),
        building_count: mission.buildings.len(),
        rigid_object_count: mission.rigid_objects.len(),
        door_count: mission.doors.len(),
        static_object_count,
        spline_segment_count,
        wire_count,
        static_placement_count: mission.buildings.len()
            + mission.rigid_objects.len()
            + mission.doors.len(),
        human_player_count: mission.human_players.len(),
        terrain_cell_count: terrain.control_cell_count,
        terrain_leaf_count: terrain.leaf_count,
        terrain_geometry_block_count: terrain.geometry_block_count,
        terrain_triangle_count: terrain.triangle_count,
        terrain_vertex_count: terrain.vertex_count,
        terrain_group_b_vertex_count: terrain.group_b_vertex_count,
        terrain_mesh_group_count: terrain.mesh_group_count,
        terrain_mesh_triangle_count: terrain.mesh_triangle_count,
        terrain_material_count: mission.terrain.materials.len(),
        terrain_tile_map_count: mission.terrain.tile_maps.len(),
        terrain_texture_count: terrain.textures.len(),
        terrain_modifier_count: mission.texture_modifiers.len(),
        terrain_height_map_count: mission.height_maps.len(),
        terrain_lightmap_count: mission.terrain_light_maps.len(),
        lightmap_texture_count: terrain.lightmap_textures.len(),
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
