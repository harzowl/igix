//! Shared lighting and fog uniform builders fed by the static world scene.

use bevy::math::Vec4;
use igix_world::{AlphaTest, MaterialDrawState, WorldScene};

use crate::camera::CameraSnapshot;
use crate::fog::terrain_fog_rate;
use crate::material::model::ModelUniform;
use crate::material::sky::colour_uniform;
use crate::material::terrain::TerrainUniform;
use crate::scene::scene_colour_rgb;

/// Shared lighting constants copied from mission-start world state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ModelLighting {
    /// Object category ambient RGB.
    pub ambient: Vec4,

    /// Engine light direction XYZ and object-lighting enable in W.
    pub light_direction: Vec4,

    /// Front diffuse RGB.
    pub light_front: Vec4,

    /// Back diffuse RGB.
    pub light_back: Vec4,

    /// Object category fog RGB.
    pub fog_colour: Vec4,

    /// Exponential per-metre object fog rate from category one density.
    pub fog_rate: f32,
}

impl ModelLighting {
    /// Extracts object category one lighting from the assembled world scene.
    pub(crate) fn from_world(world: &WorldScene) -> Self {
        let lighting = &world.lighting;
        let light = &lighting.dirlight;
        let direction = light.direction;
        let enable = if light.has_task && light.affects_objects {
            1.0
        } else {
            0.0
        };

        Self {
            ambient: scene_colour_rgb(lighting.object_category_one.ambient_colour),
            light_direction: Vec4::new(direction.x, direction.y, direction.z, enable),
            light_front: scene_colour_rgb(light.front_colour),
            light_back: scene_colour_rgb(light.back_colour),
            fog_colour: scene_colour_rgb(lighting.object_category_one.fog_colour),
            fog_rate: terrain_fog_rate(lighting.object_category_one.fog_density),
        }
    }

    /// Builds one model section uniform from its static draw state.
    pub(crate) fn model_uniform(&self, state: &MaterialDrawState) -> ModelUniform {
        let lighting_enabled = state.lighting_enabled;
        let ambient = if lighting_enabled {
            self.ambient
        } else {
            Vec4::new(1.0, 1.0, 1.0, 0.0)
        };
        let mut direction = self.light_direction;

        if !lighting_enabled {
            direction.w = 0.0;
        }

        let (alpha_threshold, alpha_enabled) = match state.alpha_test {
            AlphaTest::Disabled => (0.0, 0.0),
            AlphaTest::Greater { threshold } => (f32::from(threshold) / 255.0, 1.0),
        };
        let fog_enabled = if state.fog_enabled && self.fog_rate > 0.0 {
            1.0
        } else {
            0.0
        };

        ModelUniform {
            ambient,
            light_direction: direction,
            light_front: self.light_front,
            light_back: self.light_back,
            fog_colour: self.fog_colour,
            fog: Vec4::new(self.fog_rate, fog_enabled, 0.0, 0.0),
            alpha: Vec4::new(
                alpha_threshold,
                alpha_enabled,
                if state.two_stage_texture { 1.0 } else { 0.0 },
                0.0,
            ),
            lightmap: Vec4::ZERO,
        }
    }
}

/// Terrain category fog constants shared by all terrain surface materials.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TerrainFog {
    /// Display-space terrain fog colour in RGB.
    pub colour: Vec4,

    /// Exponential per-metre fog rate.
    pub rate: f32,
}

impl TerrainFog {
    /// Extracts terrain fog colour and density scaling from the world scene.
    pub(crate) fn from_world(world: &WorldScene) -> Self {
        let terrain = &world.lighting.terrain;

        Self {
            colour: colour_uniform(terrain.fog_colour, 0.0),
            rate: terrain_fog_rate(terrain.fog_density),
        }
    }

    /// Builds the initial terrain uniform for the spawn camera pose.
    pub(crate) fn uniform(&self, camera: &CameraSnapshot) -> TerrainUniform {
        let colour = igix_world::SceneColor::new(self.colour.x, self.colour.y, self.colour.z);

        TerrainUniform::new(camera.position, camera.forward, colour, self.rate)
    }
}
