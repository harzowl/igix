//! Decoded retail status-screen sprites used by the in-game HUD overlay.

use igix_assets::DataRoot;
use igix_formats_ilff::ResourceArchive;
use igix_formats_loop::SpriteContainer;

use crate::material::TextureSampler;
use crate::texture::{Rgba8, SceneTexture};

/// Logical archive path for the recovered status-screen sprite set.
const STATUS_RESOURCE_PATH: &str = "screens/game/status/status.res";

/// Sprite file holding the green silhouette ring, bracket and tick guide.
const POWERBAR_BACKGROUND_SPRITE: &str = "powerbarbackground.spr";

/// Sprite file holding the orange striped health silhouette fill.
const POWERBAR_SPRITE: &str = "powerbar.spr";

/// Decoded HUD sprite textures loaded from the retail status resource archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HudScene {
    /// Green silhouette outline, circle and vertical tick guide.
    pub powerbar_background: Option<SceneTexture>,

    /// Orange striped human figure cropped from the bottom by current health.
    pub powerbar: Option<SceneTexture>,
}

impl HudScene {
    /// Reports whether both required bottom-left health sprites were decoded.
    #[must_use]
    pub fn has_health_sprites(&self) -> bool {
        self.powerbar_background.is_some() && self.powerbar.is_some()
    }
}

/// Loads the status-screen health sprites when the data root provides them.
///
/// Synthetic data roots without the retail screens archive receive an empty
/// HUD scene so non-corpus fixtures continue to assemble unchanged.
#[must_use]
pub(crate) fn load_hud_scene(root: &DataRoot) -> HudScene {
    let Ok(bytes) = root.read_relative(STATUS_RESOURCE_PATH) else {
        return HudScene::default();
    };

    let Ok(archive) = ResourceArchive::parse(&bytes) else {
        return HudScene::default();
    };

    HudScene {
        powerbar_background: decode_named_sprite(&archive, POWERBAR_BACKGROUND_SPRITE),
        powerbar: decode_named_sprite(&archive, POWERBAR_SPRITE),
    }
}

/// Decodes the first frame of one sprite archive entry into display pixels.
fn decode_named_sprite(archive: &ResourceArchive<'_>, file_name: &str) -> Option<SceneTexture> {
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.name().ends_with(file_name))?;
    let body = entry.value().as_body()?;
    let container = SpriteContainer::parse(body).ok()?;
    let frame = container.frame(0)?;
    let data = frame.data();
    let width = u32::from(data.width());
    let height = u32::from(data.height());
    let pixels: Vec<Rgba8> = data.decode_pixels();

    if pixels.len() != (width as usize).checked_mul(height as usize)? {
        return None;
    }

    Some(SceneTexture {
        name: file_name.to_owned(),
        width,
        height,
        pixels,
        sampler: TextureSampler::sprite(),
        has_alpha: true,
    })
}
