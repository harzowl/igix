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

    /// Sky and cloud material descriptors.
    pub plan: SkyPlan,

    /// Number of sky and cloud material assets planned.
    pub material_count: usize,
}

impl SkyBuildResult {
    /// Builds the sky dome mesh and projected cloud layer plans.
    pub(crate) fn build(world: &WorldScene, textures: &TextureTable) -> Self {
        let sky = &world.sky;
        let cloud_layers: Vec<CloudLayerPlan> = sky
            .cloud_layers
            .iter()
            .map(|layer| CloudLayerPlan {
                texture_index: textures.sky_index(layer.texture_index),
                scale: layer.scale,
                x_speed: layer.x_speed,
                y_speed: layer.y_speed,
                alpha: layer.alpha,
                tint: colour_uniform(layer.tint, 0.0),
            })
            .collect();
        let material_count = 1 + cloud_layers.len();
        let plan = SkyPlan {
            dome_state: sky.dome_state,
            cloud_state: sky.cloud_state,
            sky_params: cloud_sky_params(sky),
            cloud_layers,
        };

        Self {
            dome_mesh: sky_dome_mesh(sky),
            cloud_quad_mesh: cloud_quad_mesh(),
            plan,
            material_count,
        }
    }
}
