//! Decoded retail status-screen sprites used by the in-game HUD overlay.

use igix_assets::DataRoot;

use crate::cursor::CursorScene;
use igix_formats_ilff::ResourceArchive;

use crate::texture::SceneTexture;

/// Logical archive path for the recovered status-screen sprite set.
const STATUS_RESOURCE_PATH: &str = "screens/game/status/status.res";

/// Sprite file holding the green silhouette ring, bracket and tick guide.
const POWERBAR_BACKGROUND_SPRITE: &str = "powerbarbackground.spr";

/// Sprite file holding the orange striped health silhouette fill.
const POWERBAR_SPRITE: &str = "powerbar.spr";

/// Status-message icon sprites recovered from the status screen resource table.
const STATUS_ICON_SPRITES: [&str; 14] = [
    "anya.spr",
    "note.spr",
    "ammo.spr",
    "weapon.spr",
    "action_searchcab.spr",
    "action_comput.spr",
    "action_picklock.spr",
    "a_gun.spr",
    "action_pressbutton.spr",
    "a_door.spr",
    "a_fence.spr",
    "a_ladder.spr",
    "a_wire.spr",
    "a_c4.spr",
];

/// Decoded HUD sprite textures loaded from the retail status resource archive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HudScene {
    /// Green silhouette outline, circle and vertical tick guide.
    pub powerbar_background: Option<SceneTexture>,

    /// Orange striped human figure cropped from the bottom by current health.
    pub powerbar: Option<SceneTexture>,

    /// Decoded status-message icon sprites keyed by sprite file name.
    pub status_sprites: Vec<SceneTexture>,
}

impl HudScene {
    /// Reports whether both required bottom-left health sprites were decoded.
    #[must_use]
    pub fn has_health_sprites(&self) -> bool {
        self.powerbar_background.is_some() && self.powerbar.is_some()
    }

    /// Reports whether the status-message icon sprite set was decoded.
    #[must_use]
    pub fn has_status_sprites(&self) -> bool {
        !self.status_sprites.is_empty()
    }

    /// Loads the status-screen health sprites when the data root provides them.
    ///
    /// Synthetic data roots without the retail screens archive receive an empty
    /// HUD scene so non-corpus fixtures continue to assemble unchanged.
    #[must_use]
    pub(crate) fn load(root: &DataRoot) -> Self {
        let Ok(bytes) = root.read_relative(STATUS_RESOURCE_PATH) else {
            return Self::default();
        };

        let Ok(archive) = ResourceArchive::parse(&bytes) else {
            return Self::default();
        };

        let status_sprites = STATUS_ICON_SPRITES
            .iter()
            .filter_map(|name| SceneTexture::from_sprite(&archive, name))
            .collect();

        Self {
            powerbar_background: SceneTexture::from_sprite(&archive, POWERBAR_BACKGROUND_SPRITE),
            powerbar: SceneTexture::from_sprite(&archive, POWERBAR_SPRITE),
            status_sprites,
        }
    }
}

/// Decoded status HUD sprites and retail pointer cursor for one scene.
pub(crate) struct SceneOverlays {
    /// Status-screen health and message-icon sprites.
    pub(crate) hud: HudScene,

    /// Software game cursor sprite.
    pub(crate) cursor: CursorScene,
}

impl SceneOverlays {
    /// Loads decode-only status HUD sprites and the retail pointer cursor.
    pub(crate) fn load(root: &DataRoot) -> Self {
        Self {
            hud: HudScene::load(root),
            cursor: CursorScene::load(root),
        }
    }
}
