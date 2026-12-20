//! Object subsystem, guard spawn and AI perception advancement helpers.

use crate::error::GameplayError;
use crate::flow::MissionObjectEvent;
use crate::player::{CollisionWorld, WorldVector};
use crate::systems::{AiAgentState, AiEvent, AiScriptEventType, advance_grenade, grenade_position};

use super::GameplaySession;
use super::ai::{advance_ai_order, seed_agent_script};
use super::ai_tasks::AiTaskKind;
use super::combat::{ai_shot_damage, grenade_blast, grenade_blast_damage, grenade_physics};

/// Horizontal arrival tolerance in metres for scripted task activation.
const AI_TASK_ACTIVATE_DISTANCE: f64 = 0.75;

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
            let clear = world.is_empty() || world.segment_hit(pose.position, observer).is_none();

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
                MissionObjectEvent::AlarmChanged { task_id, active } => {
                    self.apply_alarm_change(task_id, active)?;
                }
            }
        }

        Ok(())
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

        self.guard_spawns
            .insert(generator_task_id, (index, instance_id));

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
        }

        Ok(())
    }

    /// Reports dead spawned guards back to their owning generators.
    pub(super) fn reconcile_guard_deaths(&mut self) -> Result<(), GameplayError> {
        let dead: Vec<(i32, usize, u64)> = self
            .guard_spawns
            .iter()
            .filter_map(|(&generator, &(index, instance))| {
                self.ai
                    .get(index)
                    .is_some_and(|agent| agent.state == AiAgentState::Dead)
                    .then_some((generator, index, instance))
            })
            .collect();

        for (generator, _, instance) in dead {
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
        let tick = self.flow.tick();
        let player_team = self
            .mission
            .human_players
            .first()
            .map_or(0, |human| human.team);
        let player_feet = self.player.position();
        let mut notifications = Vec::new();
        let mut pending_damage = 0.0_f32;
        let grenade_blast = grenade_blast(&self.definitions);
        let grenade_physics = grenade_physics(&self.definitions);

        for index in 0..self.ai.len() {
            if self.ai[index].state == AiAgentState::Dead {
                continue;
            }

            let old_state = self.ai[index].state;
            let agent_eye = self.ai[index]
                .position
                .offset_by(WorldVector::new(0.0, 1.5, 0.0));
            let has_los = world.is_empty() || world.segment_hit(agent_eye, player_eye).is_none();
            let candidate = (0, player_team, player_feet, has_los);
            let (fired, flight, explosion) = {
                let agent = &mut self.ai[index];
                let _ = agent.perceive([&candidate], tick);
                let fired = advance_ai_order(agent, &self.navigation, delta_seconds, world);
                let reloading = agent.combat.sequence_cooldown_ticks > 0;
                let explosion = advance_grenade(agent, reloading, world, &grenade_physics);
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

            self.advance_ai_activation(index)?;

            if let Some(explosion) = explosion {
                let position = explosion.0.position;
                let distance = player_feet.minus(position).length();

                self.effects.spawn_explosion(
                    position,
                    grenade_blast.radius as f32,
                    4,
                    grenade_blast.fragments,
                );
                pending_damage += grenade_blast_damage(grenade_blast, explosion.1, distance);
            } else if let Some(flight) = flight {
                self.effects.spawn_smoke(flight, 1, 12);
            }

            if fired && has_los && self.ai[index].target_id == Some(0) {
                let distance = self.ai[index].position.minus(player_feet).length();

                pending_damage += ai_shot_damage(self, index, distance, tick);
            }
        }

        if pending_damage > 0.0 {
            self.player.apply_damage(pending_damage);
        }

        for (index, event_type) in notifications {
            let _ = self.dispatch_ai_event(index, event_type, player_eye)?;
        }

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
mod tests {
    use crate::GameplaySession;
    use crate::player::WorldVector;
    use crate::systems::{AiAction, AiScriptEventType};
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_task::Scalar;
    use igix_test_support::corpus_root;

    use super::AiTaskKind;

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_level1_alarm_changes_reach_configured_ai_scripts() {
        let root = DataRoot::open(corpus_root()).expect("corpus root");
        let mission = MissionPath::parse("location0/level1").expect("mission path");
        let mut session =
            GameplaySession::load(&root, &mission, WorldVector::new(0.0, 0.0, 0.0), 0.0)
                .expect("level1 session");
        let index = (0..session.ai.len())
            .find(|index| {
                session
                    .ai_script_settings(*index)
                    .is_some_and(|settings| settings.alarm_control_id >= 0)
            })
            .expect("alarm-configured agent");
        let control_id = session
            .ai_script_settings(index)
            .expect("alarm settings")
            .alarm_control_id;

        session
            .apply_alarm_change(control_id, true)
            .expect("alarm on");
        assert_eq!(
            session
                .ai_script_settings(index)
                .expect("alarm settings")
                .alarm_control_status,
            1
        );
        session
            .apply_alarm_change(control_id, false)
            .expect("alarm off");
        assert_eq!(
            session
                .ai_script_settings(index)
                .expect("alarm settings")
                .alarm_control_status,
            0
        );
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_level7_gunner_script_activates_loaded_stationary_gun() {
        let root = DataRoot::open(corpus_root()).expect("corpus root");
        let mission = MissionPath::parse("location0/level7").expect("mission path");
        let mut session =
            GameplaySession::load(&root, &mission, WorldVector::new(0.0, 0.0, 0.0), 0.0)
                .expect("level7 session");
        let index = (0..session.ai.len())
            .find(|index| {
                session
                    .ai_script_settings(*index)
                    .is_some_and(|settings| settings.gunner_id >= 0)
            })
            .expect("gunner-configured agent");
        let gunner_id = session
            .ai_script_settings(index)
            .expect("gunner settings")
            .gunner_id;
        let event_position = session.player.position();
        let actions = session
            .dispatch_ai_event(index, AiScriptEventType::Combat, event_position)
            .expect("dispatch combat");

        assert!(actions.iter().any(|action| {
            matches!(action, AiAction::Activate { task_id, .. } if *task_id == gunner_id)
        }));

        let target = *session
            .ai_task_targets
            .get(&gunner_id)
            .expect("loaded gunner target");

        assert_eq!(target.kind, AiTaskKind::StationaryGun);
        assert_eq!(session.ai[index].activation_task_id, Some(gunner_id));

        session.ai[index].position = target.position;
        session.ai[index].destination = None;
        session
            .advance_ai_activation(index)
            .expect("activate gunner");

        assert_eq!(session.ai[index].gunner_task_id, Some(gunner_id));
        assert_eq!(
            session
                .ai_script_settings(index)
                .expect("gunner settings")
                .gunner_status,
            1
        );
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_level3_alarm_switch_activation_presses_loaded_switch() {
        let root = DataRoot::open(corpus_root()).expect("corpus root");
        let mission = MissionPath::parse("location0/level3").expect("mission path");
        let mut session =
            GameplaySession::load(&root, &mission, WorldVector::new(0.0, 0.0, 0.0), 0.0)
                .expect("level3 session");
        let index = (0..session.ai.len())
            .find(|index| {
                session
                    .ai_script_settings(*index)
                    .is_some_and(|settings| settings.alarm_trigger_id >= 0)
            })
            .expect("alarm-trigger agent");
        let switch_id = session
            .ai_script_settings(index)
            .expect("alarm settings")
            .alarm_trigger_id;
        let event_position = session.player.position();
        let actions = session
            .dispatch_ai_event(index, AiScriptEventType::Combat, event_position)
            .expect("dispatch combat");
        let activate = actions
            .iter()
            .find(|action| matches!(action, AiAction::Activate { task_id, .. } if *task_id == switch_id))
            .cloned()
            .expect("Activate action");
        let AiAction::Activate { task_id, .. } = activate else {
            unreachable!("filtered Activate action");
        };
        let target = *session
            .ai_task_targets
            .get(&task_id)
            .expect("loaded switch target");

        assert_eq!(target.kind, AiTaskKind::Switch);
        session.ai[index].position = target.position;
        session.ai[index].destination = None;
        session
            .advance_ai_activation(index)
            .expect("activate switch");

        assert_eq!(
            session.flow.symbol("Switch_1200.isPressed"),
            Some(Scalar::Bool { value: true })
        );
    }
}
