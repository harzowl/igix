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
        world_core: world_core_stats(
            mission,
            textures,
            &placement_counts,
            object_lightmap_texture_count,
        ),
        world_static: crate::scene::WorldStatic {
            static_object_count: placement_counts.static_objects,
            static_placement_count: mission.world_state.buildings.len()
                + mission.world_state.rigid_objects.len()
                + mission.world_state.doors.len(),
        },
        world_terrain: world_terrain_stats(mission, terrain, textures),
        terrain_summary: crate::scene::WorldTerrainSummary {
            terrain_height_map_count: mission.environment_state.height_maps.len(),
            terrain_lightmap_count: mission.environment_state.terrain_light_maps.len(),
        },
        world_sky: crate::scene::WorldSky {
            sky_layer_count: sky.dome_environment.cloud_layers.len(),
            sky_texture_count: sky.dome_environment.textures.len(),
        },
        world_loaded: crate::scene::WorldLoaded {
            loaded_model_count: models.models.len(),
            loaded_texture_count: models.textures.len(),
            loaded_mesh_section_count: models.section_count,
        },
    }
}

/// Builds core task, placement and lightmap counters from mission loads.
fn world_core_stats(
    mission: &MissionData,
    textures: &TerrainTextures,
    placement_counts: &crate::static_objects::PlacementKindCounts,
    object_lightmap_texture_count: usize,
) -> crate::scene::WorldCore {
    crate::scene::WorldCore {
        raw_task_count: mission.world_state.raw_tasks.len(),
        building_count: mission.world_state.buildings.len(),
        rigid_object_count: mission.world_state.rigid_objects.len(),
        door_count: mission.world_state.doors.len(),
        spline_segment_count: placement_counts.spline_segments,
        wire_count: placement_counts.wires,
        human_player_count: mission.world_state.human_players.len(),
        lightmap_texture_count: textures.lightmaps.len(),
        object_lightmap_texture_count,
        warning_count: 0,
        error_count: 0,
    }
}

/// Builds terrain geometry, material and texture counters from terrain loads.
fn world_terrain_stats(
    mission: &MissionData,
    terrain: &TerrainLoadStats,
    textures: &TerrainTextures,
) -> crate::scene::WorldTerrain {
    crate::scene::WorldTerrain {
        terrain_cell_count: terrain.control_cells,
        terrain_leaf_count: terrain.leaves,
        terrain_geometry_block_count: terrain.geometry_blocks,
        terrain_triangle_count: terrain.triangles,
        terrain_vertex_count: terrain.vertices,
        terrain_group_b_vertex_count: terrain.group_b_vertices,
        terrain_mesh_group_count: terrain.mesh_groups,
        terrain_mesh_triangle_count: terrain.mesh_triangles,
        terrain_material_count: mission.world_state.terrain.materials.len(),
        terrain_tile_map_count: mission.world_state.terrain.tile_maps.len(),
        terrain_texture_count: textures.atlas.len(),
        terrain_modifier_count: mission.environment_state.texture_modifiers.len(),
    }
}
