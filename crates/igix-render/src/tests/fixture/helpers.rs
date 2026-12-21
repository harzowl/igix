//! Small reusable fixture builders for render tests.

use igix_core::{RawPosition, RenderPosition};
use igix_world::{PlayerSpawn, Rgba8, SceneTexture, TextureSampler};

/// Builds synthetic spawn metadata for view-model checks.
#[rustfmt::skip]
pub(super) fn view_spawn() -> PlayerSpawn {
    PlayerSpawn {
model: "prop".to_owned(), team: 1, camera_yaw: 0.4, camera_pitch: 0.1, source_raw: RawPosition { x: 4096.0, y: 0.0, z: 0.0 }, render_position: RenderPosition { x: 0.0, y: 0.0, z: 0.0 }
}
}

/// Builds a 2x2 wall texture with four distinct display pixels.
pub(super) fn wall_texture() -> SceneTexture {
    SceneTexture {
        name: "wall".to_owned(),
        width: 2,
        height: 2,
        pixels: vec![
            rgba(255, 0, 0, 255),
            rgba(0, 255, 0, 255),
            rgba(0, 0, 255, 255),
            rgba(255, 255, 0, 128),
        ],
        has_alpha: true,
        sampler: TextureSampler::model(),
    }
}

/// Constructs one display-space RGBA pixel.
pub(super) fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Rgba8 {
    Rgba8 {
        red,
        green,
        blue,
        alpha,
    }
}
