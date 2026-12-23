//! Authored effect configurations and recovered engine effect constants.

use igix_mission::ColorRgb;

/// Recovered visible lifetime for one fired-shot tracer in 30 Hz ticks.
///
/// The gun-shot shot update allocates an inline projectile and the post-update
/// pass projects it and clears its remaining lifetime; the following update
/// removes the zero-lifetime entry before rendering again. One update tick is
/// therefore the visible segment lifetime.
pub const RECOVERED_TRACER_VISIBLE_TICKS: u32 = 1;

/// Recovered `FireBall` effect lifetime in 30 Hz ticks.
///
/// `TriggerExplosionBurst` creates each fireball with parameter `0x4b` (75)
/// stored as both its lifetime counter and animation frame denominator.
pub const RECOVERED_FIREBALL_LIFETIME_TICKS: u32 = 0x4b;

/// Recovered `InitializeMissileTrailEffect` particle-pool capacity.
pub const RECOVERED_MISSILE_TRAIL_CAPACITY: usize = 2000;

/// Recovered missile trail initial alpha range low bound.
pub(super) const MISSILE_TRAIL_ALPHA_MIN: f32 = 0.15;

/// Recovered missile trail initial alpha random range.
pub(super) const MISSILE_TRAIL_ALPHA_RANGE: f32 = 0.3;

/// Recovered missile trail lifetime random low factor of loaded duration.
pub(super) const MISSILE_TRAIL_LIFE_FACTOR_MIN: f32 = 0.6;

/// Recovered missile trail lifetime random range around the loaded duration.
pub(super) const MISSILE_TRAIL_LIFE_FACTOR_RANGE: f32 = 0.3;

/// Recovered missile trail spin increment per tick random amplitude.
pub(super) const MISSILE_TRAIL_SPIN_STEP: f32 = 0.037_699_114;

/// Recovered missile trail particle delay in ticks per loaded duration second.
pub(super) const MISSILE_TRAIL_DELAY_TICKS_PER_SECOND: f32 = 3.0;

/// Recovered missile trail RGB channel literal normalized by the 1/128
/// primitive colour scale in `SetPrimitiveVertex`.
pub(super) const MISSILE_TRAIL_COLOUR_CHANNEL: f32 = 12.7 / 128.0;

/// Recovered missile trail grey tint from `InitializeMissileTrailEffect`.
pub(super) const MISSILE_TRAIL_COLOUR: ColorRgb = ColorRgb {
    red: MISSILE_TRAIL_COLOUR_CHANNEL,
    green: MISSILE_TRAIL_COLOUR_CHANNEL,
    blue: MISSILE_TRAIL_COLOUR_CHANNEL,
};

/// Recovered M203 emitter sprite resource (`smoke1.spr`).
pub(super) const M203_TRAIL_SPRITE: EffectSprite = EffectSprite::SmokeSpriteOne;

/// Recovered M203 particle delay in 30 Hz ticks (`SpawnParticleRecord` delay 7).
pub(super) const M203_TRAIL_DELAY_TICKS: u32 = 7;

/// Recovered M203 particle life-decay denominator (`lifetimeTicks = 7`).
pub(super) const M203_TRAIL_LIFE_DECAY_TICKS: f32 = 7.0;

/// Recovered M203 random particle lifetime base (`(rand + 1) * 0.35`).
pub(super) const M203_TRAIL_LIFE_BASE_SECONDS: f32 = 0.35;

/// Recovered M203 particle horizontal velocity base in raw units per tick.
pub(super) const M203_TRAIL_VELOCITY_BASE_RAW: f64 = 0.15;

/// Recovered M203 particle horizontal velocity random span in raw units per tick.
pub(super) const M203_TRAIL_VELOCITY_RANGE_RAW: f64 = 0.75;

/// Recovered M203 random rotation spread in radians per tick.
pub(super) const M203_TRAIL_ROTATION_SPREAD: f64 = 0.052_359_879_016_876_22;

/// Recovered M203 base rotation step in radians per tick.
pub(super) const M203_TRAIL_ROTATION_BASE: f64 = 0.012_799_081_392_586_231;

/// Recovered M203 particle colour channel before the 1/128 primitive scale.
pub(super) const M203_TRAIL_COLOUR_RAW: f32 = 614.4;

/// Recovered M203 maximum primitive colour channel after 1/128 scaling.
pub(super) const M203_TRAIL_PEAK_CHANNEL: f32 = M203_TRAIL_COLOUR_RAW / 128.0;

/// Recovered minimum projected particle half-size in pixels.
///
/// `Particle2DDynCubeObjEventHandler4` clamps every sprite billboard's
/// projected half-extent to at least `0.5` pixels.
pub(super) const PARTICLE_MIN_SCREEN_HALF_PIXELS: f32 = 0.5;

/// Recovered M203 minimum projected particle half-size in pixels.
pub(super) const M203_TRAIL_MIN_SCREEN_HALF_PIXELS: f32 = PARTICLE_MIN_SCREEN_HALF_PIXELS;

/// Raw project units per metre.
pub(super) const M203_RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Sprite resource selected by authored `Smoke.Sprite index` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectSprite {
    /// `fireball.spr`, selected by sprite index 0.
    Fireball,

    /// `blood1.spr`, selected by sprite index 1.
    Blood,

    /// `smoke2.spr`, selected by sprite index 2.
    SmokeSpriteTwo,

    /// `smoke1.spr`, selected by sprite index 3.
    SmokeSpriteOne,

    /// `concrete1.spr`, selected by the recovered material impact dust burst.
    ConcreteDust,
}

/// Every sprite resource selected by authored smoke and effect payloads.
pub const EFFECT_SPRITES: [EffectSprite; 5] = [
    EffectSprite::Fireball,
    EffectSprite::Blood,
    EffectSprite::SmokeSpriteTwo,
    EffectSprite::SmokeSpriteOne,
    EffectSprite::ConcreteDust,
];

impl EffectSprite {
    /// Resolves one authored `Smoke` sprite index.
    #[must_use]
    pub fn from_smoke_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::Fireball),
            1 => Some(Self::Blood),
            2 => Some(Self::SmokeSpriteTwo),
            3 => Some(Self::SmokeSpriteOne),
            _ => None,
        }
    }

    /// Resolves one authored sprite resource file name.
    #[must_use]
    pub fn from_file_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "fireball.spr" => Some(Self::Fireball),
            "blood1.spr" => Some(Self::Blood),
            "smoke2.spr" => Some(Self::SmokeSpriteTwo),
            "smoke1.spr" => Some(Self::SmokeSpriteOne),
            "concrete1.spr" => Some(Self::ConcreteDust),
            _ => None,
        }
    }

    /// Returns the archive resource file name for this sprite.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Fireball => "fireball.spr",
            Self::Blood => "blood1.spr",
            Self::SmokeSpriteTwo => "smoke2.spr",
            Self::SmokeSpriteOne => "smoke1.spr",
            Self::ConcreteDust => "concrete1.spr",
        }
    }
}

/// Authored `Smoke.Fade Mode` values selecting particle fade blending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmokeFadeMode {
    /// Fade alpha with normal source-alpha blending (authored code 0).
    Alpha,

    /// Fade RGB scale with additive blending (authored code 1).
    Additive,

    /// Fade RGB scale with multiplicative/darkening blending (authored code 2).
    Darkening,
}

impl SmokeFadeMode {
    /// Resolves one authored integer fade mode, rejecting unknown values.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(Self::Alpha),
            1 => Some(Self::Additive),
            2 => Some(Self::Darkening),
            _ => None,
        }
    }

    /// Returns the authored integer code.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Alpha => 0,
            Self::Additive => 1,
            Self::Darkening => 2,
        }
    }
}

/// Smoke particle count, size and size-change tuning.
#[derive(Debug, Clone, PartialEq)]
pub struct SmokeParticle {
    /// Maximum simultaneously active particles.
    pub particle_count: usize,

    /// Initial billboard half-extent in metres.
    ///
    /// `Particle2DDynCubeObjEventHandler4` projects this value as the card's
    /// screen-space half-extent, so the full card side is twice this size.
    pub particle_size: f32,

    /// Per-second billboard growth factor.
    pub particle_size_delta: f32,
}

/// Smoke maximum launch angle, velocity and rotation speed.
#[derive(Debug, Clone, PartialEq)]
pub struct SmokeMax {
    /// Maximum random cone spread in radians.
    pub max_random_angle: f32,

    /// Maximum particle velocity.
    pub max_velocity: f32,

    /// Maximum screen rotation speed.
    pub max_rotation_speed: f32,
}

/// Smoke minimum velocity and rotation speed.
#[derive(Debug, Clone, PartialEq)]
pub struct SmokeMin {
    /// Minimum particle velocity.
    pub min_velocity: f32,

    /// Minimum screen rotation speed.
    pub min_rotation_speed: f32,
}

/// Smoke colour, radius, lifetime, fade and emission tuning.
#[derive(Debug, Clone, PartialEq)]
pub struct SmokeCore {
    /// Cone alpha orientation angle in radians.
    pub alpha: f32,

    /// Cone gamma orientation angle in radians.
    pub gamma: f32,

    /// Disc spawn radius in metres.
    pub radius: f32,

    /// Hold delay in seconds.
    pub life_time: f32,

    /// Linear fade duration in seconds.
    pub fade_time: f32,

    /// Initial particle intensity/alpha.
    pub intensity: f32,

    /// Initial emission factor in particles per 30 Hz tick.
    pub initial_generate_factor: f32,

    /// Whether particles follow emitter movement.
    pub move_particles: bool,
}

/// Fully authored smoke emitter configuration from one `Smoke` task.
#[derive(Debug, Clone, PartialEq)]
pub struct SmokeConfig {
    /// Smoke colour, radius, lifetime, fade and emission tuning.
    pub smoke_core: SmokeCore,

    /// Smoke particle count, size and size-change tuning.
    pub smoke_particle: SmokeParticle,

    /// Smoke maximum launch angle, velocity and rotation speed.
    pub smoke_max: SmokeMax,

    /// Smoke minimum velocity and rotation speed.
    pub smoke_min: SmokeMin,

    /// Authored RGB tint.
    pub colour: ColorRgb,

    /// Fade/blending mode.
    pub fade_mode: SmokeFadeMode,

    /// Authored effect sprite selection.
    pub sprite: EffectSprite,
}

/// Loaded direct-missile trail configuration resolved from the physics payload.
#[derive(Debug, Clone, PartialEq)]
pub struct MissileTrailConfig {
    /// Authored smoke sprite selected by the missile payload.
    pub sprite: EffectSprite,

    /// Authored number of 30 Hz update ticks that emit trail particles (+0x120).
    pub emission_ticks: f32,

    /// Authored tick interval between trail emission updates (+0x134 rounded).
    pub emit_interval_ticks: u32,

    /// Authored trail sample spacing in metres per 30 Hz tick (+0x12c).
    pub sample_spacing_metres: f32,

    /// Authored initial billboard size in metres (+0x12c).
    pub base_size_metres: f32,

    /// Authored maximum billboard size in metres (+0x130).
    pub max_size_metres: f32,

    /// Authored trail duration in seconds (+0x138).
    pub duration_seconds: f32,
}

impl MissileTrailConfig {
    /// Computes per-second size growth matching the recovered particle task.
    #[must_use]
    pub fn growth_per_second(&self) -> f32 {
        if self.base_size_metres <= 0.0 || self.duration_seconds <= 0.0 {
            return 0.0;
        }

        (self.max_size_metres / self.base_size_metres - 1.0) / self.duration_seconds
    }
}

/// Authored explosion budget and presentation configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionConfig {
    /// Shared explosion tuning fields.
    pub tuning: crate::flow::types_effects::ExplosionTuning,
}
