//! Decoded retail status-screen and presentation overlays.

use igix_assets::DataRoot;

use crate::bitmap_font::BitmapFontScene;
use crate::cursor::CursorScene;
use igix_formats_ilff::ResourceArchive;

use crate::texture::SceneTexture;

/// Logical archive path for the recovered status-screen sprite set.
const STATUS_RESOURCE_PATH: &str = "screens/game/status/status.res";

/// Logical archive path for the shared retail sprite resources.
const SPRITES_RESOURCE_PATH: &str = "common/sprites/sprites.res";

/// Logical archive path for the retail bitmap font resources.
const COMPUTER_RESOURCE_PATH: &str = "computer/computer.res";

/// Sprite file holding the green silhouette ring, bracket and tick guide.
const POWERBAR_BACKGROUND_SPRITE: &str = "powerbarbackground.spr";

/// Sprite file holding the orange striped health silhouette fill.
const POWERBAR_SPRITE: &str = "powerbar.spr";

/// Sprite file holding the centered weapon sight crosshair.
const CROSSHAIR_SPRITE: &str = "cross.spr";

/// Sprite file holding the crossed-out handicam battery indicator.
const HANDICAM_BATTERY_SPRITE: &str = "battery.spr";

/// Font file holding the retail camera-overlay label glyphs.
const CAMERA_OVERLAY_FONT: &str = "font1.fnt";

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

/// Decoded HUD and presentation sprite textures loaded from retail archives.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HudScene {
    /// Green silhouette outline, circle and vertical tick guide.
    pub powerbar_background: Option<SceneTexture>,

    /// Orange striped human figure cropped from the bottom by current health.
    pub powerbar: Option<SceneTexture>,

    /// Centered crosshair sprite shown for weapons with crosshair sight mode.
    pub weapon_crosshair: Option<SceneTexture>,

    /// Decoded status-message icon sprites keyed by sprite file name.
    pub status_sprites: Vec<SceneTexture>,

    /// Red crossed-out handicam battery indicator sprite.
    pub camera_battery: Option<SceneTexture>,

    /// Retail bitmap font used by camera filter overlay labels.
    pub camera_overlay_font: Option<BitmapFontScene>,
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

    /// Reports whether the handicam battery and overlay font resources decoded.
    #[must_use]
    pub fn has_camera_overlay_assets(&self) -> bool {
        self.camera_battery.is_some() && self.camera_overlay_font.is_some()
    }

    /// Loads HUD and presentation sprites when the data root provides them.
    ///
    /// Synthetic data roots without the retail archives receive an empty HUD
    /// scene so non-corpus fixtures continue to assemble unchanged.
    #[must_use]
    pub(crate) fn load(root: &DataRoot) -> Self {
        let mut scene = Self::default();

        if let Ok(bytes) = root.read_relative(STATUS_RESOURCE_PATH)
            && let Ok(archive) = ResourceArchive::parse(&bytes)
        {
            scene.status_sprites = STATUS_ICON_SPRITES
                .iter()
                .filter_map(|name| SceneTexture::from_sprite(&archive, name))
                .collect();
            scene.powerbar_background =
                SceneTexture::from_sprite(&archive, POWERBAR_BACKGROUND_SPRITE);
            scene.powerbar = SceneTexture::from_sprite(&archive, POWERBAR_SPRITE);
            scene.weapon_crosshair = SceneTexture::from_sprite(&archive, CROSSHAIR_SPRITE);
        }

        if let Ok(bytes) = root.read_relative(SPRITES_RESOURCE_PATH)
            && let Ok(archive) = ResourceArchive::parse(&bytes)
        {
            scene.camera_battery = SceneTexture::from_sprite(&archive, HANDICAM_BATTERY_SPRITE);
        }

        if let Ok(bytes) = root.read_relative(COMPUTER_RESOURCE_PATH)
            && let Ok(archive) = ResourceArchive::parse(&bytes)
        {
            scene.camera_overlay_font =
                BitmapFontScene::from_archive(&archive, CAMERA_OVERLAY_FONT);
        }

        scene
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
