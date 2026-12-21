//! Authored input records for sprite and impact effect part builders.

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

/// Input values for one impact flash descriptor.
pub(super) struct ImpactPartInput {
    /// Impact world position.
    pub(super) position: WorldVector,

    /// Hit surface normal.
    pub(super) normal: WorldVector,

    /// Whether the hit killed its target.
    pub(super) lethal: bool,

    /// Authored decal texture name.
    pub(super) decal_texture: String,

    /// Authored decal scale in metres.
    pub(super) decal_scale: f32,

    /// Normalized impact expansion in 0..=1.
    pub(super) expansion: f32,

    /// Maximum impact flash radius in metres.
    pub(super) radius: f32,

    /// Authored material tint.
    pub(super) colour: ColorRgb,
}
