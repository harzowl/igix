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

    /// Ray-plane UV scale factor.
    pub scale: f32,

    /// Horizontal UV scroll speed in UV units per frame tick.
    pub x_speed: f32,

    /// Vertical UV scroll speed in UV units per frame tick.
    pub y_speed: f32,

    /// Layer opacity multiplier applied after near fade.
    pub alpha: f32,

    /// Display-space tint colour multiplied with the texture.
    pub tint: SceneColor,
}

/// Static sky dome, clear colour and cloud layer inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyScene {
    /// Display clear colour taken from the `FlatSky` fog colour.
    pub clear_colour: SceneColor,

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

    /// Six gradient stops derived from the five task colours.
    pub dome_stops: Vec<SceneColor>,

    /// Cloud layers in `FlatSkyLayer` task order.
    pub cloud_layers: Vec<SkyCloudLayer>,

    /// Decoded cloud textures referenced by `cloud_layers`.
    pub textures: Vec<SceneTexture>,

    /// Draw state for the unlit depth-free dome mesh.
    pub dome_state: MaterialDrawState,

    /// Draw state for alpha-blended cloud geometry.
    pub cloud_state: MaterialDrawState,
}

impl SkyScene {
    /// Builds sky parameters and decodes referenced cloud textures from the store.
    pub(crate) fn build(mission: &MissionData, store: &ResourceStore) -> Result<Self, WorldError> {
        let sky = mission.flat_skies.first().ok_or_else(|| {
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
            fog_amount: sky.fog_amount,
            z_position: sky.z_position,
            distance: sky.distance,
            dome_angle_radians: sky.dome_angle_degrees.to_radians(),
            snap_colours: sky.snap_colours,
            top_colour: top,
            middle_colour_first: middle_first,
            middle_colour_second: middle_second,
            bottom_colour_first: bottom_first,
            bottom_colour_second: bottom_second,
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
    let mut layers = Vec::with_capacity(mission.flat_sky_layers.len());
    let sampler = MaterialDrawState::sky_cloud().sampler;

    for layer in &mission.flat_sky_layers {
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

        layers.push(SkyCloudLayer {
            texture_file_name: layer.texture_file_name.clone(),
            texture_index,
            scale: layer.scale,
            x_speed: layer.x_speed,
            y_speed: layer.y_speed,
            alpha: layer.alpha,
            tint: SceneColor::new(layer.color.red, layer.color.green, layer.color.blue),
        });
    }

    Ok(CloudLayerSet { layers, textures })
}
