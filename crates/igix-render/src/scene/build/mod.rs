//! Scene planning pipeline turning a static world into CPU render assets.

mod batch;
mod dynamic;
mod images;
mod models;
mod sky;
mod terrain;
mod viewmodel;

pub(crate) use terrain::TerrainBuildResult;

use igix_world::WorldScene;

use crate::camera::{CameraSnapshot, PlayerSpawnCameraExt};
use crate::image::{texture_to_image, texture_to_image_with_max_mip_levels};
use crate::material::{ModelLighting, TerrainFog};
use crate::scene::RenderSceneData;
use crate::scene::data::HudSpriteImages;
use crate::scene::data::{
    ModelPlacementPlans, SceneAssets, ScenePlan, TerrainRuntimePlan, TerrainTextureOffsets,
};
use crate::scene::stats::RenderStats;

use images::TextureTable;

impl RenderSceneData {
    /// Builds all CPU assets, draw plans and structural stats for one world.
    pub(crate) fn assemble_scene(world: &WorldScene) -> Self {
        let textures = TextureTable::build(world);
        let spawn_transform = world.geometry.spawn.camera_transform();
        let spawn_camera = CameraSnapshot::from_transform(&spawn_transform, 1.0);
        let model_lighting = ModelLighting::from_world(world);
        let terrain_fog = TerrainFog::from_world(world);
        let models = models::ModelBuildResult::build(world, &textures);
        let terrain = terrain::TerrainBuildResult::build(world, &textures);
        let sky = sky::SkyBuildResult::build(world, &textures);
        let stats = build_stats(world, &textures, &models, &terrain, &sky);
        let terrain_runtime = build_terrain_runtime(world, &textures);
        let hud_sprites = build_hud_sprites(world);
        let cursor_image = world
            .presentation
            .cursor
            .sprite
            .as_ref()
            .map(|texture| texture_to_image_with_max_mip_levels(texture, 1));
        let camera_battery_image = world
            .presentation
            .hud
            .camera_battery
            .as_ref()
            .map(|texture| texture_to_image_with_max_mip_levels(texture, 1));
        let overlay_font = world.presentation.hud.camera_overlay_font.clone();
        let effect_art = textures.effect_art();
        let plan = ScenePlan {
            model_batches: models.build_summary.batches,
            model_atlas_index: textures.model_atlas_index(),
            object_lightmap_atlas_index: textures.object_lightmap_atlas_index(),
            terrain_draws: terrain.draws,
            model_placements: ModelPlacementPlans {
                dynamic_placements: models.build_summary.model_placements.dynamic_placements,
                presentation_objects: models.build_summary.model_placements.presentation_objects,
                breakable_objects: models.build_summary.model_placements.breakable_objects,
                effect_models: models.build_summary.model_placements.effect_models,
            },
            model_lighting,
            terrain_fog,
            sky: sky.plan,
            dynamics: world.presentation.dynamics.clone(),
            view_model: models.view_model,
            effect_art,
        };
        let assets = SceneAssets {
            images: textures.into_images(),
            model_meshes: models.build_summary.meshes,
            terrain_meshes: terrain.meshes,
            sky_dome_mesh: sky.dome_mesh,
            cloud_quad_mesh: sky.cloud_quad_mesh,
        };

        Self {
            stats,
            clear_colour: world.presentation.sky.clear_colour,
            spawn_transform,
            assets: Some(assets),
            hud_sprites,
            cursor_image,
            camera_battery_image,
            overlay_font,
            spawn_camera,
            plan,
            terrain_runtime,
        }
    }
}

/// Converts decoded retail status-screen sprites into CPU images.
fn build_hud_sprites(world: &WorldScene) -> Option<HudSpriteImages> {
    let background = world.presentation.hud.powerbar_background.as_ref()?;
    let fill = world.presentation.hud.powerbar.as_ref()?;
    let icons = world
        .presentation
        .hud
        .status_sprites
        .iter()
        .map(|texture| crate::scene::data::HudIconImage {
            name: texture.name.clone(),
            image: texture_to_image_with_max_mip_levels(texture, 1),
        })
        .collect();

    Some(HudSpriteImages {
        background: texture_to_image(background),
        fill: texture_to_image(fill),
        crosshair: world
            .presentation
            .hud
            .weapon_crosshair
            .as_ref()
            .map(texture_to_image),
        icons,
    })
}

/// Builds structural scene counters for diagnostics and tests.
fn build_stats(
    world: &WorldScene,
    textures: &TextureTable,
    models: &models::ModelBuildResult,
    terrain: &terrain::TerrainBuildResult,
    sky: &sky::SkyBuildResult,
) -> RenderStats {
    RenderStats {
        render_model: crate::scene::stats::RenderModel {
            model_section_mesh_count: models.build_summary.mesh_count,
            model_section_triangle_count: models.build_summary.triangle_count,
            model_placement_count: models.build_summary.placement_count,
            model_section_entity_count: models.build_summary.entity_count,
        },
        render_core: crate::scene::stats::RenderCore {
            dynamic_placement_count: models
                .build_summary
                .model_placements
                .dynamic_placements
                .len(),
            skipped_empty_section_count: models.build_summary.skipped_count,
            lightmap_texture_count: world.geometry.lightmap_textures.len(),
            texture_image_count: textures.len(),
            material_asset_count: models.build_summary.material_count
                + terrain.material_count
                + sky.material_count,
            warning_count: 0,
            error_count: 0,
        },
        render_terrain: crate::scene::stats::RenderTerrain {
            terrain_draw_count: terrain.draw_count,
            terrain_base_draw_count: terrain.base_count,
            terrain_additive_draw_count: terrain.additive_count,
            terrain_lightmap_draw_count: terrain.lightmap_count,
            terrain_draw_triangle_count: terrain.triangle_count,
            terrain_texture_count: world.geometry.terrain_textures.len(),
        },
        render_sky: crate::scene::stats::RenderSky {
            sky_texture_count: world.presentation.sky.dome_environment.textures.len(),
            sky_cloud_layer_count: sky.plan.cloud_layers.len(),
        },
        render_presentation: crate::scene::stats::RenderPresentation {
            presentation_object_count: models.build_summary.presentation_object_count,
            presentation_variant_count: models.build_summary.presentation_variant_count,
        },
    }
}

/// Builds retained terrain runtime metadata and global texture offsets.
fn build_terrain_runtime(world: &WorldScene, textures: &TextureTable) -> TerrainRuntimePlan {
    TerrainRuntimePlan {
        source: world.geometry.terrain_source.clone(),
        offsets: TerrainTextureOffsets {
            terrain_base: textures.terrain_base(),
            lightmap_base: textures.lightmap_base(),
        },
        pass_states: world.geometry.terrain.lighting.pass_states,
    }
}
