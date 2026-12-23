//! Sky dome and cloud layer mesh planning.

use bevy::mesh::Mesh;
use igix_world::WorldScene;

use crate::material::{cloud_sky_params, colour_uniform};
use crate::mesh::{cloud_quad_mesh, sky_dome_mesh};
use crate::scene::build::images::TextureTable;
use crate::scene::data::{CloudLayerPlan, SkyPlan};

/// Outputs from building sky dome and cloud layer plans.
pub(crate) struct SkyBuildResult {
    /// Unlit vertex-coloured sky dome mesh.
    pub dome_mesh: Mesh,

    /// Full-screen clip-space cloud layer mesh.
    pub cloud_quad_mesh: Mesh,

    /// Number of sky and cloud material assets planned.
    pub material_count: usize,

    /// Sky and cloud material descriptors.
    pub plan: SkyPlan,
}

impl SkyBuildResult {
    /// Builds the sky dome mesh and projected cloud layer plans.
    pub(crate) fn build(world: &WorldScene, textures: &TextureTable) -> Self {
        let sky = &world.presentation.sky;
        let cloud_layers: Vec<CloudLayerPlan> = sky
            .dome_environment
            .cloud_layers
            .iter()
            .map(|layer| CloudLayerPlan {
                texture_index: textures.sky_index(layer.texture_index),
                tint: colour_uniform(layer.tint, 0.0),
                motion: igix_mission::environment::CloudLayerMotionFields {
                    scale: layer.motion.scale,
                    x_speed: layer.motion.x_speed,
                    y_speed: layer.motion.y_speed,
                    alpha: layer.motion.alpha,
                },
            })
            .collect();
        let material_count = 1 + cloud_layers.len();
        let plan = SkyPlan {
            dome_state: sky.dome_state,
            cloud_state: sky.cloud_state,
            sky_params: cloud_sky_params(sky, world.presentation.mipmap.standard_lod_bias),
            cloud_layers,
        };

        Self {
            dome_mesh: sky_dome_mesh(sky),
            cloud_quad_mesh: cloud_quad_mesh(),
            material_count,
            plan,
        }
    }
}
