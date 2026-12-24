//! Material and actor impact effect spawning helpers.

use igix_mission::ColorRgb;

use crate::definitions::MaterialImpactEffect;
use crate::player::WorldVector;
use crate::systems::breakable::BreakableShard;

use super::super::config::{
    EffectSprite, ExplosionConfig, PARTICLE_MIN_SCREEN_HALF_PIXELS, SmokeFadeMode,
};
use super::super::types::{
    ImpactDecal, ImpactFragment, ModelEffectBasis, ModelEffectDescriptor, SpriteParticle,
    SpriteParticleAlphaState, SpriteParticleTimingState,
};
use super::EffectRuntime;
use crate::random::PseudoRandomState;

/// Recovered raw-unit conversion for material-impact engine constants.
const RAW_UNITS_TO_METRES: f64 = 1.0 / 4096.0;

/// Recovered dust-burst spawn offset along the hit normal (`163.84 * 3` raw).
const IMPACT_DUST_NORMAL_OFFSET_METRES: f64 = 163.84 * 3.0 * RAW_UNITS_TO_METRES;

/// Recovered second dust-particle vertical offset (`163.84 * 0.25` raw).
const IMPACT_DUST_SECOND_OFFSET_METRES: f64 = 163.84 * 0.25 * RAW_UNITS_TO_METRES;

/// Recovered dust billboard base size (`163.84` raw metres).
const IMPACT_DUST_BASE_SIZE: f32 = (163.84 * RAW_UNITS_TO_METRES) as f32;

/// Recovered dust billboard growth per tick (`0.088888891`) converted to per-second growth.
const IMPACT_DUST_SIZE_DELTA: f32 = 0.088_888_891 * 30.0;

/// Recovered dust velocity factor before raw-per-tick to metres-per-second conversion.
const IMPACT_DUST_RAW_VELOCITY_SCALE: f32 = 4096000.0 * 9.259_259_059_035_685e-6;

/// Conversion from recovered raw units per tick to metres per second.
const IMPACT_DUST_RAW_SPEED_TO_MPS: f32 = (30.0 / 4096.0) as f32;

/// Minimum random dust velocity factor (`0.15`).
const IMPACT_DUST_SPEED_MIN: f64 = 0.15;

/// Random dust velocity factor span (`0.75`).
const IMPACT_DUST_SPEED_RANGE: f64 = 0.75;

/// Minimum random dust lifetime in seconds (`0.75`).
const IMPACT_DUST_LIFE_MIN: f64 = 0.75;

/// Random dust lifetime span in seconds (`0.25`).
const IMPACT_DUST_LIFE_RANGE: f64 = 0.25;

/// Recovered dust rotation increment half-spread.
const IMPACT_DUST_ROTATION_SPREAD: f64 = 0.052_359_879_016_876_22;

/// Recovered dust rotation increment base offset.
const IMPACT_DUST_ROTATION_BASE: f64 = 0.012_799_081_392_586_231;

/// Recovered dust sprite RGB value scaled by the primitive `1 / 128` factor.
const IMPACT_DUST_COLOUR_CHANNEL: f32 = 127.0 / 128.0;

/// Recovered dust particle frame delay before life begins decreasing.
const IMPACT_DUST_DELAY_TICKS: u32 = 15;

/// Recovered dust lifetime decay denominator in ticks.
const IMPACT_DUST_LIFETIME_DECAY_TICKS: f32 = 30.0;

/// Recovered secondary Explosion0 initial radius (`0x45000000` raw = 0.5 m).
const IMPACT_BURST_RADIUS_METRES: f32 = 2048.0 / 4096.0;

/// Recovered secondary Explosion0 falloff parameter (`0x46a00000` raw = 5 m).
const IMPACT_BURST_FALLOFF_METRES: f32 = 20480.0 / 4096.0;

/// Recovered `Fragment` task lifetime from the inherited container reference (`0x2d`).
const IMPACT_FRAGMENT_LIFETIME_TICKS: u32 = 0x2d;

/// Recovered `Explosion0` fragment task uniform model scale (`204.8 * 2 / 4096`).
const IMPACT_FRAGMENT_SCALE: f32 = 0.1;

/// Recovered fragment minimum velocity in raw units per 30 Hz tick.
const IMPACT_FRAGMENT_SPEED_MIN_RAW: f64 = 340.0;

/// Recovered fragment velocity span in raw units per 30 Hz tick.
const IMPACT_FRAGMENT_SPEED_RANGE_RAW: f64 = 340.0;

/// Recovered fragment velocity damping per 30 Hz tick (`0.98`).
const IMPACT_FRAGMENT_DAMPING: f64 = 0.98;

/// Recovered fragment burst spin-angle decay per 30 Hz tick (`0.99`).
const IMPACT_FRAGMENT_SPIN_DECAY: f64 = 0.99;

/// Recovered fragment cone half-angle (`0x3f060a92` rad = 30 degrees).
const IMPACT_FRAGMENT_CONE_HALF_ANGLE: f64 = 0.523_598_790_168_762_2;

/// Recovered `Explosion0` fragment gravity scale (`2048 * (0.9 / 4096)`).
const IMPACT_FRAGMENT_GRAVITY_SCALE: f64 = 0.45;

/// Recovered engine gravity raw units per tick squared (`0x4232674f`).
const ENGINE_GRAVITY_RAW_PER_TICK_SQUARED: f64 = 44.600_887_298_583_984;

/// Conversion from raw units per tick to metres per second.
const FRAGMENT_RAW_SPEED_TO_MPS: f64 = 30.0 / 4096.0;

/// Conversion from raw units per tick squared to metres per second squared.
const FRAGMENT_RAW_ACCEL_TO_MPS2: f64 = 900.0 / 4096.0;

impl EffectRuntime {
    /// Spawns one material-driven decal, dust burst, fragment burst and secondary explosion.
    pub fn spawn_material_impact(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        direction: WorldVector,
        effect: &MaterialImpactEffect,
    ) {
        let texture = resolved_decal_texture(effect);

        if !texture.is_empty() && effect.decal_scale > 0.0 {
            self.decals.push(ImpactDecal {
                position,
                normal,
                texture: texture.to_owned(),
                scale: effect.decal_scale,
            });
        }

        if effect.secondary_explosion_enabled {
            self.spawn_secondary_impact_burst(
                position,
                normal,
                direction,
                effect.effect_resource.trim(),
            );
        }

        if effect.dust_enabled {
            self.spawn_impact_dust(position, normal);
        }
    }

    /// Spawns the recovered concrete dust burst gated by an impact block flag.
    fn spawn_impact_dust(&mut self, position: WorldVector, normal: WorldVector) {
        let mut random = impact_random(self.serial);

        self.serial = self.serial.wrapping_add(1);

        if random.bounded(2) == 0 {
            return;
        }

        let first_position =
            position.offset_by(normal.normalized().scale(IMPACT_DUST_NORMAL_OFFSET_METRES));
        let second_position =
            first_position.offset_by(WorldVector::vertical(IMPACT_DUST_SECOND_OFFSET_METRES));
        let speed = (IMPACT_DUST_SPEED_MIN + IMPACT_DUST_SPEED_RANGE * random.next_unit()) as f32
            * IMPACT_DUST_RAW_VELOCITY_SCALE
            * IMPACT_DUST_RAW_SPEED_TO_MPS;
        let life = (IMPACT_DUST_LIFE_MIN + IMPACT_DUST_LIFE_RANGE * random.next_unit()) as f32;
        let first_rotation = impact_dust_rotation(&mut random);
        let second_rotation = impact_dust_rotation(&mut random);

        self.particles.push(impact_dust_particle(
            first_position,
            speed,
            life,
            first_rotation,
        ));
        self.particles.push(impact_dust_particle(
            second_position,
            speed * 1.25,
            life,
            second_rotation,
        ));
    }

    /// Spawns the recovered secondary Explosion0 burst and authored model fragments.
    fn spawn_secondary_impact_burst(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        direction: WorldVector,
        model_name: &str,
    ) {
        let mut random = impact_random(self.serial);

        self.serial = self.serial.wrapping_add(1);

        let fragment_count = random.bounded(3) + 2;
        let config = ExplosionConfig {
            tuning: crate::flow::types_effects::ExplosionTuning {
                radius: IMPACT_BURST_RADIUS_METRES,
                falloff_radius: IMPACT_BURST_FALLOFF_METRES,
                damage_scale: 0.0,
                sound_name: String::new(),
                fragments: fragment_count,
                fireballs: 0,
            },
        };

        self.spawn_explosion(position, &config);

        if !model_name.is_empty() {
            self.spawn_impact_fragments(
                position,
                normal,
                direction,
                model_name,
                fragment_count,
                &mut random,
            );
        }
    }

    /// Spawns recovered `Fragment` model instances for one material impact burst.
    fn spawn_impact_fragments(
        &mut self,
        position: WorldVector,
        normal: WorldVector,
        direction: WorldVector,
        model_name: &str,
        count: u32,
        random: &mut PseudoRandomState,
    ) {
        let outgoing = reflected_direction(direction, normal);
        let spin_angles =
            WorldVector::new(random.next_unit(), random.next_unit(), random.next_unit());

        for _ in 0..count {
            let raw_speed = IMPACT_FRAGMENT_SPEED_MIN_RAW
                + IMPACT_FRAGMENT_SPEED_RANGE_RAW * random.next_unit();
            let speed = raw_speed * FRAGMENT_RAW_SPEED_TO_MPS;
            let orientation = ModelEffectBasis::identity().rotated_radians(
                random.next_unit() * std::f64::consts::TAU,
                random.next_unit() * std::f64::consts::TAU,
                random.next_unit() * std::f64::consts::TAU,
            );
            let velocity = fragment_direction(outgoing, random).scale(speed);

            self.fragments.push(ImpactFragment {
                model_name: model_name.to_owned(),
                position,
                velocity,
                orientation,
                scale: IMPACT_FRAGMENT_SCALE,
                spin_angles,
                remaining_ticks: IMPACT_FRAGMENT_LIFETIME_TICKS,
            });
        }
    }

    /// Spawns moving shard fragments for one destroyed glass or fence placement.
    pub fn spawn_breakable_shards(
        &mut self,
        shards: &[BreakableShard],
        origin: WorldVector,
        basis: ModelEffectBasis,
        impact_point: WorldVector,
        direction: WorldVector,
    ) {
        let mut random = impact_random(self.serial);

        self.serial = self.serial.wrapping_add(1);

        let direction = direction.normalized();

        for shard in shards {
            let offset = WorldVector::new(
                f64::from(shard.local_offset.x),
                f64::from(shard.local_offset.y),
                f64::from(shard.local_offset.z),
            );
            let position = origin.offset_by(basis.rotate(offset));
            let radial = position.minus(impact_point);
            let radial = if radial.length() <= f64::EPSILON {
                direction
            } else {
                radial.normalized()
            };
            let mut heading = radial
                .scale(1.0)
                .offset_by(direction.scale(0.8))
                .offset_by(WorldVector::vertical(0.35));

            if heading.length() <= f64::EPSILON {
                heading = direction;
            }

            let speed = 1.6 + random.next_unit() * 2.2;
            let spin = WorldVector::new(
                (random.next_unit() - 0.5) * 0.6,
                (random.next_unit() - 0.5) * 0.6,
                (random.next_unit() - 0.5) * 0.6,
            );

            self.fragments.push(ImpactFragment {
                model_name: shard.model_name.clone(),
                position,
                velocity: heading.normalized().scale(speed),
                orientation: basis,
                scale: 1.0,
                spin_angles: spin,
                remaining_ticks: IMPACT_FRAGMENT_LIFETIME_TICKS,
            });
        }
    }

    /// Advances the authored fragment burst and publishes transient model descriptors.
    pub fn advance_impact_fragments(&mut self, delta_seconds: f64) {
        if self.fragments.is_empty() {
            self.fragment_tick_remainder = 0.0;

            return;
        }

        self.fragment_tick_remainder += delta_seconds * 30.0;

        let ticks = self.fragment_tick_remainder.floor() as u32;

        self.fragment_tick_remainder -= f64::from(ticks);

        for _ in 0..ticks {
            for fragment in &mut self.fragments {
                step_impact_fragment(fragment);
            }

            self.fragments
                .retain(|fragment| fragment.remaining_ticks > 0);
        }
    }

    /// Builds renderer-facing descriptors for active material impact fragments.
    #[must_use]
    pub fn fragment_model_descriptors(&self) -> Vec<ModelEffectDescriptor> {
        self.fragments
            .iter()
            .map(|fragment| ModelEffectDescriptor {
                model_name: fragment.model_name.clone(),
                position: fragment.position,
                basis: fragment.orientation,
                scale: fragment.scale,
            })
            .collect()
    }

    /// Spawns the authored material decal for a non-surface target hit.
    ///
    /// Bone/actor hits skip the surface-only dust and secondary Explosion0
    /// paths but may still carry an authored material decal texture.
    pub fn spawn_actor_impact(
        &mut self,
        position: WorldVector,
        material: Option<&MaterialImpactEffect>,
    ) {
        let Some(effect) = material else {
            return;
        };

        let texture = resolved_decal_texture(effect);

        if texture.is_empty() || effect.decal_scale <= 0.0 {
            return;
        }

        self.decals.push(ImpactDecal {
            position,
            normal: WorldVector::vertical(1.0),
            texture: texture.to_owned(),
            scale: effect.decal_scale,
        });
    }
}

/// Resolves the final surface-miss impact texture from a material block.
fn resolved_decal_texture(effect: &MaterialImpactEffect) -> &str {
    let secondary = effect.secondary_texture.trim();

    if secondary.is_empty() {
        effect.decal_texture.trim()
    } else {
        secondary
    }
}

/// Reflects an incoming shot direction about one surface normal.
fn reflected_direction(incoming: WorldVector, normal: WorldVector) -> WorldVector {
    let normal = normal.normalized();
    let incoming = incoming.normalized();

    if normal.length() <= f64::EPSILON {
        return incoming;
    }

    if incoming.length() <= f64::EPSILON {
        return normal;
    }

    incoming
        .offset_by(normal.scale(-2.0 * incoming.dot(normal)))
        .normalized()
}

/// Samples one fragment direction inside the recovered impact cone.
fn fragment_direction(outgoing: WorldVector, random: &mut PseudoRandomState) -> WorldVector {
    let axis = if outgoing.length() <= f64::EPSILON {
        WorldVector::Y_AXIS
    } else {
        outgoing
    };
    let helper = if axis.y.abs() < 0.9 {
        WorldVector::Y_AXIS
    } else {
        WorldVector::Z_AXIS
    };
    let right = axis.cross(helper).normalized();
    let up = right.cross(axis).normalized();
    let azimuth = random.next_unit() * std::f64::consts::TAU;
    let tilt = random.next_unit() * IMPACT_FRAGMENT_CONE_HALF_ANGLE;
    let side = right
        .scale(azimuth.cos() * tilt.sin())
        .offset_by(up.scale(azimuth.sin() * tilt.sin()));

    axis.scale(tilt.cos()).offset_by(side).normalized()
}

/// Advances one recovered simulation tick of a material impact fragment.
fn step_impact_fragment(fragment: &mut ImpactFragment) {
    if fragment.remaining_ticks == 0 {
        return;
    }

    let gravity_per_tick = IMPACT_FRAGMENT_GRAVITY_SCALE
        * ENGINE_GRAVITY_RAW_PER_TICK_SQUARED
        * IMPACT_FRAGMENT_DAMPING
        * FRAGMENT_RAW_ACCEL_TO_MPS2
        / 30.0;

    fragment.remaining_ticks -= 1;
    fragment.velocity = fragment.velocity.scale(IMPACT_FRAGMENT_DAMPING);
    fragment.velocity.y -= gravity_per_tick;
    fragment.position = fragment
        .position
        .offset_by(fragment.velocity.scale(1.0 / 30.0));
    fragment.spin_angles = fragment.spin_angles.scale(IMPACT_FRAGMENT_SPIN_DECAY);
    fragment.orientation = fragment.orientation.rotated_radians(
        fragment.spin_angles.x,
        fragment.spin_angles.y,
        fragment.spin_angles.z,
    );
}

/// Seeds one deterministic impact random stream from the effect serial.
fn impact_random(serial: u64) -> PseudoRandomState {
    let seed = (serial as u32).wrapping_mul(0x9e37_79b9).rotate_left(13) ^ 0x5bd1_e995;

    PseudoRandomState::seeded(seed)
}

/// Samples the recovered dust rotation increment as radians per second.
fn impact_dust_rotation(random: &mut PseudoRandomState) -> f32 {
    let value = random.next_unit();

    ((((value - 0.5) + (value - 0.5)) * IMPACT_DUST_ROTATION_SPREAD + IMPACT_DUST_ROTATION_BASE)
        * 30.0) as f32
}

/// Builds one concrete-dust sprite particle from recovered engine parameters.
fn impact_dust_particle(
    position: WorldVector,
    speed: f32,
    life_seconds: f32,
    rotation_speed: f32,
) -> SpriteParticle {
    let fade_ticks = ((life_seconds * IMPACT_DUST_LIFETIME_DECAY_TICKS).ceil() as u32).max(1);
    let life_ticks = IMPACT_DUST_DELAY_TICKS.saturating_add(fade_ticks);
    let alpha = life_seconds.clamp(0.0, 1.0);

    SpriteParticle {
        timing_state: SpriteParticleTimingState {
            emitter_id: -1,
            age_ticks: 0,
            age_fraction: 0.0,
            hold_ticks: IMPACT_DUST_DELAY_TICKS,
            fade_ticks,
            life_ticks,
            frame: 0,
            size: IMPACT_DUST_BASE_SIZE,
            base_size: IMPACT_DUST_BASE_SIZE,
            size_delta: IMPACT_DUST_SIZE_DELTA,
            rotation: 0.0,
            rotation_speed,
        },
        position,
        velocity: WorldVector::vertical(f64::from(speed)),
        sprite: EffectSprite::ConcreteDust,
        colour: ColorRgb {
            red: IMPACT_DUST_COLOUR_CHANNEL,
            green: IMPACT_DUST_COLOUR_CHANNEL,
            blue: IMPACT_DUST_COLOUR_CHANNEL,
        },
        fade_mode: SmokeFadeMode::Alpha,
        alpha_state: SpriteParticleAlphaState {
            base_alpha: alpha,
            alpha,
        },
        min_screen_half_pixels: Some(PARTICLE_MIN_SCREEN_HALF_PIXELS),
    }
}
