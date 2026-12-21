//! GPU-ready effect sprite frames, material decals and snow texture handles.

use bevy::prelude::{Handle, Image, Resource};
use igix_world::EffectSpriteFrameScene;

/// Uploaded effect sprite atlas and its frame metadata.
#[derive(Debug, Clone)]
pub struct EffectSpriteHandles {
    /// Sprite resource file name such as `blood1.spr`.
    pub file_name: String,

    /// Uploaded horizontal frame atlas image.
    pub image: Handle<Image>,

    /// Frame rectangles and timing metadata in authored order.
    pub frames: Vec<EffectSpriteFrameScene>,
}

impl EffectSpriteHandles {
    /// Selects the active frame index for one particle age in 30 Hz ticks.
    #[must_use]
    pub fn frame_index_at(&self, age_ticks: u32) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }

        let mut remaining = age_ticks;
        let mut selected = 0_usize;

        while selected + 1 < self.frames.len() {
            let delay = self.frames[selected].advance_ticks.max(1);

            if remaining < delay {
                break;
            }

            remaining -= delay;
            selected += 1;
        }

        Some(selected)
    }

    /// Returns the frame metadata active for one particle age in ticks.
    #[must_use]
    pub fn frame_at(&self, age_ticks: u32) -> Option<&EffectSpriteFrameScene> {
        self.frames.get(self.frame_index_at(age_ticks)?)
    }
}

/// Uploaded material decal texture keyed by authored resource name.
#[derive(Debug, Clone)]
pub struct EffectDecalHandle {
    /// Decal resource name such as `bullethole_concrete.tex`.
    pub name: String,

    /// Uploaded display-space texture image.
    pub image: Handle<Image>,
}

/// GPU-ready effect and weather art resources inserted by render startup.
#[derive(Resource, Debug, Clone, Default)]
pub struct EffectArtHandles {
    /// Decoded effect sprite atlases keyed by `.spr` resource name.
    pub sprites: Vec<EffectSpriteHandles>,

    /// Decoded material decal textures keyed by `.tex` resource name.
    pub decals: Vec<EffectDecalHandle>,

    /// Decoded `snow.tex` weather texture when available.
    pub snow: Option<Handle<Image>>,

    /// Opaque white fallback image for untextured effect cards.
    pub fallback_image: Option<Handle<Image>>,
}

impl EffectArtHandles {
    /// Returns one effect sprite atlas by file name.
    #[must_use]
    pub fn sprite(&self, file_name: &str) -> Option<&EffectSpriteHandles> {
        self.sprites
            .iter()
            .find(|sprite| sprite.file_name.eq_ignore_ascii_case(file_name))
    }

    /// Returns one material decal image by resource name.
    #[must_use]
    pub fn decal(&self, name: &str) -> Option<&Handle<Image>> {
        let trimmed = name.trim();

        self.decals
            .iter()
            .find(|decal| decal.name.eq_ignore_ascii_case(trimmed))
            .map(|decal| &decal.image)
    }

    /// Reports whether any decoded effect sprite or decal art is available.
    #[must_use]
    pub fn has_effect_art(&self) -> bool {
        !self.sprites.is_empty() || !self.decals.is_empty()
    }
}
