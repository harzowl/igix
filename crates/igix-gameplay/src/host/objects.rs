//! Object subsystem, guard spawn and AI perception advancement helpers.

use std::time::Instant;

use crate::error::GameplayError;
use crate::flow::{MissionEffectEvent, MissionObjectEvent};
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{
    AiAgentState, AiEvent, AiScriptEventType, EffectSprite, ExplosionConfig, PerceptionCandidate,
    advance_grenade, grenade_position,
};

use super::ai::{advance_ai_order, seed_agent_script};
use super::ai_tasks::AiTaskKind;
use super::combat::{
    ai_shot_damage, engine_explosion_config, grenade_blast, grenade_blast_damage, grenade_physics,
};
use super::{GameplaySession, GuardSpawn};

/// Horizontal arrival tolerance in metres for scripted task activation.
const AI_TASK_ACTIVATE_DISTANCE: f64 = 0.75;

/// Vertical ground-snap probe length in metres for `Snap explosion to ground`.
const GROUND_SNAP_PROBE_METRES: f64 = 1000.0;

impl GameplaySession {
    /// Sets the current observer and line-of-sight results for security cameras.
    pub(super) fn update_scamera_detection(
        &mut self,
        observer: WorldVector,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        self.flow.set_scamera_observer(Some(observer));

        let poses = self.flow.scamera_poses();

        for pose in poses {
            let clear = world.is_empty() || !world.segment_blocked(pose.position, observer);

            self.flow.set_scamera_line_of_sight(pose.task_id, clear)?;
        }

        Ok(())
    }

    /// Spawns guards requested by generator events and seeds their scripts.
    pub(super) fn handle_object_events(&mut self) -> Result<(), GameplayError> {
        let events = self.flow.drain_object_events();

        for event in events {
            match event {
                MissionObjectEvent::GuardSpawned {
                    generator_task_id,
                    template_ai_task_id,
                    instance_id,
                    ..
                } => self.spawn_guard(generator_task_id, template_ai_task_id, instance_id)?,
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
    pub(super) fn handle_effect_events(&mut self, world: &CollisionWorld) {
        let events = self.flow.drain_effect_events();

        for event in events {
            match event {
                MissionEffectEvent::SmokeEmission {
                    task_id,
                    position,
                    movement,
                    config,
                    particles,
                    tick,
                } => {
                    self.effects
                        .emit_smoke(task_id, position, movement, &config, particles, tick);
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
                        radius: spec.radius,
                        falloff_radius: spec.falloff_radius,
                        damage_scale: spec.explosion_damage_scale.max(0.0)
                            * spec.damage_scale.max(0.0),
                        sound_name: spec.sound_name.clone(),
                        fragments: spec.fragments,
                        fireballs: spec.fireballs,
                    };

                    self.effects.spawn_explosion(position, &config);
                    self.queue_effect_sound(&spec.sound_name, position, false);
                }
            }
        }
    }

    /// Publishes one alarm state change to configured AI scripts and agents.
    fn apply_alarm_change(&mut self, control_id: i32, active: bool) -> Result<(), GameplayError> {
        self.ai_scripts.set_alarm_control_status(control_id, active);

        let event_type = if active {
            AiScriptEventType::AlarmOn
        } else {
            AiScriptEventType::AlarmOff
        };
        let indices: Vec<usize> = (0..self.ai.len())
            .filter(|index| {
                self.ai_scripts
                    .settings(*index)
                    .is_some_and(|settings| settings.alarm_control_id == control_id)
            })
            .collect();
        let event_position = self.player.position();

        for index in indices {
            if self.ai[index].state == AiAgentState::Dead {
                continue;
            }

            if active {
                self.ai[index].apply_event(&AiEvent::Alarm { active });
            }

            let _ = self.dispatch_ai_event(index, event_type, event_position)?;
        }

        Ok(())
    }

    /// Activates one template agent slot for a generator spawn event.
    fn spawn_guard(
        &mut self,
        generator_task_id: i32,
        template_ai_task_id: i32,
        instance_id: u64,
    ) -> Result<(), GameplayError> {
        let Some(index) = self
            .mission
            .human_ai
            .iter()
            .position(|record| record.header.task_id == template_ai_task_id)
        else {
            return Ok(());
        };
        let Some(template) = self.ai_templates.get(index).cloned() else {
            return Ok(());
        };
        let mut agent = template;

        agent.activate();

        seed_agent_script(
            &mut agent,
            &mut self.ai_scripts,
            index,
            &self.navigation,
            &self.ai_task_targets,
        )?;

        if let Some(slot) = self.ai.get_mut(index) {
            *slot = agent;
        }

        self.guard_spawns.insert(
            generator_task_id,
            GuardSpawn {
                agent_index: index,
                instance_id,
            },
        );

        Ok(())
    }

    /// Activates a pending task once the agent reaches its loaded position.
    pub(super) fn advance_ai_activation(&mut self, index: usize) -> Result<(), GameplayError> {
        let Some(agent) = self.ai.get(index) else {
            return Ok(());
        };
        let (Some(task_id), Some(target)) = (agent.activation_task_id, agent.activation_position)
        else {
            return Ok(());
        };

        if agent.destination.is_some()
            || agent.position.minus(target).horizontal_length() > AI_TASK_ACTIVATE_DISTANCE
        {
            return Ok(());
        }

        self.ai[index].activation_task_id = None;
        self.ai[index].activation_position = None;

        let Some(kind) = self.ai_task_targets.get(&task_id).map(|target| target.kind) else {
            return Ok(());
        };

        match kind {
            AiTaskKind::Switch => self.flow.apply_interaction(task_id, "ai_activate")?,
            AiTaskKind::StationaryGun => {
                self.ai[index].gunner_task_id = Some(task_id);
                self.ai_scripts.set_gunner_status(task_id, true);
            }
            AiTaskKind::Target => {}
        }

        Ok(())
    }

    /// Reports dead spawned guards back to their owning generators.
    pub(super) fn reconcile_guard_deaths(&mut self) -> Result<(), GameplayError> {
        let dead: Vec<(i32, u64)> = self
            .guard_spawns
            .iter()
            .filter_map(|(&generator, spawn)| {
                self.ai
                    .get(spawn.agent_index)
                    .is_some_and(|agent| agent.state == AiAgentState::Dead)
                    .then_some((generator, spawn.instance_id))
            })
            .collect();

        for (generator, instance) in dead {
            self.guard_spawns.remove(&generator);
            self.flow.report_guard_dead(generator, Some(instance))?;
        }

        Ok(())
    }

    /// Advances AI perception, script event dispatch and movement orders.
    pub(super) fn advance_ai(
        &mut self,
        player_eye: WorldVector,
        delta_seconds: f64,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let trace = tracing::enabled!(tracing::Level::TRACE);
        let detail = tracing::trace_span!(
            "ai_advance_detail",
            agents = self.ai.len(),
            los_us = tracing::field::Empty,
            perceive_us = tracing::field::Empty,
            order_us = tracing::field::Empty,
            grenade_us = tracing::field::Empty,
            activation_us = tracing::field::Empty,
            script_us = tracing::field::Empty
        );
        let _detail_guard = detail.enter();
        let mut los_ns = 0_u64;
        let mut perceive_ns = 0_u64;
        let mut order_ns = 0_u64;
        let mut grenade_ns = 0_u64;
        let mut activation_ns = 0_u64;
        let tick = self.flow.tick();
        let player_team = self
            .mission
            .human_players
            .first()
            .map_or(0, |human| human.team);
        let player_feet = self.player.position();
        let mut notifications = Vec::new();
        let mut pending_damage = 0.0_f32;
        let grenade_physics = self
            .ai
            .iter()
            .any(|agent| agent.state != AiAgentState::Dead && agent.combat.config.is_some())
            .then(|| grenade_physics(&self.definitions))
            .transpose()?;

        for index in 0..self.ai.len() {
            if self.ai[index].state == AiAgentState::Dead {
                continue;
            }

            let old_state = self.ai[index].state;
            let agent_eye = self.ai[index]
                .position
                .offset_by(WorldVector::vertical(1.5));
            let started = trace.then(Instant::now);
            let in_sight = player_feet.minus(self.ai[index].position).length()
                <= self.ai[index].perception.sight_range;
            let has_los = if in_sight {
                world.is_empty() || !world.segment_blocked(agent_eye, player_eye)
            } else {
                false
            };

            if let Some(started) = started {
                los_ns += started.elapsed().as_nanos() as u64;
            }

            let candidate = PerceptionCandidate {
                id: 0,
                team: player_team,
                position: player_feet,
                has_line_of_sight: has_los,
            };
            let (fired, flight, explosion) = {
                let agent = &mut self.ai[index];
                let started = trace.then(Instant::now);
                let _ = agent.perceive([&candidate], tick);

                if let Some(started) = started {
                    perceive_ns += started.elapsed().as_nanos() as u64;
                }

                let started = trace.then(Instant::now);
                let fired = advance_ai_order(agent, &self.navigation, delta_seconds, world);

                if let Some(started) = started {
                    order_ns += started.elapsed().as_nanos() as u64;
                }

                let reloading = agent.combat.sequence_cooldown_ticks > 0;
                let started = trace.then(Instant::now);
                let explosion = grenade_physics
                    .as_ref()
                    .and_then(|physics| advance_grenade(agent, reloading, world, physics));

                if let Some(started) = started {
                    grenade_ns += started.elapsed().as_nanos() as u64;
                }

                let flight = grenade_position(agent);
                let damage_scale = agent
                    .combat
                    .config
                    .map_or(0.0, |config| config.damage_scale);

                if !matches!(old_state, AiAgentState::Alert | AiAgentState::Engage) {
                    match agent.state {
                        AiAgentState::Engage => {
                            notifications.push((index, AiScriptEventType::EnemyDetection));
                        }
                        AiAgentState::Alert => {
                            notifications.push((index, AiScriptEventType::Alert));
                        }
                        _ => {}
                    }
                }

                (
                    fired,
                    flight,
                    explosion.map(|explosion| (explosion, damage_scale)),
                )
            };

            let started = trace.then(Instant::now);
            self.advance_ai_activation(index)?;

            if let Some(started) = started {
                activation_ns += started.elapsed().as_nanos() as u64;
            }

            if let Some(explosion) = explosion {
                let blast = grenade_blast(&self.definitions)?;
                let position = explosion.0.position;
                let distance = player_feet.minus(position).length();
                let config = engine_explosion_config(&blast);

                self.effects.spawn_explosion(position, &config);
                pending_damage += grenade_blast_damage(blast, explosion.1, distance);
            } else if let Some(flight) = flight {
                self.effects.spawn_trail_puff(flight, EffectSprite::Smoke2);
            }

            if fired && has_los && self.ai[index].target_id == Some(0) {
                let distance = self.ai[index].position.minus(player_feet).length();

                pending_damage += ai_shot_damage(self, index, distance, tick)?;
            }
        }

        if pending_damage > 0.0 {
            self.player.apply_damage(pending_damage);
        }

        let started = trace.then(Instant::now);

        for (index, event_type) in notifications {
            let _ = self.dispatch_ai_event(index, event_type, player_eye)?;
        }

        let script_ns = started.map_or(0, |started| started.elapsed().as_nanos() as u64);

        detail.record("los_us", los_ns / 1_000);
        detail.record("perceive_us", perceive_ns / 1_000);
        detail.record("order_us", order_ns / 1_000);
        detail.record("grenade_us", grenade_ns / 1_000);
        detail.record("activation_us", activation_ns / 1_000);
        detail.record("script_us", script_ns / 1_000);

        Ok(())
    }

    /// Publishes script-visible HumanAI detection state from agent behaviour.
    pub(super) fn sync_ai_detection(&mut self) -> Result<(), GameplayError> {
        for (index, record) in self.mission.human_ai.iter().enumerate() {
            let detecting = self.ai.get(index).is_some_and(|agent| {
                matches!(agent.state, AiAgentState::Alert | AiAgentState::Engage)
            });

            self.flow
                .set_task_flag("HumanAI", record.header.task_id, "isDetection", detecting)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
