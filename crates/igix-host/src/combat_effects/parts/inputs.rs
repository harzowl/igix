//! Authored input records for sprite effect part builders.

use igix_gameplay::ColorRgb;
use igix_gameplay::player::WorldVector;
use igix_gameplay::systems::{EffectSprite, SmokeFadeMode};

/// Input values for one authored sprite descriptor.
pub(super) struct SpritePartInput {
    /// World-space billboard centre in metres.
    pub(super) billboard_position: WorldVector,

    /// Authored sprite resource selected by the task.
    pub(super) sprite_kind: EffectSprite,

    /// Optional descriptor frame hint for multi-frame art.
    pub(super) frame_hint: usize,

    /// Elapsed particle age used for frame advancement.
    pub(super) particle_age: u32,

    /// Current billboard side length in metres.
    pub(super) billboard_size: f32,

    /// Screen-space clockwise rotation in radians.
    pub(super) screen_rotation: f32,

    /// Blended particle opacity in 0..=1.
    pub(super) opacity: f32,

    /// Authored RGB tint applied to the sprite material.
    pub(super) tint: ColorRgb,

    /// Authored fade mode selecting the blend state.
    pub(super) fade: SmokeFadeMode,
}
