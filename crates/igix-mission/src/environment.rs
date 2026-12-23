//! Typed sky, terrain modifier, heightmap and lightmap task projections.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, ObjectPosition, TaskHeader};

/// Typed `FlatSky` dome and fog configuration.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [FlatSky], store = environment::flat_skies)]
pub struct FlatSky {
    /// Raw task index, id and script name for `FlatSky`.
    #[task(header)]
    pub header: TaskHeader,

    /// Fog amount read from the first Real32 FlatSky field for `FlatSky`.
    #[task(field = "Fog Amount")]
    pub fog_amount: f32,

    /// Sky plane Z position for `FlatSky`.
    #[task(field = "Z Pos")]
    pub z_position: f32,

    /// Sky grid distance value for `FlatSky`.
    #[task(field = "Distance")]
    pub distance: f32,

    /// Fog colour channels for `FlatSky`.
    #[task(field = "Fog Color")]
    pub fog_color: ColorRgb,

    /// Whether opposite dome stops snap together for `FlatSky`.
    #[task(field = "SkyDome Snap Colours")]
    pub snap_colours: bool,

    /// Dome gradient boundary angle read from the Degrees field for `FlatSky`.
    #[task(field = "SkyDome Angle", ty = Degrees)]
    pub dome_angle_degrees: f32,

    /// Top dome stop colour for `FlatSky`.
    #[task(field = "SkyDome Top Colour")]
    pub top_colour: ColorRgb,

    /// First middle dome stop colour for `FlatSky`.
    #[task(field = "SkyDome Middle Colour 1")]
    pub middle_colour_first: ColorRgb,

    /// Second middle dome stop colour for `FlatSky`.
    #[task(field = "SkyDome Middle Colour 2")]
    pub middle_colour_second: ColorRgb,

    /// First bottom dome stop colour for `FlatSky`.
    #[task(field = "SkyDome Bottom Colour 1")]
    pub bottom_colour_first: ColorRgb,

    /// Second bottom dome stop colour for `FlatSky`.
    #[task(field = "SkyDome Bottom Colour 2")]
    pub bottom_colour_second: ColorRgb,
}

/// UV scale, scroll speed and opacity fields shared by sky cloud layers.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct CloudLayerMotionFields {
    /// UV scale value for the cloud layer.
    #[task(field = "Scale")]
    pub scale: f32,

    /// Horizontal scroll speed value for the cloud layer.
    #[task(field = "X Speed")]
    pub x_speed: f32,

    /// Vertical scroll speed value for the cloud layer.
    #[task(field = "Y Speed")]
    pub y_speed: f32,

    /// Opacity/alpha value for the cloud layer.
    #[task(field = "Alpha")]
    pub alpha: f32,
}

/// Typed `FlatSkyLayer` cloud layer configuration.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [FlatSkyLayer], store = environment::flat_sky_layers)]
pub struct FlatSkyLayer {
    /// Raw task index, id and script name for `FlatSkyLayer`.
    #[task(header)]
    pub header: TaskHeader,

    /// Logical texture path string for `FlatSkyLayer`.
    #[task(field = "Texture File Name", ty = StringLong)]
    pub texture_file_name: String,

    /// UV motion and opacity fields for `FlatSkyLayer`.
    #[task(component)]
    pub motion: CloudLayerMotionFields,

    /// Layer tint colour for `FlatSkyLayer`.
    #[task(field = "Color")]
    pub color: ColorRgb,
}

/// Terrain level value shared by modifier and heightmap task families.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct TerrainLevelField {
    /// Terrain level value for the task.
    #[task(field = "Level")]
    pub level: i32,
}

/// Terrain position and level shared by modifier and heightmap task families.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct TerrainAnchorFields {
    /// Raw world position for the terrain task.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Terrain level field for the task.
    #[task(component)]
    pub level_field: TerrainLevelField,
}

/// Typed `TextureModifier` terrain material mask task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [TextureModifier], store = environment::texture_modifiers)]
pub struct TextureModifier {
    /// Raw task index, id and script name for `TextureModifier`.
    #[task(header)]
    pub header: TaskHeader,

    /// Terrain anchor fields for `TextureModifier`.
    #[task(component)]
    pub terrain_anchor_fields: TerrainAnchorFields,

    /// Terrain material table index for `TextureModifier`.
    #[task(field = "Material Index")]
    pub material_index: i32,

    /// Bitmap grid id for `TextureModifier`.
    #[task(field = "Bitmap ID")]
    pub bitmap_id: i32,

    /// Bitmap grid size value for `TextureModifier`.
    #[task(field = "Size")]
    pub size: i32,

    /// Whether the modifier is editor-created/edited for `TextureModifier`.
    #[task(field = "isEdit")]
    pub is_edit: bool,
}

/// Typed `HeightMap` terrain displacement task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [HeightMap], store = environment::height_maps)]
pub struct HeightMapTask {
    /// Raw task index, id and script name for `HeightMapTask`.
    #[task(header)]
    pub header: TaskHeader,

    /// Terrain anchor fields for `HeightMapTask`.
    #[task(component)]
    pub terrain_anchor_fields: TerrainAnchorFields,

    /// Height grid size value for `HeightMapTask`.
    #[task(field = "Size")]
    pub size: i32,

    /// Editor-created marker read from the task `isEdit` parameter.
    ///
    /// Unused metadata: the recovered `HeightMapParameterHandler` maps the
    /// byte to `selectionActive`, and retail `HeightMap` tasks carry false;
    /// no recovered gameplay reader exposes an authored editor marker.
    #[task(field = "isEdit")]
    pub is_edit: bool,

    /// Height grid bitmap id for `HeightMapTask`.
    #[task(field = "Bitmap ID")]
    pub bitmap_id: i32,

    /// Normal smoothing value from the task `NORMALSMOOTH` parameter.
    ///
    /// Unused metadata: recovered `RegisterHeightMapTaskType` declares this
    /// offset as an editor push-button (`GetPushButtonParameterType`) cleared
    /// in `HeightMapEventHandler0`; `UpdateHeightMapTask` never reads it.
    #[task(field = "NORMALSMOOTH")]
    pub normal_smooth: i32,

    /// Blur smoothing value from the task `BLURSMOOTH` parameter.
    ///
    /// Unused metadata: recovered `RegisterHeightMapTaskType` declares this
    /// offset as an editor push-button (`GetPushButtonParameterType`) cleared
    /// in `HeightMapEventHandler0`; `UpdateHeightMapTask` never reads it.
    #[task(field = "BLURSMOOTH")]
    pub blur_smooth: i32,
}

/// Typed `TerrainLightMap` tile task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [TerrainLightMap], store = environment::terrain_light_maps)]
pub struct TerrainLightMapTask {
    /// Raw task index, id and script name for `TerrainLightMapTask`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw world position for `TerrainLightMapTask`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Terrain level value for `TerrainLightMapTask`.
    #[task(field = "Level")]
    pub level: i32,

    /// Lightmap chunk dimension/size value for `TerrainLightMapTask`.
    #[task(field = "Size")]
    pub size: i32,

    /// Index into the `.lmp` lightmap chunk sequence for `TerrainLightMapTask`.
    #[task(field = "TextureIndex")]
    pub texture_index: i32,

    /// Lightmap generation flag read from the task `GeneratedWhenCreated` field.
    ///
    /// Unused metadata: recovered `TerrainLightMapEventHandler0` initializes
    /// task byte `+0xc8` to zero and `UpdateTerrainLightMapTask` only reads its
    /// registration/resource flags; no recovered runtime path reads this byte.
    #[task(field = "GeneratedWhenCreated")]
    pub generated_when_created: bool,
}

/// Typed `DiscardTerrain` underground-access terrain hole task.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [DiscardTerrain], store = environment::terrain_discards)]
pub struct TerrainDiscardTask {
    /// Raw task index, id and script name for `TerrainDiscardTask`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw world position defining the discarded terrain cell for `TerrainDiscardTask`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Terrain level controlling the discarded square size and alignment for `TerrainDiscardTask`.
    #[task(field = "Level")]
    pub level: i32,
}
