//! Shared lighting and fog uniform builders fed by the static world scene.

use bevy::math::Vec4;
use igix_world::{AlphaTest, MaterialDrawState, PlacementLightingEffect, WorldScene};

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

    /// Authored standard mipmap LOD bias applied in model shaders.
    pub mip_bias: f32,
}

impl ModelLighting {
    /// Extracts object category one lighting from the assembled world scene.
    pub(crate) fn from_world(world: &WorldScene) -> Self {
        let lighting = &world.presentation.lighting;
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
            fog_colour: colour_uniform(lighting.object_category_one.fog_colour, 0.0),
            fog_rate: terrain_fog_rate(lighting.object_category_one.fog_density),
            mip_bias: world.presentation.mipmap.standard_lod_bias,
        }
    }

    /// Applies one placement's authored dirlight ambient and angular response.
    pub(crate) fn with_object_effect(mut self, effect: PlacementLightingEffect) -> Self {
        let ambient = effect.ambient.clamped();
        let angular = effect.angular.clamped();

        self.ambient = scale_rgb(self.ambient, ambient);
        self.light_front = scale_rgb(self.light_front, angular);
        self.light_back = scale_rgb(self.light_back, angular);

        self
    }

    /// Builds one model section uniform from its static draw state.
    pub(crate) fn model_uniform(&self, state: &MaterialDrawState) -> ModelUniform {
        let lighting_enabled = state.lighting_enabled;
        let ambient = if lighting_enabled {
            self.ambient
        } else {
            crate::vectors::vec4_rgb(1.0, 1.0, 1.0)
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
            fog: crate::vectors::vec4_xy(self.fog_rate, fog_enabled),
            alpha: crate::vectors::vec4_xyz(
                alpha_threshold,
                alpha_enabled,
                if state.two_stage_texture { 1.0 } else { 0.0 },
            ),
            lightmap: crate::vectors::vec4_xyz(0.0, 0.0, self.mip_bias),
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

    /// Authored standard mipmap LOD bias applied in terrain shaders.
    pub mip_bias: f32,
}

impl TerrainFog {
    /// Extracts terrain fog colour and density scaling from the world scene.
    pub(crate) fn from_world(world: &WorldScene) -> Self {
        let terrain = &world.presentation.lighting.terrain;

        Self {
            colour: colour_uniform(terrain.fog_colour, 0.0),
            rate: terrain_fog_rate(terrain.fog_density),
            mip_bias: world.presentation.mipmap.standard_lod_bias,
        }
    }

    /// Builds the static terrain fog uniform shared by terrain pass materials.
    pub(crate) fn uniform(&self) -> TerrainUniform {
        let colour = igix_world::SceneColor::new(self.colour.x, self.colour.y, self.colour.z);

        TerrainUniform::new(colour, self.rate, self.mip_bias)
    }
}

/// Multiplies an RGB uniform vector by one clamped scene colour.
fn scale_rgb(vector: Vec4, colour: igix_world::SceneColor) -> Vec4 {
    Vec4::new(
        vector.x * colour.red,
        vector.y * colour.green,
        vector.z * colour.blue,
        vector.w,
    )
}
