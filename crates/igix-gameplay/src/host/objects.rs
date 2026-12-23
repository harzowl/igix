//! Object subsystem, guard spawn and AI perception advancement helpers.

use std::time::Instant;

use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{AiAgentState, AiEvent, AiScriptEventType, PerceptionCandidate};

use super::ai::{advance_ai_order, seed_agent_script};
use super::ai_tasks::AiTaskKind;

use super::{GameplaySession, GuardSpawn};

/// Horizontal arrival tolerance in metres for scripted task activation.
const AI_TASK_ACTIVATE_DISTANCE: f64 = 0.75;

/// Vertical ground-snap probe length in metres for `Snap explosion to ground`.
const GROUND_SNAP_PROBE_METRES: f64 = 1000.0;

mod events;

impl GameplaySession {
    /// Publishes one alarm state change to configured AI scripts and agents.
    fn apply_alarm_change(&mut self, control_id: i32, active: bool) -> Result<(), GameplayError> {
        self.session_ai_scripts
            .ai_scripts
            .set_alarm_control_status(control_id, active);

        let event_type = if active {
            AiScriptEventType::AlarmOn
        } else {
            AiScriptEventType::AlarmOff
        };
        let indices: Vec<usize> = (0..self.state.dynamic_state.ai.len())
            .filter(|index| {
                self.session_ai_scripts
                    .ai_scripts
                    .settings(*index)
                    .is_some_and(|settings| settings.alarm.alarm_control_id == control_id)
            })
            .collect();
        let event_position = self.session_player.player.position();

        for index in indices {
            if self.state.dynamic_state.ai[index].state == AiAgentState::Dead {
                continue;
            }

            self.state.dynamic_state.ai[index].apply_event(&AiEvent::Alarm { active });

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
            .session_mission
            .mission
            .model_state
            .human_ai
            .iter()
            .position(|record| record.header.task_id == template_ai_task_id)
        else {
            return Ok(());
        };
        let Some(template) = self.state.dynamic_state.ai_templates.get(index).cloned() else {
            return Ok(());
        };
        let mut agent = template;

        agent.activate();

        seed_agent_script(
            &mut agent,
            &mut self.session_ai_scripts.ai_scripts,
            index,
            &self.session_navigation.navigation,
            &self.session_runtime.ai_task_targets,
        )?;

        if let Some(slot) = self.state.dynamic_state.ai.get_mut(index) {
            *slot = agent;
        }

        self.queue_pending_ai_sounds();

        self.state.dynamic_state.guard_spawns.insert(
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
        let Some(agent) = self.state.dynamic_state.ai.get(index) else {
            return Ok(());
        };
        let (Some(task_id), Some(target)) = (
            agent.activation.activation_task_id,
            agent.activation.activation_position,
        ) else {
            return Ok(());
        };

        if agent.core.destination.is_some()
            || agent.position.minus(target).horizontal_length() > AI_TASK_ACTIVATE_DISTANCE
        {
            return Ok(());
        }

        self.state.dynamic_state.ai[index]
            .activation
            .activation_task_id = None;
        self.state.dynamic_state.ai[index]
            .activation
            .activation_position = None;

        let Some(kind) = self
            .session_runtime
            .ai_task_targets
            .get(&task_id)
            .map(|target| target.kind)
        else {
            return Ok(());
        };

        match kind {
            AiTaskKind::Switch => self
                .session_flow
                .flow
                .apply_interaction(task_id, "ai_activate")?,
            AiTaskKind::StationaryGun => {
                self.state.dynamic_state.ai[index].core.gunner_task_id = Some(task_id);
                self.session_ai_scripts
                    .ai_scripts
                    .set_gunner_status(task_id, true);
            }
            AiTaskKind::Target => {}
        }

        Ok(())
    }

    /// Reports dead spawned guards back to their owning generators.
    pub(super) fn reconcile_guard_deaths(&mut self) -> Result<(), GameplayError> {
        let dead: Vec<(i32, u64)> = self
            .state
            .dynamic_state
            .guard_spawns
            .iter()
            .filter_map(|(&generator, spawn)| {
                self.state
                    .dynamic_state
                    .ai
                    .get(spawn.agent_index)
                    .is_some_and(|agent| agent.state == AiAgentState::Dead)
                    .then_some((generator, spawn.instance_id))
            })
            .collect();

        for (generator, instance) in dead {
            self.state.dynamic_state.guard_spawns.remove(&generator);
            self.session_flow
                .flow
                .report_guard_dead(generator, Some(instance))?;
        }

        Ok(())
    }

    /// Advances AI perception, script event dispatch and movement orders.
    pub(super) fn advance_ai(
        &mut self,
        player_eye: WorldVector,
        delta_seconds: f64,
        combat_ticks: u32,
        world: &CollisionWorld,
    ) -> Result<(), GameplayError> {
        let trace = tracing::enabled!(tracing::Level::TRACE);
        let detail = tracing::trace_span!(
            "ai_advance_detail",
            agents = self.state.dynamic_state.ai.len(),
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
        let tick = self.session_flow.flow.tick();

        if tick != self.state.dynamic_state.runtime_trackers.last_ai_idle_tick {
            self.state.dynamic_state.runtime_trackers.last_ai_idle_tick = tick;

            let idle_agents: Vec<usize> = self
                .state
                .dynamic_state
                .ai
                .iter()
                .enumerate()
                .filter(|(_, agent)| agent.state == AiAgentState::Idle)
                .map(|(index, _)| index)
                .collect();

            for index in idle_agents {
                self.dispatch_ai_event(index, AiScriptEventType::Idle, player_eye)?;
            }

            let animation_agents: Vec<usize> = (0..self.state.dynamic_state.ai.len())
                .filter(|&index| {
                    self.state.dynamic_state.ai[index].state != AiAgentState::Dead
                        && self
                            .session_ai_scripts
                            .ai_scripts
                            .advance_animation_interval(index)
                })
                .collect();

            for index in animation_agents {
                self.dispatch_ai_event(index, AiScriptEventType::Animation, player_eye)?;
            }
        }

        let player_team = self
            .session_mission
            .mission
            .world_state
            .human_players
            .first()
            .map_or(0, |human| human.team);
        let player_feet = self.session_player.player.position();
        let mut notifications = Vec::new();
        let mut pending_damage = 0.0_f32;
        let grenade_physics = self
            .state
            .dynamic_state
            .ai
            .iter()
            .any(|agent| {
                agent.state != AiAgentState::Dead && agent.combat.weapon_state.config.is_some()
            })
            .then(|| self.grenade_physics())
            .transpose()?;

        for index in 0..self.state.dynamic_state.ai.len() {
            if self.state.dynamic_state.ai[index].state == AiAgentState::Dead {
                continue;
            }

            let old_state = self.state.dynamic_state.ai[index].state;
            let agent_eye = self.state.dynamic_state.ai[index]
                .position
                .offset_by(WorldVector::vertical(1.5));
            let started = trace.then(Instant::now);
            let in_sight = player_feet
                .minus(self.state.dynamic_state.ai[index].position)
                .length()
                <= self.state.dynamic_state.ai[index].max_sight_range();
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
                has_line_of_sight: has_los,
                position: player_feet,
            };
            let (fired, explosion) = {
                let agent = &mut self.state.dynamic_state.ai[index];
                let started = trace.then(Instant::now);
                let _ = agent.perceive([&candidate], tick);

                if let Some(started) = started {
                    perceive_ns += started.elapsed().as_nanos() as u64;
                }

                let started = trace.then(Instant::now);
                let fired = advance_ai_order(
                    agent,
                    &self.session_navigation.navigation,
                    delta_seconds,
                    combat_ticks,
                    world,
                );

                if let Some(started) = started {
                    order_ns += started.elapsed().as_nanos() as u64;
                }

                let reloading = agent.combat.ai_combat_sequence.sequence_cooldown_ticks > 0;
                let started = trace.then(Instant::now);
                let explosion = match grenade_physics.as_ref() {
                    Some(physics) => {
                        let result = agent.advance_grenade(reloading, world, physics);

                        if let Some(started) = started {
                            grenade_ns += started.elapsed().as_nanos() as u64;
                        }

                        match result {
                            Ok(explosion) => explosion,
                            Err(error)
                                if error.kind() == GameplayErrorKind::UnsupportedBehavior =>
                            {
                                tracing::error!(
                                    agent = index,
                                    %error,
                                    "AI grenade contact failed closed"
                                );
                                agent.cancel_grenade();

                                None
                            }
                            other => other?,
                        }
                    }
                    None => None,
                };

                let damage_scale = agent
                    .combat
                    .weapon_state
                    .config
                    .map_or(0.0, |config| config.ai_combat_core.damage_scale);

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

                (fired, explosion.map(|explosion| (explosion, damage_scale)))
            };

            let started = trace.then(Instant::now);
            self.advance_ai_activation(index)?;

            if let Some(started) = started {
                activation_ns += started.elapsed().as_nanos() as u64;
            }

            if let Some(explosion) = explosion {
                let blast = self.session_definitions.definitions.grenade_blast()?;
                let position = explosion.0.position;
                let distance = player_feet.minus(position).length();
                self.spawn_blast_explosion_event(position, &blast);
                pending_damage += blast.damage(explosion.1, distance);
            }

            if fired > 0
                && has_los
                && self.state.dynamic_state.ai[index].target.target_id == Some(0)
            {
                let distance = self.state.dynamic_state.ai[index]
                    .position
                    .minus(player_feet)
                    .length();

                for _ in 0..fired {
                    pending_damage += self.ai_shot_damage(index, distance, tick)?;
                }
            }
        }

        if pending_damage > 0.0 {
            self.session_player.player.apply_damage(pending_damage);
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
        for (index, record) in self
            .session_mission
            .mission
            .model_state
            .human_ai
            .iter()
            .enumerate()
        {
            let detecting = self.state.dynamic_state.ai.get(index).is_some_and(|agent| {
                matches!(agent.state, AiAgentState::Alert | AiAgentState::Engage)
            });

            self.session_flow.flow.set_task_flag(
                "HumanAI",
                record.header.task_id,
                "isDetection",
                detecting,
            )?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
