//! Decoded authored effect sprite frames, material decal textures and snow art.

use igix_assets::DataRoot;
use igix_formats_ilff::{ArchiveValue, ResourceArchive};
use igix_formats_loop::{LoopTexture, SpriteContainer, TextureDataView};
use igix_gameplay::definitions::GameplayDefinitions;
use igix_gameplay::systems::EFFECT_SPRITES;

use crate::error::WorldError;
use crate::material::TextureSampler;
use crate::texture::{Rgba8, SceneTexture};

/// Logical archive containing retail effect sprite containers.
const SPRITE_ARCHIVE_PATH: &str = "common/sprites/sprites.res";

/// Logical archive containing retail material decals and snow texture.
const EFFECT_TEXTURE_ARCHIVE_PATH: &str = "common/textures/textures.res";

/// Authored snow weather texture resource name.
const SNOW_TEXTURE_NAME: &str = "snow.tex";

/// Normalized atlas rectangle for one authored effect sprite frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSpriteFrameScene {
    /// Horizontal left edge of this packed frame in normalized atlas units.
    pub min_u: f32,

    /// Vertical top edge of this packed frame in normalized atlas units.
    pub min_v: f32,

    /// Horizontal right edge of this packed frame in normalized atlas units.
    pub max_u: f32,

    /// Vertical bottom edge of this packed frame in normalized atlas units.
    pub max_v: f32,

    /// Source frame extent along the horizontal texel axis.
    pub width: u32,

    /// Source frame extent along the vertical texel axis.
    pub height: u32,
}

/// One authored effect sprite packed into a horizontal frame atlas.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectSpriteScene {
    /// Sprite resource file name such as `smoke1.spr`.
    pub file_name: String,

    /// Normalized frame rectangles and timing metadata.
    pub frames: Vec<EffectSpriteFrameScene>,

    /// Packed display-space sprite frames in authored order.
    pub texture: SceneTexture,
}

/// Decoded effect art referenced by gameplay descriptors and weather state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectArtScene {
    /// Decoded effect sprites keyed by resource file name.
    pub sprites: Vec<EffectSpriteScene>,

    /// Decoded material decal textures keyed by source resource name.
    pub decals: Vec<SceneTexture>,

    /// Decoded authored snow weather texture when available.
    pub snow: Option<SceneTexture>,
}

impl EffectArtScene {
    /// Returns the number of uploaded effect-art images for this scene.
    #[must_use]
    pub fn image_count(&self) -> usize {
        self.sprites.len() + self.decals.len() + usize::from(self.snow.is_some())
    }
}

impl EffectArtScene {
    /// Returns one decoded effect sprite by file name.
    #[must_use]
    pub fn sprite(&self, file_name: &str) -> Option<&EffectSpriteScene> {
        self.sprites
            .iter()
            .find(|sprite| sprite.file_name.eq_ignore_ascii_case(file_name))
    }

    /// Returns one decoded material decal texture by resource name.
    #[must_use]
    pub fn decal(&self, name: &str) -> Option<&SceneTexture> {
        self.decals.iter().find(|texture| {
            texture.name.eq_ignore_ascii_case(name)
                || texture
                    .name
                    .eq_ignore_ascii_case(name.trim_end_matches(".tex"))
        })
    }

    /// Reports whether any authored effect sprite decoded.
    #[must_use]
    pub fn has_sprites(&self) -> bool {
        !self.sprites.is_empty()
    }
}

impl EffectArtScene {
    /// Loads authored effect sprites, material decals and snow art when present.
    ///
    /// Synthetic data roots without the retail effect archives receive an empty
    /// scene so non-corpus fixtures continue to assemble unchanged.
    #[must_use]
    pub(crate) fn load(root: &DataRoot, definitions: Option<&GameplayDefinitions>) -> Self {
        let sprite_bytes = root.read_relative(SPRITE_ARCHIVE_PATH).ok();
        let texture_bytes = root.read_relative(EFFECT_TEXTURE_ARCHIVE_PATH).ok();
        let sprites = sprite_bytes
            .as_deref()
            .and_then(|bytes| ResourceArchive::parse(bytes).ok())
            .map(|archive| load_effect_sprites(&archive))
            .unwrap_or_default();
        let mut decal_names = collect_decal_names(definitions);

        decal_names.sort();
        decal_names.dedup();

        let texture_archive = texture_bytes
            .as_deref()
            .and_then(|bytes| ResourceArchive::parse(bytes).ok());
        let decals = texture_archive
            .as_ref()
            .map(|archive| {
                decal_names
                    .iter()
                    .filter_map(|name| decode_effect_texture(archive, name))
                    .collect()
            })
            .unwrap_or_default();
        let snow = texture_archive
            .as_ref()
            .and_then(|archive| decode_effect_texture(archive, SNOW_TEXTURE_NAME));

        Self {
            sprites,
            decals,
            snow,
        }
    }
}

/// Decodes every authored `EffectSprite` frame from the sprite archive.
fn load_effect_sprites(archive: &ResourceArchive<'_>) -> Vec<EffectSpriteScene> {
    EFFECT_SPRITES
        .iter()
        .filter_map(|sprite| decode_effect_sprite(archive, sprite.file_name()))
        .collect()
}

/// Decodes one named `.spr` entry into a packed horizontal frame atlas.
fn decode_effect_sprite(
    archive: &ResourceArchive<'_>,
    file_name: &str,
) -> Option<EffectSpriteScene> {
    let entry = archive.entries().iter().find(|entry| {
        entry
            .name()
            .rsplit('/')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(file_name))
    })?;
    let ArchiveValue::Body { data } = entry.value() else {
        return None;
    };
    let container = SpriteContainer::parse(data).ok()?;
    let mut frames = Vec::with_capacity(container.frames().len());

    for frame in container.frames() {
        let frame_data = frame.data();
        let decoded = frame_data.decode_pixels();
        let width = u32::from(frame_data.width());
        let height = u32::from(frame_data.height());
        let expected = usize::try_from(width.checked_mul(height)?).ok()?;

        if decoded.len() != expected {
            return None;
        }

        frames.push(RawEffectFrame {
            width,
            height,
            pixels: decoded,
        });
    }

    let packed = pack_effect_frames(file_name, &frames)?;

    Some(EffectSpriteScene {
        file_name: file_name.to_owned(),
        frames: packed.frames,
        texture: packed.texture,
    })
}

/// One decoded sprite surface before atlas packing.
struct RawEffectFrame {
    /// Surface width in texels.
    width: u32,

    /// Surface height in texels.
    height: u32,

    /// Decoded display-space RGBA pixels.
    pixels: Vec<Rgba8>,
}

/// Packed sprite atlas with normalized frame rectangles in authored order.
struct PackedEffectFrames {
    /// Atlas texture containing every sprite frame side by side.
    texture: SceneTexture,

    /// Normalized frame rectangles and timing metadata for each sprite frame.
    frames: Vec<EffectSpriteFrameScene>,
}

/// Packs sprite surfaces left-to-right into one horizontally clamped atlas.
fn pack_effect_frames(file_name: &str, frames: &[RawEffectFrame]) -> Option<PackedEffectFrames> {
    let atlas_width = frames
        .iter()
        .try_fold(0_u32, |total, frame| total.checked_add(frame.width))?;
    let atlas_height = frames.iter().map(|frame| frame.height).max()?;

    if atlas_width == 0 || atlas_height == 0 {
        return None;
    }

    let transparent = Rgba8 {
        red: 0,
        green: 0,
        blue: 0,
        alpha: 0,
    };
    let mut pixels =
        vec![transparent; usize::try_from(atlas_width.checked_mul(atlas_height)?).ok()?];
    let mut rects = Vec::with_capacity(frames.len());
    let mut cursor_x = 0_u32;

    for frame in frames {
        copy_frame_pixels(&mut pixels, atlas_width, frame, cursor_x);
        rects.push(EffectSpriteFrameScene {
            min_u: cursor_x as f32 / atlas_width as f32,
            min_v: 0.0,
            max_u: (cursor_x + frame.width) as f32 / atlas_width as f32,
            max_v: frame.height as f32 / atlas_height as f32,
            width: frame.width,
            height: frame.height,
        });
        cursor_x += frame.width;
    }

    let texture = SceneTexture {
        name: file_name.to_owned(),
        width: atlas_width,
        height: atlas_height,
        pixels,
        has_alpha: true,
        sampler: TextureSampler::sprite(),
    };

    Some(PackedEffectFrames {
        texture,
        frames: rects,
    })
}

/// Copies one frame's decoded pixels into its atlas column range.
fn copy_frame_pixels(atlas: &mut [Rgba8], atlas_width: u32, frame: &RawEffectFrame, offset_x: u32) {
    for y in 0..frame.height {
        for x in 0..frame.width {
            let source = (y * frame.width + x) as usize;
            let target = (y * atlas_width + offset_x + x) as usize;

            if let (Some(pixel), Some(slot)) = (frame.pixels.get(source), atlas.get_mut(target)) {
                *slot = *pixel;
            }
        }
    }
}

/// Collects every non-empty decal texture name declared by material definitions.
fn collect_decal_names(definitions: Option<&GameplayDefinitions>) -> Vec<String> {
    let Some(definitions) = definitions else {
        return Vec::new();
    };
    let mut names = Vec::new();

    for material in &definitions.materials {
        append_material_decal_names(material, &mut names);
    }

    names
}

/// Appends the non-empty primary and secondary decal names of one material.
fn append_material_decal_names(
    material: &igix_gameplay::definitions::MaterialDefinition,
    names: &mut Vec<String>,
) {
    for block in [
        &material.game_material.primary_impact,
        &material.game_material.secondary_impact,
    ] {
        for name in [&block.primary_texture, &block.secondary_texture] {
            let trimmed = name.trim();

            if !trimmed.is_empty() {
                names.push(trimmed.to_owned());
            }
        }
    }
}

/// Decodes one archive texture entry by case-insensitive basename.
fn decode_effect_texture(archive: &ResourceArchive<'_>, name: &str) -> Option<SceneTexture> {
    let entry = archive.entries().iter().find(|entry| {
        entry
            .name()
            .rsplit('/')
            .next()
            .is_some_and(|entry_name| entry_name.eq_ignore_ascii_case(name))
    })?;
    let ArchiveValue::Body { data } = entry.value() else {
        return None;
    };
    let logical = format!("LOCAL:common/textures/{name}");

    decode_effect_texture_bytes(data, name, &logical).ok()
}

/// Decodes one LOOP v2 or v11 decal/snow texture into display-space RGBA.
fn decode_effect_texture_bytes(
    bytes: &[u8],
    name: &str,
    logical: &str,
) -> Result<SceneTexture, crate::WorldError> {
    let parsed =
        LoopTexture::parse(bytes).map_err(|error| WorldError::from_loop(logical, &error))?;

    if let LoopTexture::Texture { .. } = parsed {
        return SceneTexture::from_loop(bytes, name, logical, TextureSampler::sprite());
    }

    let LoopTexture::Legacy { texture } = parsed else {
        return Err(WorldError::format(
            logical,
            Some(0),
            "effect texture is not LOOP version 2 or 11",
        ));
    };

    SceneTexture::from_data(texture.data(), name, logical, TextureSampler::sprite())
}

/// Mission magic objects, gameplay definitions and effect art for one world.
pub(crate) struct WorldExtras {
    /// Magic-object definitions loaded from mission configuration.
    pub(crate) magic: Vec<igix_mission::MagicObjectDefinition>,

    /// Gameplay definitions when the data root supplies them.
    pub(crate) gameplay_definitions: Option<igix_gameplay::definitions::GameplayDefinitions>,

    /// Decoded authored effect sprites, decals and snow art.
    pub(crate) effect_art: crate::EffectArtScene,
}

impl WorldExtras {
    /// Loads magic-object, gameplay-definition and effect-art data for one world.
    pub(crate) fn load(root: &DataRoot) -> Result<Self, WorldError> {
        let magic = igix_mission::MagicObjectDefinition::load_config(root)
            .map_err(|error| WorldError::from_mission(&error))?;
        let gameplay_definitions = igix_gameplay::definitions::GameplayDefinitions::load(root).ok();
        let effect_art = EffectArtScene::load(root, gameplay_definitions.as_ref());

        Ok(Self {
            magic,
            gameplay_definitions,
            effect_art,
        })
    }
}
