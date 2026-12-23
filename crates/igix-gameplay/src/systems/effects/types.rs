//! Renderer-facing and runtime effect state records.

use igix_mission::ColorRgb;

use super::config::{EffectSprite, SmokeFadeMode};
use crate::player::WorldVector;

/// Sprite particle emitter, lifetime, frame, size and rotation timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteParticleTimingState {
    /// Owning emitter task id, or `-1` for engine trail smoke.
    pub emitter_id: i32,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Hold ticks before fade begins.
    pub hold_ticks: u32,

    /// Fade duration ticks after hold.
    pub fade_ticks: u32,

    /// Total lifetime ticks.
    pub life_ticks: u32,

    /// Sprite frame index.
    pub frame: usize,

    /// Current world size in metres.
    pub size: f32,

    /// Authored base size in metres.
    pub base_size: f32,

    /// Per-second size growth factor.
    pub size_delta: f32,

    /// Screen rotation angle in radians.
    pub rotation: f32,

    /// Screen rotation speed in radians per second.
    pub rotation_speed: f32,
}

/// Sprite particle base and current alpha values.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteParticleAlphaState {
    /// Initial authored particle alpha.
    pub base_alpha: f32,

    /// Blended alpha in 0..=1 derived from hold/fade lifetime.
    pub alpha: f32,
}

/// One billboard sprite particle record.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteParticle {
    /// Sprite particle emitter, lifetime, frame, size and rotation timeline.
    pub timing_state: SpriteParticleTimingState,

    /// World position in metres.
    pub position: WorldVector,

    /// Velocity in metres per second.
    pub velocity: WorldVector,

    /// Authored sprite resource selection.
    pub sprite: EffectSprite,

    /// Authored RGB tint.
    pub colour: ColorRgb,

    /// Authored fade mode.
    pub fade_mode: SmokeFadeMode,

    /// Sprite particle base and current alpha values.
    pub alpha_state: SpriteParticleAlphaState,

    /// Optional minimum projected billboard half-size in screen pixels.
    pub min_screen_half_pixels: Option<f32>,
}

/// Elapsed and total lifetime timing for one explosion burst.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionBurstTiming {
    /// Elapsed ticks since detonation.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total burst duration ticks.
    pub duration_ticks: u32,
}

/// One explosion fireball/fragment burst state.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionBurst {
    /// Burst origin in metres.
    pub position: WorldVector,

    /// Burst radius in metres.
    pub radius: f32,

    /// Falloff radius in metres.
    pub falloff_radius: f32,

    /// Explosion damage scale.
    pub damage_scale: f32,

    /// Authored horizontal effect scale in metres.
    pub horizontal_scale: f32,

    /// Authored vertical effect scale in metres.
    pub vertical_scale: f32,

    /// Elapsed and total lifetime timing.
    pub timing: ExplosionBurstTiming,

    /// Remaining fragment spawn budget.
    pub fragments_left: u32,

    /// Authored fireball count.
    pub fireballs: u32,

    /// Remaining fireball spawn budget.
    pub fireballs_left: u32,

    /// Authored explosion sound name.
    pub sound_name: String,
}

/// One short-lived fired-shot tracer segment.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotTracer {
    /// World-space ray start.
    pub start: WorldVector,

    /// World-space ray end or impact point.
    pub end: WorldVector,

    /// Authored tracer start RGB colour in 0..=1.
    pub start_colour: ColorRgb,

    /// Authored tracer end RGB colour in 0..=1.
    pub end_colour: ColorRgb,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total tracer lifetime ticks.
    pub life_ticks: u32,

    /// Blended alpha in 0..=1 derived from remaining lifetime fraction.
    pub alpha: f32,
}

/// Material lookup key and display name carried by an impact burst descriptor.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurstMaterial {
    /// Resolved material index when the hit struck a material surface.
    pub material_index: Option<usize>,

    /// Resolved material display name when available.
    pub material_name: Option<String>,
}

/// Impact burst decal texture and scale.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurstDecal {
    /// Authored decal texture resource name.
    pub decal_texture: String,

    /// Authored decal scale in metres.
    pub decal_scale: f32,
}

/// Impact burst age ticks and fraction.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurstAge {
    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,
}

/// Impact burst lethality, resources, sound, duration and radius.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurstCore {
    /// Whether the hit killed its target.
    pub lethal: bool,

    /// Authored secondary texture resource name.
    pub secondary_texture: String,

    /// Authored material effect resource name.
    pub effect_resource: String,

    /// Selected material impact sound name.
    pub sound_name: Option<String>,

    /// Total impact lifetime ticks.
    pub duration_ticks: u32,

    /// Maximum impact flash radius in metres.
    pub radius: f32,
}

/// One short-lived impact flash at a hit point.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBurst {
    /// Impact world position.
    pub position: WorldVector,

    /// Impact surface normal.
    pub normal: WorldVector,

    /// Impact burst lethality, resources, sound, duration and radius.
    pub core: ImpactBurstCore,

    /// Material lookup key and display name carried by an impact burst descriptor.
    pub material: ImpactBurstMaterial,

    /// Material QMaterial display-space RGB tint.
    pub colour: ColorRgb,

    /// Impact burst decal texture and scale.
    pub decal: ImpactBurstDecal,

    /// Impact burst age ticks and fraction.
    pub age: ImpactBurstAge,
}

/// One material-driven bullet-hole or dent decal lifetime record.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactDecal {
    /// Decal world position.
    pub position: WorldVector,

    /// Hit surface normal.
    pub normal: WorldVector,

    /// Authored decal texture resource name.
    pub texture: String,

    /// Authored decal scale in metres.
    pub scale: f32,

    /// Elapsed lifetime ticks.
    pub age_ticks: u32,

    /// Fractional elapsed tick awaiting integer lifetime publication.
    pub age_fraction: f32,

    /// Total decal lifetime ticks.
    pub life_ticks: u32,
}

/// Orthonormal model axis basis carried by transient model effect descriptors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelEffectBasis {
    /// World direction of the model-local right axis.
    pub right: WorldVector,

    /// World direction of the model-local up axis.
    pub up: WorldVector,

    /// World direction of the model-local back axis.
    pub back: WorldVector,
}

impl ModelEffectBasis {
    /// Builds the identity model basis with unit local axes.
    #[must_use]
    pub const fn identity() -> Self {
        Self {
            right: WorldVector::X_AXIS,
            up: WorldVector::Y_AXIS,
            back: WorldVector::Z_AXIS,
        }
    }

    /// Builds the renderer camera basis matching a look direction.
    #[must_use]
    pub fn from_direction(direction: WorldVector) -> Self {
        let forward = direction.normalized();
        let forward = if forward.length() <= f64::EPSILON {
            WorldVector::Z_AXIS
        } else {
            forward
        };
        let right = forward.cross(WorldVector::Y_AXIS).normalized();
        let right = if right.length() <= f64::EPSILON {
            WorldVector::X_AXIS.scale(-1.0)
        } else {
            right
        };
        let up = right.cross(forward);

        Self {
            right,
            up,
            back: forward.scale(-1.0),
        }
    }

    /// Builds a basis rotated by Euler angles expressed in degrees.
    #[must_use]
    pub fn rotated(self, x: f64, y: f64, z: f64) -> Self {
        Self {
            right: rotate_euler_degrees(self.right, x, y, z),
            up: rotate_euler_degrees(self.up, x, y, z),
            back: rotate_euler_degrees(self.back, x, y, z),
        }
    }

    /// Rotates one vector from model-local axes into world axes.
    #[must_use]
    pub fn rotate(self, value: WorldVector) -> WorldVector {
        self.right
            .scale(value.x)
            .offset_by(self.up.scale(value.y))
            .offset_by(self.back.scale(value.z))
    }
}

/// Rotates one vector by Euler degrees in X, Y, Z order.
fn rotate_euler_degrees(value: WorldVector, x: f64, y: f64, z: f64) -> WorldVector {
    let (sin_x, cos_x) = x.to_radians().sin_cos();
    let (sin_y, cos_y) = y.to_radians().sin_cos();
    let (sin_z, cos_z) = z.to_radians().sin_cos();
    let y1 = value.y * cos_x - value.z * sin_x;
    let z1 = value.y * sin_x + value.z * cos_x;
    let x2 = value.x * cos_y + z1 * sin_y;
    let z2 = -value.x * sin_y + z1 * cos_y;
    let x3 = x2 * cos_z - y1 * sin_z;
    let y3 = x2 * sin_z + y1 * cos_z;

    WorldVector::new(x3, y3, z2)
}

/// One transient world-space model instance emitted by gameplay effects.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelEffectDescriptor {
    /// Authored model stem selecting the loaded effect model.
    pub model_name: String,

    /// Render-local world position in metres.
    pub position: WorldVector,

    /// World-space model axis basis.
    pub basis: ModelEffectBasis,
}

/// Current, base and growth values for one sprite billboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteSizeState {
    /// Current world size in metres.
    pub current: f32,

    /// Authored base billboard size in metres.
    pub base: f32,

    /// Authored per-second billboard size growth factor.
    pub delta: f32,
}

/// Renderer-facing effect draw descriptor.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectDescriptor {
    /// Billboard sprite particle descriptor.
    Sprite {
        /// Particle world position.
        position: WorldVector,

        /// Authored sprite resource selection.
        sprite: EffectSprite,

        /// Authored sprite frame hint from the effect task.
        frame: usize,

        /// Current, base and growth billboard size values.
        size: SpriteSizeState,

        /// Elapsed particle age in 30 Hz ticks for sprite-frame selection.
        age_ticks: u32,

        /// Total particle lifetime in 30 Hz ticks.
        life_ticks: u32,

        /// Screen rotation angle in radians.
        rotation: f32,

        /// Blended alpha in 0..=1.
        alpha: f32,

        /// Authored RGB tint.
        colour: ColorRgb,

        /// Authored fade mode.
        fade_mode: SmokeFadeMode,

        /// Optional minimum projected billboard half-size in screen pixels.
        min_screen_half_pixels: Option<f32>,
    },

    /// Expanding textured fireball descriptor.
    Explosion {
        /// Burst world position.
        position: WorldVector,

        /// Current normalized expansion in 0..=1.
        expansion: f32,

        /// Source radius in metres.
        radius: f32,

        /// Falloff radius in metres.
        falloff_radius: f32,

        /// Authored horizontal effect scale in metres.
        horizontal_scale: f32,

        /// Authored vertical effect scale in metres.
        vertical_scale: f32,

        /// Authored damage scale.
        damage_scale: f32,

        /// Authored fireball count.
        fireballs: u32,

        /// Remaining fireball budget.
        fireballs_left: u32,
    },

    /// Fired-shot tracer line descriptor.
    Tracer {
        /// Ray start position.
        start: WorldVector,

        /// Ray end or impact position.
        end: WorldVector,

        /// Authored start colour in 0..=1.
        start_colour: ColorRgb,

        /// Authored end colour in 0..=1.
        end_colour: ColorRgb,

        /// Remaining alpha in 0..=1.
        alpha: f32,
    },

    /// Hit-point flash descriptor.
    Impact {
        /// Impact world position.
        position: WorldVector,

        /// Surface normal.
        normal: WorldVector,

        /// Whether the hit was lethal.
        lethal: bool,

        /// Authored effect resource name.
        effect_resource: String,

        /// Current normalized expansion in 0..=1.
        expansion: f32,

        /// Maximum flash radius in metres.
        radius: f32,

        /// Resolved material table index.
        material_index: Option<usize>,

        /// Resolved material display name.
        material_name: Option<String>,

        /// Authored QMaterial display-space tint.
        colour: ColorRgb,

        /// Authored decal texture name.
        decal_texture: String,

        /// Authored decal scale in metres.
        decal_scale: f32,
    },

    /// Material-driven bullet-hole/dent decal descriptor.
    Decal {
        /// Decal world position.
        position: WorldVector,

        /// Surface normal.
        normal: WorldVector,

        /// Authored decal texture name.
        texture: String,

        /// Authored decal scale in metres.
        scale: f32,

        /// Remaining alpha in 0..=1.
        alpha: f32,
    },
}
