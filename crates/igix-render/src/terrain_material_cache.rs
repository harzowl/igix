//! Cached terrain pass material creation for camera-driven LOD updates.

use std::collections::BTreeMap;

use bevy::image::Image;
use bevy::prelude::{Assets, Handle};
use igix_world::MaterialDrawState;

use crate::material::{
    TerrainAdditiveMaterial, TerrainBaseMaterial, TerrainLightmapMaterial, TerrainUniform,
};

/// Mutable terrain material asset collections shared during cut updates.
pub(crate) struct TerrainMaterialAssets<'a> {
    /// Opaque terrain base material assets.
    pub(crate) base: &'a mut Assets<TerrainBaseMaterial>,

    /// Additive terrain secondary material assets.
    pub(crate) additive: &'a mut Assets<TerrainAdditiveMaterial>,

    /// Multiplicative terrain lightmap material assets.
    pub(crate) lightmap: &'a mut Assets<TerrainLightmapMaterial>,
}

/// Returns or creates one cached base material handle.
pub(crate) fn base_material_handle(
    handles: &mut BTreeMap<usize, Handle<TerrainBaseMaterial>>,
    image: &Handle<Image>,
    texture_index: usize,
    state: MaterialDrawState,
    uniform: TerrainUniform,
    assets: &mut Assets<TerrainBaseMaterial>,
) -> Handle<TerrainBaseMaterial> {
    if let Some(handle) = handles.get(&texture_index) {
        return handle.clone();
    }

    let handle = assets.add(TerrainBaseMaterial::new(image.clone(), state, uniform));

    handles.insert(texture_index, handle.clone());

    handle
}

/// Returns or creates one cached additive material handle.
pub(crate) fn additive_material_handle(
    handles: &mut BTreeMap<usize, Handle<TerrainAdditiveMaterial>>,
    image: &Handle<Image>,
    texture_index: usize,
    state: MaterialDrawState,
    uniform: TerrainUniform,
    assets: &mut Assets<TerrainAdditiveMaterial>,
) -> Handle<TerrainAdditiveMaterial> {
    if let Some(handle) = handles.get(&texture_index) {
        return handle.clone();
    }

    let handle = assets.add(TerrainAdditiveMaterial::new(image.clone(), state, uniform));

    handles.insert(texture_index, handle.clone());

    handle
}

/// Returns or creates one cached lightmap material handle.
pub(crate) fn lightmap_material_handle(
    handles: &mut BTreeMap<usize, Handle<TerrainLightmapMaterial>>,
    image: &Handle<Image>,
    texture_index: usize,
    state: MaterialDrawState,
    uniform: TerrainUniform,
    assets: &mut Assets<TerrainLightmapMaterial>,
) -> Handle<TerrainLightmapMaterial> {
    if let Some(handle) = handles.get(&texture_index) {
        return handle.clone();
    }

    let handle = assets.add(TerrainLightmapMaterial::new(image.clone(), state, uniform));

    handles.insert(texture_index, handle.clone());

    handle
}
