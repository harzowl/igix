//! Custom legacy materials and shared pipeline-state specialization.

#[macro_use]
mod prelude;

mod lighting;
mod model;
mod pipeline;
mod sky;
mod terrain;
mod terrain_fog;

pub(crate) use lighting::{ModelLighting, TerrainFog};
pub(crate) use model::ModelMaterial;

#[cfg(test)]
pub(crate) use model::ModelUniform;

pub(crate) use sky::{
    CloudMaterial, CloudUniform, SkyDomeMaterial, cloud_sky_params, colour_uniform,
};
pub(crate) use terrain::{TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainLightmapMaterial};
pub(crate) use terrain_fog::TerrainFogMaterial;

#[cfg(test)]
pub(crate) use terrain::TerrainUniform;
