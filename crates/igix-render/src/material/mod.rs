//! Custom legacy materials and shared pipeline-state specialization.

#[macro_use]
mod prelude;

mod effect;
mod lighting;
mod model;
mod pipeline;
mod sky;
mod terrain;

pub use effect::{EffectBlendMode, EffectMaterial, EffectTint, EffectUvRect};
pub(crate) use lighting::{ModelLighting, TerrainFog};
pub(crate) use model::ModelMaterial;

#[cfg(test)]
pub(crate) use model::ModelUniform;

pub(crate) use sky::{
    CloudMaterial, CloudUniform, SkyDomeMaterial, cloud_sky_params, colour_uniform,
};
pub(crate) use terrain::{
    TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainLightmapMaterial, TerrainUniform,
};
