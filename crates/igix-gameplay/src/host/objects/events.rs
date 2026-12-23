//! Scamera detection, object events and effect event handling.

use crate::error::GameplayError;
use crate::flow::{MissionEffectEvent, MissionObjectEvent};
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::ExplosionConfig;

use super::super::GameplaySession;
use super::GROUND_SNAP_PROBE_METRES;

impl GameplaySession {
    /// Sets the current observer and line-of-sight results for security cameras.
    pub(in crate::host) fn update_scamera_detection(
        &mut self,
        observer: WorldVector,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        self.session_flow.flow.set_scamera_observer(Some(observer));
        self.session_flow.flow.set_ambient_listener(Some(observer));

        let poses = self.session_flow.flow.scamera_poses();

        for pose in poses {
            let clear = world.is_empty() || !world.segment_blocked(pose.position, observer);

            self.session_flow
                .flow
                .set_scamera_line_of_sight(pose.task_id, clear)?;
        }

        Ok(())
    }

    /// Spawns guards requested by generator events and seeds their scripts.
    pub(in crate::host) fn handle_object_events(&mut self) -> Result<(), GameplayError> {
        let events = self.session_flow.flow.drain_object_events();

        for event in events {
            match event {
                MissionObjectEvent::GuardSpawned {
                    generator_task_id,
                    template_ai_task_id,
                    instance_id,
                    ..
                } => self.spawn_guard(generator_task_id, template_ai_task_id, instance_id)?,
                MissionObjectEvent::ObjectSound {
                    sound_name,
                    position,
                    ..
                } => self.queue_effect_sound(&sound_name, position, false),
                MissionObjectEvent::ElevatorArrived { .. } => {}
                MissionObjectEvent::ExplodeObjectExploded { .. } => {}
                MissionObjectEvent::AlarmChanged { task_id, active } => {
                    self.apply_alarm_change(task_id, active)?;
                }
            }
        }

        Ok(())
    }

    /// Applies authored smoke and explosion effect events from mission flow.
    pub(in crate::host) fn handle_effect_events(&mut self, world: &CollisionWorld) {
        let events = self.session_flow.flow.drain_effect_events();

        for event in events {
            match event {
                MissionEffectEvent::SmokeEmission {
                    raw_task_index,
                    particles,
                    tick,
                    position,
                    movement,
                    config,
                    ..
                } => {
                    self.session_effects.effects.emit_smoke(
                        raw_task_index as i32,
                        position,
                        movement,
                        &config,
                        particles,
                        tick,
                    );
                }
                MissionEffectEvent::ObjectExplosion {
                    position,
                    spec,
                    snap_to_ground,
                    ..
                } => {
                    let position = if snap_to_ground {
                        let start =
                            position.offset_by(WorldVector::vertical(GROUND_SNAP_PROBE_METRES));
                        let end =
                            position.offset_by(WorldVector::vertical(-GROUND_SNAP_PROBE_METRES));

                        world
                            .segment_hit(start, end)
                            .map_or(position, |hit| hit.point)
                    } else {
                        position
                    };
                    let config = ExplosionConfig {
                        tuning: crate::flow::types_effects::ExplosionTuning {
                            radius: spec.tuning.radius,
                            falloff_radius: spec.tuning.falloff_radius,
                            damage_scale: spec.explosion_damage_scale.max(0.0)
                                * spec.tuning.damage_scale.max(0.0),
                            sound_name: spec.tuning.sound_name.clone(),
                            fragments: spec.tuning.fragments,
                            fireballs: spec.tuning.fireballs,
                        },
                    };

                    self.session_effects
                        .effects
                        .spawn_explosion(position, &config);
                    self.queue_effect_sound(&spec.tuning.sound_name, position, false);
                    self.record_explosion_event(
                        position,
                        f64::from(spec.tuning.radius),
                        f64::from(spec.tuning.falloff_radius),
                        config.tuning.damage_scale,
                    );
                }
            }
        }
    }
}
