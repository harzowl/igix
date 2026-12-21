//! Flat-sky dome parameters, cloud layers and decoded sky textures.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::{FlatSky, MissionData};

use crate::error::{WorldError, WorldErrorKind};
use crate::material::{MaterialDrawState, SceneColor};
use crate::texture::SceneTexture;

/// One projected scrolling cloud layer referencing a decoded sky texture.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyCloudLayer {
    /// Logical texture path from the `FlatSkyLayer` task.
    pub texture_file_name: String,

    /// Index into `SkyScene::textures` for the decoded cloud texture.
    pub texture_index: usize,

    /// Shared UV motion and opacity fields.
    pub motion: igix_mission::environment::CloudLayerMotionFields,

    /// Display-space tint colour multiplied with the texture.
    pub tint: SceneColor,
}

/// Sky dome fog, geometry, gradient stops, cloud layers and decoded textures.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyDomeEnvironment {
    /// Fog amount carried by the `FlatSky` task for provisional fog handling.
    pub fog_amount: f32,

    /// Sky plane Z coordinate in raw-derived script units.
    pub z_position: f32,

    /// Sky grid distance in raw-derived script units.
    pub distance: f32,

    /// Dome gradient boundary angle converted from degrees to radians.
    pub dome_angle_radians: f32,

    /// Whether opposite middle and bottom stops were snapped together.
    pub snap_colours: bool,

    /// Six gradient stops derived from the five task colours.
    pub dome_stops: Vec<SceneColor>,

    /// Cloud layers in `FlatSkyLayer` task order.
    pub cloud_layers: Vec<SkyCloudLayer>,

    /// Decoded cloud textures referenced by `cloud_layers`.
    pub textures: Vec<SceneTexture>,
}

/// Static sky dome, clear colour and cloud layer inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyScene {
    /// Display clear colour taken from the `FlatSky` fog colour.
    pub clear_colour: SceneColor,

    /// Sky dome fog, geometry, gradient stops, cloud layers and decoded textures.
    pub dome_environment: SkyDomeEnvironment,

    /// Top dome stop colour.
    pub top_colour: SceneColor,

    /// First middle dome stop colour.
    pub middle_colour_first: SceneColor,

    /// Effective second middle dome stop colour after snapping.
    pub middle_colour_second: SceneColor,

    /// First bottom dome stop colour.
    pub bottom_colour_first: SceneColor,

    /// Effective second bottom dome stop colour after snapping.
    pub bottom_colour_second: SceneColor,

    /// Draw state for the unlit depth-free dome mesh.
    pub dome_state: MaterialDrawState,

    /// Draw state for alpha-blended cloud geometry.
    pub cloud_state: MaterialDrawState,
}

impl SkyScene {
    /// Builds sky parameters and decodes referenced cloud textures from the store.
    pub(crate) fn build(mission: &MissionData, store: &ResourceStore) -> Result<Self, WorldError> {
        let sky = mission.world_state.flat_skies.first().ok_or_else(|| {
            WorldError::context(WorldErrorKind::MissingContext, "FlatSky", "no FlatSky task")
        })?;
        let middle_first = map_color(sky);
        let middle_second = snap_stop(sky.snap_colours, sky.middle_colour_second, middle_first);
        let bottom_first = SceneColor::new(
            sky.bottom_colour_first.red,
            sky.bottom_colour_first.green,
            sky.bottom_colour_first.blue,
        );
        let bottom_second = snap_stop(sky.snap_colours, sky.bottom_colour_second, bottom_first);
        let top = SceneColor::new(
            sky.top_colour.red,
            sky.top_colour.green,
            sky.top_colour.blue,
        );
        let clouds = build_cloud_layers(mission, store)?;

        Ok(Self {
            clear_colour: SceneColor::new(
                sky.fog_color.red,
                sky.fog_color.green,
                sky.fog_color.blue,
            ),
            dome_environment: SkyDomeEnvironment {
                fog_amount: sky.fog_amount,
                z_position: sky.z_position,
                distance: sky.distance,
                dome_angle_radians: sky.dome_angle_degrees.to_radians(),
                snap_colours: sky.snap_colours,
                dome_stops: vec![
                    top,
                    top,
                    middle_first,
                    middle_second,
                    bottom_first,
                    bottom_second,
                ],
                cloud_layers: clouds.layers,
                textures: clouds.textures,
            },
            top_colour: top,
            middle_colour_first: middle_first,
            middle_colour_second: middle_second,
            bottom_colour_first: bottom_first,
            bottom_colour_second: bottom_second,
            dome_state: MaterialDrawState::sky_dome(),
            cloud_state: MaterialDrawState::sky_cloud(),
        })
    }
}

/// Maps the first middle stop from the flat-sky task.
fn map_color(sky: &FlatSky) -> SceneColor {
    SceneColor::new(
        sky.middle_colour_first.red,
        sky.middle_colour_first.green,
        sky.middle_colour_first.blue,
    )
}

/// Applies the snap-colours write-handler rule when the flag is set.
fn snap_stop(snap: bool, original: igix_mission::ColorRgb, partner: SceneColor) -> SceneColor {
    if snap {
        return partner;
    }

    SceneColor::new(original.red, original.green, original.blue)
}

/// Cloud layer descriptors paired with deduplicated cloud textures.
struct CloudLayerSet {
    /// Cloud layers in `FlatSkyLayer` task order.
    layers: Vec<SkyCloudLayer>,

    /// Decoded cloud textures referenced by layer indices.
    textures: Vec<SceneTexture>,
}

/// Loads and deduplicates every cloud texture referenced by sky layers.
fn build_cloud_layers(
    mission: &MissionData,
    store: &ResourceStore,
) -> Result<CloudLayerSet, WorldError> {
    let mut textures = Vec::new();
    let mut indices: HashMap<String, usize> = HashMap::new();
    let mut layers = Vec::with_capacity(mission.environment_state.flat_sky_layers.len());
    let sampler = MaterialDrawState::sky_cloud().sampler;

    for layer in &mission.environment_state.flat_sky_layers {
        let key = layer.texture_file_name.to_ascii_uppercase();
        let texture_index = if let Some(index) = indices.get(&key) {
            *index
        } else {
            let bytes = store
                .read(&layer.texture_file_name)
                .map_err(|error| WorldError::from_asset(&error))?;
            let texture = SceneTexture::from_loop(
                &bytes,
                &layer.texture_file_name,
                &layer.texture_file_name,
                sampler,
            )?;
            let index = textures.len();

            textures.push(texture);
            indices.insert(key, index);

            index
        };

        layers.push(sky_cloud_layer(layer, texture_index));
    }

    Ok(CloudLayerSet { layers, textures })
}

/// Builds one sky cloud layer from an extracted mission layer and texture index.
fn sky_cloud_layer(layer: &igix_mission::FlatSkyLayer, texture_index: usize) -> SkyCloudLayer {
    let texture_file_name = layer.texture_file_name.clone();
    let motion = layer.motion.clone();

    SkyCloudLayer {
        texture_file_name,
        texture_index,
        motion,
        tint: SceneColor::new(layer.color.red, layer.color.green, layer.color.blue),
    }
}
