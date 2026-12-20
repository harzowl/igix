//! Decoded retail status-screen sprites used by the in-game HUD overlay.

use igix_assets::DataRoot;

use crate::cursor::CursorScene;
use igix_formats_ilff::ResourceArchive;

use crate::sprites::decode_named_sprite;
use crate::texture::SceneTexture;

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

/// Loads decode-only status HUD sprites and the retail pointer cursor.
pub(crate) fn load_scene_overlays(root: &DataRoot) -> (HudScene, CursorScene) {
    (load_hud_scene(root), crate::cursor::load_cursor_scene(root))
}
