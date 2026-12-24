//! Runtime stepping and state queries for loaded effect task behaviors.

use super::effects::WEATHER_FADE_RATE_PER_SECOND;
use super::state::ObjectBehavior;
use crate::error::GameplayError;
use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::state::ticks_from_seconds;
use crate::flow::types::{ExplosionSpec, MissionEffectEvent, WeatherState};
use crate::player::WorldVector;

impl MissionFlowRuntime {
    /// Advances one `Smoke` emitter at the fixed 30 Hz task cadence.
    ///
    /// Mission flow advances on real render frames; smoke emission and emitter
    /// movement stay quantized to whole 30 Hz ticks so frame rate does not
    /// scale the particle emission rate or fade backlog.
    pub(in crate::flow) fn step_smoke(
        &mut self,
        index: usize,
        tick: u64,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let task_id = self.execution.tasks[index].task_state.task_id;
        let raw_task_index = self.execution.tasks[index].task_state.raw_task_index;
        let fallback_position = self.execution.tasks[index]
            .object
            .object_core
            .authored_position
            .unwrap_or_else(|| match &self.execution.tasks[index].object.behavior {
                ObjectBehavior::Smoke { state } => state.last_position,
                _ => WorldVector::ZERO,
            });
        let current_position = self
            .attached_task_world_position(raw_task_index, fallback_position)
            .or_else(|| self.task_position_local(task_id))
            .unwrap_or(fallback_position);
        let generate_factor = self.execution.tasks[index]
            .task_state
            .reals
            .get("Generate factor")
            .copied()
            .or_else(|| {
                self.execution.tasks[index]
                    .task_state
                    .integers
                    .get("Generate factor")
                    .map(|value| *value as f64)
            })
            .unwrap_or_else(|| match &self.execution.tasks[index].object.behavior {
                ObjectBehavior::Smoke { state } => {
                    f64::from(state.config.smoke_core.initial_generate_factor)
                }
                _ => 0.0,
            });

        let factor = if generate_factor.is_finite() {
            generate_factor.max(0.0)
        } else {
            0.0
        };
        let (config, movement, particles) = match &mut self.execution.tasks[index].object.behavior {
            ObjectBehavior::Smoke { state } => {
                state.tick_remainder += delta_seconds.max(0.0) * 30.0;

                let whole_ticks = (state.tick_remainder + 1.0e-6).floor().max(0.0);

                if whole_ticks <= 0.0 {
                    (state.config.clone(), WorldVector::ZERO, 0)
                } else {
                    state.tick_remainder = (state.tick_remainder - whole_ticks).max(0.0);

                    let movement = current_position.minus(state.last_position);

                    state.last_position = current_position;
                    state.accumulator += factor * whole_ticks;

                    let particles = (state.accumulator / 30.0).floor().max(0.0) as u32;

                    state.accumulator -= f64::from(particles) * 30.0;

                    (state.config.clone(), movement, particles)
                }
            }
            _ => return Ok(()),
        };

        self.execution.tasks[index].set_real("vGenerateFactor", generate_factor);
        self.sync_task_symbols(index);

        let moving = config.smoke_core.move_particles && movement != WorldVector::ZERO;

        if particles > 0 || moving {
            self.execution
                .effect_events
                .push(MissionEffectEvent::SmokeEmission {
                    task_id,
                    raw_task_index,
                    particles,
                    tick,
                    position: current_position,
                    movement,
                    config,
                });
        }

        Ok(())
    }

    /// Advances one `RainEffect` fade state from its active expression.
    pub(in crate::flow) fn step_rain(&mut self, index: usize, delta_seconds: f64) {
        let active = self.expression_truthy(index, "Is Active").unwrap_or(false);
        let fade = match &mut self.execution.tasks[index].object.behavior {
            ObjectBehavior::Rain { state } => {
                let target = if active { 1.0 } else { 0.0 };
                let step = (delta_seconds.max(0.0) * WEATHER_FADE_RATE_PER_SECOND) as f32;

                if state.overlay.fade < target {
                    state.overlay.fade = (state.overlay.fade + step).min(target);
                } else if state.overlay.fade > target {
                    state.overlay.fade = (state.overlay.fade - step).max(target);
                }

                state.overlay.active = active;

                state.overlay.fade
            }
            _ => 0.0,
        };

        self.execution.tasks[index].set_flag("isRun", fade > 0.0);
        self.execution.tasks[index].set_real("vFade", f64::from(fade));
        self.sync_task_symbols(index);
    }

    /// Advances one `MineField` trigger, delay and repeat schedule.
    pub(in crate::flow) fn step_mine_field(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), GameplayError> {
        let task_id = self.execution.tasks[index].task_state.task_id;
        let triggered = self.expression_truthy(index, "Explode").unwrap_or(false);
        let ready = match &self.execution.tasks[index].object.behavior {
            ObjectBehavior::MineField { state } => {
                !state.finished && (triggered || state.countdown_ticks.is_some())
            }
            _ => false,
        };

        if !ready {
            return Ok(());
        }

        let (position, spec, snap_to_ground, close_task_id, should_emit, finished) =
            match &mut self.execution.tasks[index].object.behavior {
                ObjectBehavior::MineField { state } => {
                    if state.countdown_ticks.is_none() && !state.triggered {
                        state.countdown_ticks =
                            Some((f64::from(state.spec.delay_seconds) * 30.0).round() as i64);
                    }

                    let mut should_emit = false;

                    if let Some(remaining) = state.countdown_ticks.as_mut() {
                        *remaining -= ticks_from_seconds(delta_seconds) as i64;

                        if *remaining <= 0 {
                            should_emit = true;
                            state.triggered = true;
                            state.countdown_ticks = None;

                            if state.interval_seconds < 0.0 || !triggered {
                                state.finished = true;
                            } else {
                                state.countdown_ticks =
                                    Some((f64::from(state.interval_seconds) * 30.0).round() as i64);
                            }
                        }
                    }

                    (
                        state.position,
                        state.spec.clone(),
                        state.snap_to_ground,
                        state.explode_close_to_task_id,
                        should_emit,
                        state.finished,
                    )
                }
                _ => return Ok(()),
            };

        if should_emit {
            let position = if close_task_id >= 0 {
                self.task_position_local(close_task_id).unwrap_or(position)
            } else {
                position
            };

            self.execution.tasks[index].set_flag("isExploded", true);
            self.execution
                .effect_events
                .push(MissionEffectEvent::ObjectExplosion {
                    task_id,
                    snap_to_ground,
                    explode_close_to_task_id: Some(close_task_id),
                    position,
                    spec,
                });
        }

        if finished {
            self.execution.tasks[index].set_flag("isExploded", true);
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Returns current weather states in mission task order.
    #[must_use]
    pub fn weather_states(&self) -> Vec<WeatherState> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Rain { state } => Some(WeatherState {
                    task_id: task.task_state.task_id,
                    overlay: crate::flow::types_effects::WeatherOverlay {
                        is_rain: state.overlay.is_rain,
                        traceline_start: state.overlay.traceline_start,
                        traceline_end: state.overlay.traceline_end,
                        rain_alpha: state.overlay.rain_alpha,
                        fade: state.overlay.fade,
                        active: state.overlay.active,
                    },
                }),
                _ => None,
            })
            .collect()
    }

    /// Returns the authored explosion spec for one explodable task id.
    #[must_use]
    pub fn explosion_spec(&self, task_id: i32) -> Option<&ExplosionSpec> {
        self.execution
            .tasks
            .iter()
            .find(|task| task.task_state.task_id == task_id)
            .and_then(|task| task.object.object_explosion.explosion_spec.as_ref())
    }
}
