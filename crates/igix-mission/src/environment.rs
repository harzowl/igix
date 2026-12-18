//! Typed sky, terrain modifier, heightmap and lightmap task projections.

use igix_qvm::RecordedCall;

use crate::error::MissionError;
use crate::value::{ColorRgb, ObjectPosition, TaskHeader, task_reader};

/// Typed `FlatSky` dome and fog configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatSky {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Fog amount read from the first Real32 FlatSky field.
    pub fog_amount: f32,

    /// Sky plane Z position.
    pub z_position: f32,

    /// Sky grid distance value.
    pub distance: f32,

    /// Fog colour channels.
    pub fog_color: ColorRgb,

    /// Whether opposite dome stops snap together.
    pub snap_colours: bool,

    /// Dome gradient boundary angle read from the Degrees field.
    pub dome_angle_degrees: f32,

    /// Top dome stop colour.
    pub top_colour: ColorRgb,

    /// First middle dome stop colour.
    pub middle_colour_first: ColorRgb,

    /// Second middle dome stop colour.
    pub middle_colour_second: ColorRgb,

    /// First bottom dome stop colour.
    pub bottom_colour_first: ColorRgb,

    /// Second bottom dome stop colour.
    pub bottom_colour_second: ColorRgb,
}

/// Typed `FlatSkyLayer` cloud layer configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatSkyLayer {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Logical texture path string.
    pub texture_file_name: String,

    /// UV scale value.
    pub scale: f32,

    /// Horizontal scroll speed value.
    pub x_speed: f32,

    /// Vertical scroll speed value.
    pub y_speed: f32,

    /// Opacity/alpha value.
    pub alpha: f32,

    /// Layer tint colour.
    pub color: ColorRgb,
}

/// Typed `TextureModifier` terrain material mask task.
#[derive(Debug, Clone, PartialEq)]
pub struct TextureModifier {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw world position.
    pub position: ObjectPosition,

    /// Terrain level value.
    pub level: i32,

    /// Terrain material table index.
    pub material_index: i32,

    /// Bitmap grid id.
    pub bitmap_id: i32,

    /// Bitmap grid size value.
    pub size: i32,

    /// Whether the modifier is editor-created/edited.
    pub is_edit: bool,
}

/// Typed `HeightMap` terrain displacement task.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightMapTask {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw world position.
    pub position: ObjectPosition,

    /// Terrain level value.
    pub level: i32,

    /// Height grid size value.
    pub size: i32,

    /// Whether the heightmap is editor-created/edited.
    pub is_edit: bool,

    /// Height grid bitmap id.
    pub bitmap_id: i32,

    /// Normal smoothing count.
    pub normal_smooth: i32,

    /// Blur smoothing count.
    pub blur_smooth: i32,
}

/// Typed `TerrainLightMap` tile task.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainLightMapTask {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw world position.
    pub position: ObjectPosition,

    /// Terrain level value.
    pub level: i32,

    /// Lightmap chunk dimension/size value.
    pub size: i32,

    /// Index into the `.lmp` lightmap chunk sequence.
    pub texture_index: i32,

    /// Whether the lightmap is generated when created.
    pub generated_when_created: bool,
}

/// Typed `DiscardTerrain` underground-access terrain hole task.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainDiscardTask {
    /// Raw task index, id and script name.
    pub header: TaskHeader,

    /// Raw world position defining the discarded terrain cell.
    pub position: ObjectPosition,

    /// Terrain level controlling the discarded square size and alignment.
    pub level: i32,
}

/// Extracts one `FlatSky` projection using its explicit schema order.
pub(crate) fn extract_flat_sky(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<FlatSky, MissionError> {
    let mut reader = task_reader(call, "FlatSky");

    Ok(FlatSky {
        header,
        fog_amount: reader.float("Fog Amount")?,
        z_position: reader.float("Z Pos")?,
        distance: reader.float("Distance")?,
        fog_color: reader.color("Fog Color")?,
        snap_colours: reader.bool("SkyDome Snap Colours")?,
        dome_angle_degrees: reader.float("SkyDome Angle")?,
        top_colour: reader.color("SkyDome Top Colour")?,
        middle_colour_first: reader.color("SkyDome Middle Colour 1")?,
        middle_colour_second: reader.color("SkyDome Middle Colour 2")?,
        bottom_colour_first: reader.color("SkyDome Bottom Colour 1")?,
        bottom_colour_second: reader.color("SkyDome Bottom Colour 2")?,
    })
}

/// Extracts one `FlatSkyLayer` projection using its explicit schema order.
pub(crate) fn extract_flat_sky_layer(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<FlatSkyLayer, MissionError> {
    let mut reader = task_reader(call, "FlatSkyLayer");

    Ok(FlatSkyLayer {
        header,
        texture_file_name: reader.string("Texture File Name")?,
        scale: reader.float("Scale")?,
        x_speed: reader.float("X Speed")?,
        y_speed: reader.float("Y Speed")?,
        alpha: reader.float("Alpha")?,
        color: reader.color("Color")?,
    })
}

/// Extracts one `TextureModifier` projection using its explicit schema order.
pub(crate) fn extract_texture_modifier(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<TextureModifier, MissionError> {
    let mut reader = task_reader(call, "TextureModifier");

    Ok(TextureModifier {
        header,
        position: reader.position("Position")?,
        level: reader.int("Level")?,
        material_index: reader.int("Material Index")?,
        bitmap_id: reader.int("Bitmap ID")?,
        size: reader.int("Size")?,
        is_edit: reader.bool("isEdit")?,
    })
}

/// Extracts one `HeightMap` projection using its explicit schema order.
pub(crate) fn extract_height_map(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<HeightMapTask, MissionError> {
    let mut reader = task_reader(call, "HeightMap");

    Ok(HeightMapTask {
        header,
        position: reader.position("Position")?,
        level: reader.int("Level")?,
        size: reader.int("Size")?,
        is_edit: reader.bool("isEdit")?,
        bitmap_id: reader.int("Bitmap ID")?,
        normal_smooth: reader.int("NORMALSMOOTH")?,
        blur_smooth: reader.int("BLURSMOOTH")?,
    })
}

/// Extracts one `DiscardTerrain` projection using its explicit schema order.
pub(crate) fn extract_discard_terrain(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<TerrainDiscardTask, MissionError> {
    let mut reader = task_reader(call, "DiscardTerrain");

    Ok(TerrainDiscardTask {
        header,
        position: reader.position("Position")?,
        level: reader.int("Level")?,
    })
}

/// Extracts one `TerrainLightMap` projection using its explicit schema order.
pub(crate) fn extract_terrain_lightmap(
    call: &RecordedCall,
    header: TaskHeader,
) -> Result<TerrainLightMapTask, MissionError> {
    let mut reader = task_reader(call, "TerrainLightMap");

    Ok(TerrainLightMapTask {
        header,
        position: reader.position("Position")?,
        level: reader.int("Level")?,
        size: reader.int("Size")?,
        texture_index: reader.int("TextureIndex")?,
        generated_when_created: reader.bool("GeneratedWhenCreated")?,
    })
}
