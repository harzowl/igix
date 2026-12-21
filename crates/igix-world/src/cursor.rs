//! Decoded retail pointer sprite used as the in-game software cursor.

use igix_assets::DataRoot;
use igix_formats_ilff::ResourceArchive;

use crate::texture::SceneTexture;

/// Logical resource archives searched for the retail pointer sprite.
const CURSOR_ARCHIVES: [&str; 2] = ["menusystem/menusystem.res", "menusystem/ingamemenu.res"];

/// Resource entry name of the retail menu pointer sprite.
const CURSOR_SPRITE_NAME: &str = "pointer.spr";

/// Decoded pointer sprite ready for host cursor presentation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CursorScene {
    /// First frame of the retail `pointer.spr` resource when available.
    pub sprite: Option<SceneTexture>,
}

impl CursorScene {
    /// Reports whether the retail pointer sprite was decoded.
    #[must_use]
    pub fn has_pointer_sprite(&self) -> bool {
        self.sprite.is_some()
    }

    /// Loads the retail pointer sprite when the data root provides it.
    ///
    /// Synthetic data roots without menu archives receive an empty cursor scene
    /// so the host can fall back to the window system cursor.
    #[must_use]
    pub(crate) fn load(root: &DataRoot) -> Self {
        for archive_path in CURSOR_ARCHIVES {
            let Ok(bytes) = root.read_relative(archive_path) else {
                continue;
            };
            let Ok(archive) = ResourceArchive::parse(&bytes) else {
                continue;
            };

            if let Some(sprite) = SceneTexture::from_sprite(&archive, CURSOR_SPRITE_NAME) {
                return Self {
                    sprite: Some(sprite),
                };
            }
        }

        Self::default()
    }
}
