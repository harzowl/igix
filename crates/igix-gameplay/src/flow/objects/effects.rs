//! Loaded smoke, weather, mine-field and shared explosion behavior.

use super::init::{
    field_bool, field_color, field_expression, field_float, field_int, field_position, field_text,
    required_text,
};
use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::flow::types::ExplosionSpec;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;
use crate::systems::{EffectSprite, SmokeConfig, SmokeFadeMode};
use igix_core::EnginePosition;

/// Weather alpha fade progress per real second (1/60 step at the 30 Hz task rate).
pub(in crate::flow) const WEATHER_FADE_RATE_PER_SECOND: f64 = 0.5;

/// Mutable smoke emitter accumulation state for one `Smoke` task.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct SmokeState {
    /// Complete authored emitter configuration.
    pub(in crate::flow) config: SmokeConfig,

    /// Emission-factor accumulator in 30-per-particle units.
    pub(in crate::flow) accumulator: f64,

    /// Fractional 30 Hz task ticks awaiting smoke update.
    pub(in crate::flow) tick_remainder: f64,

    /// Render-local emitter position used for movement deltas.
    pub(in crate::flow) last_position: WorldVector,
}

/// Mutable weather fade state for one `RainEffect` task.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct RainState {
    /// Shared weather tuning and fade state.
    pub(in crate::flow) overlay: crate::flow::types_effects::WeatherOverlay,
}

/// Mutable detonation schedule and position for one `MineField` task.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct MineFieldState {
    /// Embedded explosion fields from the `MineField` task.
    pub(in crate::flow) spec: ExplosionSpec,

    /// Render-local authored field position.
    pub(in crate::flow) position: WorldVector,

    /// Task id used for nearby explosion placement/chaining.
    pub(in crate::flow) explode_close_to_task_id: i32,

    /// Repeat interval between explosions in seconds, or negative for once.
    pub(in crate::flow) interval_seconds: f32,

    /// Whether explosion positions snap to the ground.
    pub(in crate::flow) snap_to_ground: bool,

    /// Remaining ticks before the next explosion, when armed.
    pub(in crate::flow) countdown_ticks: Option<i64>,

    /// Whether at least one detonation has occurred.
    pub(in crate::flow) triggered: bool,

    /// Whether a one-shot field has finished its schedule.
    pub(in crate::flow) finished: bool,
}

/// Reads one required task field through the named field reader.
fn require_float(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<f32, GameplayError> {
    field_float(record, field).ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one required integer task field or fails closed.
fn require_int(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<i32, GameplayError> {
    field_int(record, field).ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one required boolean task field or fails closed.
fn require_bool(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<bool, GameplayError> {
    field_bool(record, field).ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one required colour task field or fails closed.
fn require_color(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<igix_mission::ColorRgb, GameplayError> {
    field_color(record, field).ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one required expression platform string or fails closed.
fn require_expression(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<String, GameplayError> {
    field_expression(record, field)
        .ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one expression field allowing a plain text fallback.
fn require_textual_expression(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
) -> Result<String, GameplayError> {
    field_expression(record, field)
        .or_else(|| field_text(record, field))
        .ok_or_else(|| GameplayError::missing_field(record, type_name, field))
}

/// Reads one required position field and converts it to render-local space.
fn require_local_position(
    record: &GameplayTaskRecord,
    type_name: &str,
    origin_engine: EnginePosition,
) -> Result<WorldVector, GameplayError> {
    let position = field_position(record, "Position")
        .ok_or_else(|| GameplayError::missing_field(record, type_name, "Position"))?;

    Ok(position.object_to_local(origin_engine))
}

/// Task type name and render-local emitter position shared by emitter loaders.
struct LocalEmitter<'a> {
    /// Projected task type name used to build missing-field diagnostics.
    type_name: &'a str,

    /// Render-local emitter position in gameplay metres.
    position: WorldVector,
}

/// Field names selecting the authored explosion parameters.
struct ExplosionFieldNames<'a> {
    /// Task field name holding the shared owner damage scale, when declared.
    shared_damage_scale: Option<&'a str>,

    /// Task field name holding the explosion radius.
    radius: &'a str,

    /// Task field name holding the linear falloff radius.
    falloff_radius: &'a str,

    /// Task field name holding the explosion damage scale.
    damage_scale: &'a str,

    /// Task field name holding the detonation delay in seconds.
    delay: &'a str,

    /// Task field name holding the fragment count.
    fragments: &'a str,

    /// Task field name holding the fireball count.
    fireballs: &'a str,

    /// Task field name holding the sound definition token.
    sound: &'a str,
}

/// Reads the task type name and render-local position shared by emitter tasks.
fn local_position_and_name(
    record: &GameplayTaskRecord,
    origin_engine: EnginePosition,
) -> Result<LocalEmitter<'_>, GameplayError> {
    let type_name = record.type_name.as_str();
    let position = require_local_position(record, type_name, origin_engine)?;

    Ok(LocalEmitter {
        type_name,
        position,
    })
}

impl SmokeState {
    /// Loads every required `Smoke` field and builds the emitter configuration.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let emitter = local_position_and_name(record, origin_engine)?;
        let type_name = emitter.type_name;
        let position = emitter.position;
        let alpha = require_float(record, type_name, "Alpha")?;
        let gamma = require_float(record, type_name, "Gamma")?;
        let particle_count = require_int(record, type_name, "Number of Particles")?;
        let radius = require_float(record, type_name, "Radius")?;
        let max_random_angle = require_float(record, type_name, "Maximum Random Angle")?;
        let min_velocity = require_float(record, type_name, "Minimum Velocity")?;
        let max_velocity = require_float(record, type_name, "Maximum Velocity")?;
        let colour = require_color(record, type_name, "Colour")?;
        let life_time = require_float(record, type_name, "Life Time")?;
        let fade_time = require_float(record, type_name, "Fade Time")?;
        let fade_code = require_int(record, type_name, "Fade Mode")?;
        let fade_mode = SmokeFadeMode::from_code(fade_code).ok_or_else(|| {
            invalid_field(
                record,
                type_name,
                "Fade Mode",
                format!("unsupported fade mode {fade_code}"),
            )
        })?;
        let sprite_index = require_int(record, type_name, "Sprite index")?;
        let sprite = EffectSprite::from_smoke_index(sprite_index).ok_or_else(|| {
            invalid_field(
                record,
                type_name,
                "Sprite index",
                format!("unsupported sprite index {sprite_index}"),
            )
        })?;
        let particle_size = require_float(record, type_name, "Particle Size")?;
        let particle_size_delta = require_float(record, type_name, "Particle Size Delta")?;
        let min_rotation_speed = require_float(record, type_name, "Minimum Rotation Speed")?;
        let max_rotation_speed = require_float(record, type_name, "Maximum Rotation Speed")?;
        let intensity = require_float(record, type_name, "Intensity")?;
        let initial_generate_factor =
            require_float(record, type_name, "Initial generate factor value")?;
        let _generate_factor = require_textual_expression(record, type_name, "Generate factor")?;
        let move_particles = require_bool(record, type_name, "Move Particles")?;

        if !particle_count.is_positive() {
            return Err(invalid_field(
                record,
                type_name,
                "Number of Particles",
                "particle count must be positive",
            ));
        }

        Ok(Self {
            config: SmokeConfig {
                smoke_core: crate::systems::effects::config::SmokeCore {
                    alpha,
                    gamma,
                    radius,
                    life_time,
                    fade_time,
                    intensity,
                    initial_generate_factor,
                    move_particles,
                },
                smoke_particle: crate::systems::effects::config::SmokeParticle {
                    particle_count: particle_count as usize,
                    particle_size,
                    particle_size_delta,
                },
                smoke_max: crate::systems::effects::config::SmokeMax {
                    max_random_angle,
                    max_velocity,
                    max_rotation_speed,
                },
                smoke_min: crate::systems::effects::config::SmokeMin {
                    min_velocity,
                    min_rotation_speed,
                },
                colour,
                fade_mode,
                sprite,
            },
            accumulator: 0.0,
            tick_remainder: 0.0,
            last_position: position,
        })
    }
}

impl RainState {
    /// Loads every required `RainEffect` field.
    pub(in crate::flow) fn from_record(record: &GameplayTaskRecord) -> Result<Self, GameplayError> {
        let type_name = record.type_name.as_str();
        let is_rain = require_bool(record, type_name, "Is Rain")?;
        let traceline_start = require_float(record, type_name, "Traceline start")?;
        let traceline_end = require_float(record, type_name, "Traceline end")?;
        let _active_expression = require_expression(record, type_name, "Is Active")?;
        let rain_alpha = require_float(record, type_name, "Rain Alpha")?;

        Ok(Self {
            overlay: crate::flow::types_effects::WeatherOverlay {
                is_rain,
                traceline_start,
                traceline_end,
                rain_alpha,
                fade: 0.0,
                active: false,
            },
        })
    }
}

impl MineFieldState {
    /// Loads every required `MineField` field and validates explosion budgets.
    pub(in crate::flow) fn from_record(
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Result<Self, GameplayError> {
        let placement = local_position_and_name(record, origin_engine)?;
        let type_name = placement.type_name;
        let position = placement.position;
        let _explode = require_expression(record, type_name, "Explode")?;
        let spec = explosion_spec_from_fields(
            record,
            ExplosionFieldNames {
                shared_damage_scale: None,
                radius: "Explosion radius (meter)",
                falloff_radius: "Explosion falloff radius (meter)",
                damage_scale: "Explosion damage scale",
                delay: "Explosion delay (seconds)",
                fragments: "Explosion fragments",
                fireballs: "Explosion fireballs",
                sound: "Explosion sound",
            },
        )?;
        let explode_close_to_task_id = require_int(record, type_name, "Explode close to task ID")?;
        let interval_field = "Explosion delay between explosions (seconds) -1: explode once";
        let interval_seconds = require_float(record, type_name, interval_field)?;
        let snap_to_ground = require_bool(record, type_name, "Snap explosion to ground")?;

        Ok(Self {
            spec,
            position,
            explode_close_to_task_id,
            interval_seconds,
            snap_to_ground,
            countdown_ticks: None,
            triggered: false,
            finished: false,
        })
    }
}

/// Parses the shared explosion fields present on explodable object tasks.
pub(in crate::flow) fn explosion_spec_from_record(
    record: &GameplayTaskRecord,
) -> Result<ExplosionSpec, GameplayError> {
    explosion_spec_from_fields(
        record,
        ExplosionFieldNames {
            shared_damage_scale: Some("Damage scale"),
            radius: "Explosion radius",
            falloff_radius: "Explosion falloff radius",
            damage_scale: "Explosion damage scale",
            delay: "Explosion delay",
            fragments: "Explosion fragments",
            fireballs: "Explosion fireballs",
            sound: "Explosion sound",
        },
    )
}

/// Parses explosion fields using task-specific radius/falloff/delay names.
fn explosion_spec_from_fields(
    record: &GameplayTaskRecord,
    names: ExplosionFieldNames<'_>,
) -> Result<ExplosionSpec, GameplayError> {
    let type_name = record.type_name.as_str();

    // `MineField` declares only its embedded `Explosion damage scale`, so
    // its absent shared owner damage scale is an explicit identity value.
    let damage_scale = match names.shared_damage_scale {
        Some(field) => require_float(record, type_name, field)?,
        None => 1.0,
    };
    let delay_seconds = require_float(record, type_name, names.delay)?;
    let radius = require_float(record, type_name, names.radius)?;
    let falloff_radius = require_float(record, type_name, names.falloff_radius)?;
    let explosion_damage_scale = require_float(record, type_name, names.damage_scale)?;
    let fragments = require_int(record, type_name, names.fragments)?;
    let fireballs = require_int(record, type_name, names.fireballs)?;
    let sound_name = required_text(record, type_name, names.sound)?;

    if radius < 0.0 || falloff_radius < 0.0 || delay_seconds < 0.0 || fragments < 0 || fireballs < 0
    {
        return Err(invalid_field(
            record,
            type_name,
            names.radius,
            "explosion fields cannot be negative",
        ));
    }

    Ok(ExplosionSpec {
        tuning: crate::flow::types_effects::ExplosionTuning {
            damage_scale,
            radius,
            falloff_radius,
            fragments: fragments as u32,
            fireballs: fireballs as u32,
            sound_name,
        },
        explosion_damage_scale,
        delay_seconds,
    })
}

/// Builds one invalid-field error for a runtime object field.
fn invalid_field(
    record: &GameplayTaskRecord,
    type_name: &str,
    field: &str,
    detail: impl Into<String>,
) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::InvalidValue,
        &record.header.script_name,
        format!("{type_name} field '{field}': {}", detail.into()),
    )
}
