//! Typed effect task projections for smoke, weather and mine-field tasks.

use igix_mission_derive::TaskExtractor;

use crate::value::{ColorRgb, ObjectPosition, TaskHeader};

/// Smoke emitter shape, particle budget, angle and velocity range.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct SmokeShape {
    /// Cone alpha angle in radians for `SmokeRecord`.
    #[task(field = "Alpha", ty = Angle)]
    pub alpha: f32,

    /// Cone gamma angle in radians for `SmokeRecord`.
    #[task(field = "Gamma", ty = Angle)]
    pub gamma: f32,

    /// Maximum simultaneously active particle count for `SmokeRecord`.
    #[task(field = "Number of Particles")]
    pub particle_count: i32,

    /// Disc spawn radius in metres for `SmokeRecord`.
    #[task(field = "Radius")]
    pub radius: f32,

    /// Maximum random cone angle in radians for `SmokeRecord`.
    #[task(field = "Maximum Random Angle", ty = Angle)]
    pub max_random_angle: f32,

    /// Minimum particle velocity for `SmokeRecord`.
    #[task(field = "Minimum Velocity")]
    pub min_velocity: f32,

    /// Maximum particle velocity for `SmokeRecord`.
    #[task(field = "Maximum Velocity")]
    pub max_velocity: f32,
}

/// Smoke lifetime, fade, sprite, size, rotation and emission lifecycle.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct SmokeLifecycle {
    /// Hold delay in seconds for `SmokeRecord`.
    #[task(field = "Life Time")]
    pub life_time: f32,

    /// Linear fade duration in seconds for `SmokeRecord`.
    #[task(field = "Fade Time")]
    pub fade_time: f32,

    /// Fade mode code for `SmokeRecord`.
    #[task(field = "Fade Mode")]
    pub fade_mode: i32,

    /// Sprite index selecting the effect sprite for `SmokeRecord`.
    #[task(field = "Sprite index")]
    pub sprite_index: i32,

    /// Initial billboard size in metres for `SmokeRecord`.
    #[task(field = "Particle Size")]
    pub particle_size: f32,

    /// Per-tick billboard size growth for `SmokeRecord`.
    #[task(field = "Particle Size Delta")]
    pub particle_size_delta: f32,

    /// Minimum screen rotation speed for `SmokeRecord`.
    #[task(field = "Minimum Rotation Speed", ty = Angle)]
    pub min_rotation_speed: f32,

    /// Maximum screen rotation speed for `SmokeRecord`.
    #[task(field = "Maximum Rotation Speed", ty = Angle)]
    pub max_rotation_speed: f32,

    /// Initial particle intensity/life for `SmokeRecord`.
    #[task(field = "Intensity")]
    pub intensity: f32,

    /// Initial emission factor in counts per 30 Hz tick for `SmokeRecord`.
    #[task(field = "Initial generate factor value", ty = RealDouble)]
    pub initial_generate_factor: f32,

    /// Optional expression overriding the emission factor for `SmokeRecord`.
    #[task(field = "Generate factor", ty = VarString)]
    pub generate_factor: String,

    /// Whether active particles follow task translation for `SmokeRecord`.
    #[task(field = "Move Particles")]
    pub move_particles: bool,
}

/// Typed `Smoke` particle-emitter task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [Smoke], store = effects::smoke_effects)]
pub struct SmokeRecord {
    /// Raw task metadata for `SmokeRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `SmokeRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Smoke emitter shape, particle budget, angle and velocity range.
    #[task(component)]
    pub shape: SmokeShape,

    /// Particle RGB colour/tint for `SmokeRecord`.
    #[task(field = "Colour")]
    pub colour: ColorRgb,

    /// Smoke lifetime, fade, sprite, size, rotation and emission lifecycle.
    #[task(component)]
    pub lifecycle: SmokeLifecycle,
}

/// Typed `RainEffect` viewport weather task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [RainEffect], store = effects::rain_effects)]
pub struct RainEffectRecord {
    /// Raw task metadata for `RainEffectRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Whether the effect draws rain lines instead of snow quads.
    #[task(field = "Is Rain")]
    pub is_rain: bool,

    /// Near/far traceline start depth value.
    #[task(field = "Traceline start")]
    pub traceline_start: f32,

    /// Near/far traceline end depth value.
    #[task(field = "Traceline end")]
    pub traceline_end: f32,

    /// Script expression enabling weather fade-in.
    #[task(field = "Is Active", ty = VarString)]
    pub active_expression: String,

    /// Authored weather tint alpha in 0..=1.
    #[task(field = "Rain Alpha")]
    pub rain_alpha: f32,
}

/// Mine-field explosion expression, blast tuning, sound and repeat schedule.
#[derive(Debug, Clone, PartialEq, igix_mission_derive::TaskFragment)]
pub struct MineFieldExplosion {
    /// Trigger expression controlling detonation for `MineFieldRecord`.
    #[task(field = "Explode", ty = VarString)]
    pub explode_expression: String,

    /// Explosion radius in metres for `MineFieldRecord`.
    #[task(field = "Explosion radius (meter)")]
    pub explosion_radius: f32,

    /// Explosion falloff radius in metres for `MineFieldRecord`.
    #[task(field = "Explosion falloff radius (meter)")]
    pub explosion_falloff_radius: f32,

    /// Explosion damage scale for `MineFieldRecord`.
    #[task(field = "Explosion damage scale")]
    pub explosion_damage_scale: f32,

    /// Initial explosion delay in seconds for `MineFieldRecord`.
    #[task(field = "Explosion delay (seconds)")]
    pub explosion_delay_seconds: f32,

    /// Explosion fragment count for `MineFieldRecord`.
    #[task(field = "Explosion fragments")]
    pub explosion_fragments: i32,

    /// Explosion fireball count for `MineFieldRecord`.
    #[task(field = "Explosion fireballs")]
    pub explosion_fireballs: i32,

    /// Explosion sound definition/sample name for `MineFieldRecord`.
    #[task(field = "Explosion sound", ty = StringShort)]
    pub explosion_sound: String,

    /// Task id used to chain nearby explosions for `MineFieldRecord`.
    #[task(field = "Explode close to task ID")]
    pub explode_close_to_task_id: i32,

    /// Repeat interval between explosions in seconds, or negative for once.
    #[task(field = "Explosion delay between explosions (seconds) -1: explode once")]
    pub explosion_interval_seconds: f32,

    /// Whether explosion positions snap to the terrain ground.
    #[task(field = "Snap explosion to ground")]
    pub snap_explosion_to_ground: bool,
}

/// Typed `MineField` proximity/delayed detonation task projection.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [MineField], store = effects::mine_fields)]
pub struct MineFieldRecord {
    /// Raw task metadata for `MineFieldRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Raw placement position for `MineFieldRecord`.
    #[task(field = "Position")]
    pub position: ObjectPosition,

    /// Mine-field explosion expression, blast tuning, sound and repeat schedule.
    #[task(component)]
    pub explosion: MineFieldExplosion,
}
