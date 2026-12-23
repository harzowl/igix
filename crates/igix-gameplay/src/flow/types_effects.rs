//! Effect task configs and transient effect events carried by mission flow.

use crate::player::WorldVector;

/// Shared explosion budget and presentation tuning fields.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionTuning {
    /// Owner/model damage threshold scale field.
    pub damage_scale: f32,

    /// Explosion radius in metres.
    pub radius: f32,

    /// Explosion falloff radius in metres.
    pub falloff_radius: f32,

    /// Fragment budget.
    pub fragments: u32,

    /// Fireball budget.
    pub fireballs: u32,

    /// Authored explosion sound definition/sample name.
    pub sound_name: String,
}

/// Authored explosion budget and presentation fields shared by explodable tasks.
#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionSpec {
    /// Shared explosion tuning fields.
    pub tuning: ExplosionTuning,

    /// Explosion damage multiplier applied to blast damage.
    pub explosion_damage_scale: f32,

    /// Delay before detonation in seconds.
    pub delay_seconds: f32,
}

/// Shared weather overlay tuning and fade state for one rain/snow task.
#[derive(Debug, Clone, PartialEq)]
pub struct WeatherOverlay {
    /// Whether the effect draws rain lines instead of snow quads.
    pub is_rain: bool,

    /// Authored traceline start depth value.
    pub traceline_start: f32,

    /// Authored traceline end depth value.
    pub traceline_end: f32,

    /// Authored alpha in 0..=1.
    pub rain_alpha: f32,

    /// Current faded alpha multiplier in 0..=1.
    pub fade: f32,

    /// Whether the authored `Is Active` expression is currently true.
    pub active: bool,
}

/// One active weather overlay state resolved from a `RainEffect` task.
#[derive(Debug, Clone, PartialEq)]
pub struct WeatherState {
    /// Owning `RainEffect` script task id.
    pub task_id: i32,

    /// Shared weather tuning and fade state.
    pub overlay: WeatherOverlay,
}

/// One effect event drained by the integrated gameplay session.
#[derive(Debug, Clone, PartialEq)]
pub enum MissionEffectEvent {
    /// Emit authored smoke particles for one `Smoke` task tick.
    SmokeEmission {
        /// Owning `Smoke` task id.
        task_id: i32,

        /// Raw mission task index identifying this smoke emitter.
        raw_task_index: usize,

        /// Number of particles emitted this tick.
        particles: u32,

        /// Current mission tick.
        tick: u64,

        /// Render-local emitter position.
        position: WorldVector,

        /// Emitter movement delta this tick for `Move Particles`.
        movement: WorldVector,

        /// Complete authored emitter configuration.
        config: crate::systems::SmokeConfig,
    },

    /// Trigger one authored explosion at a task position.
    ObjectExplosion {
        /// Owning explodable or mine-field task id.
        task_id: i32,

        /// Whether the explosion position snaps to ground.
        snap_to_ground: bool,

        /// Optional authored nearby task id from a `MineField` record.
        explode_close_to_task_id: Option<i32>,

        /// Render-local explosion position.
        position: WorldVector,

        /// Authored explosion fields.
        spec: ExplosionSpec,
    },
}
