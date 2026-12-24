//! Deterministic AI perception, patrol state transitions and event dispatch.

use crate::player::WorldVector;

use super::ai_combat::AiCombatState;
use super::ai_types::{
    AiAgentState, AiEvent, AiPerception, AiPerceptionViews, AiViewCone, PerceptionCandidate,
};

mod types;

pub use types::{
    AiAgentActivation, AiAgentCore, AiAgentFire, AiAgentPath, AiAgentPatrol, AiAgentScript,
    AiAgentTarget, AiAgentVitals, AiSoundAction,
};

/// One deterministic scripted AI agent.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
#[builder(start_fn = new)]
pub struct AiAgent {
    /// AI agent identity, readiness, animation, route and health state.
    #[builder(start_fn)]
    pub core: AiAgentCore,

    /// World position in metres.
    #[builder(start_fn)]
    pub position: WorldVector,

    /// Perception thresholds loaded from script data.
    #[builder(start_fn)]
    pub perception: AiPerception,

    /// Current behaviour state.
    #[builder(skip = AiAgentState::Idle)]
    pub state: AiAgentState,

    /// AI agent hostile target and owning soldier task references.
    #[builder(default)]
    pub target: AiAgentTarget,

    /// AI agent patrol nodes, path steps and cursors.
    #[builder(default)]
    pub patrol: AiAgentPatrol,

    /// AI agent pending activation target and task id.
    #[builder(default)]
    pub activation: AiAgentActivation,

    /// AI agent scripted fire aim ticks and target state.
    #[builder(default)]
    pub fire: AiAgentFire,

    /// AI agent active navigation route nodes and cursor.
    #[builder(default)]
    pub path: AiAgentPath,

    /// Authored weapon binding and firing cadence state.
    #[builder(skip = AiCombatState::default())]
    pub combat: AiCombatState,

    /// AI agent maximum health and death animation selection.
    #[builder(default)]
    pub vitals: AiAgentVitals,

    /// AI agent script-driven invulnerability and instant-death flags.
    #[builder(default)]
    pub script: AiAgentScript,
}

impl AiAgent {
    /// Resets transient behavior when a template guard is newly spawned.
    pub fn activate(&mut self) {
        self.state = AiAgentState::Idle;
        self.target.target_id = None;
        self.target.target_position = None;
        self.patrol.patrol_nodes.clear();
        self.patrol.patrol_index = 0;
        self.core.last_engage_tick = 0;
        self.core.ready_to_fire = false;
        self.core.animation.clip_id = -1;
        self.core.destination = None;
        self.activation.activation_task_id = None;
        self.activation.activation_position = None;
        self.core.gunner_task_id = None;
        self.fire.fire_aim_ticks = 0;
        self.fire.fire_target_node = None;
        self.fire.fire_target_position = None;
        self.path.path_nodes.clear();
        self.path.path_index = 0;
        self.core.move_run = false;
        self.patrol.patrol_path.clear();
        self.patrol.patrol_path_index = 0;
        self.patrol.patrol_wait_ticks = 0;
        self.patrol.patrol_crouched = false;
        self.combat.reset_transient();
        self.core.health = self.vitals.max_health;
        self.script.script_invulnerability = 0;
        self.script.script_instant_death = false;
        self.vitals.death_animation_id = -1;
        self.script.alarm_active = false;
    }

    /// Stores one script-supplied movement destination.
    pub fn set_destination(&mut self, destination: WorldVector) {
        self.core.destination = Some(destination);
    }

    /// Installs a resolved node route and its first movement destination.
    pub fn set_route(&mut self, nodes: Vec<i32>, destination: WorldVector, run: bool) {
        self.path.path_nodes = nodes;
        self.path.path_index = 0;
        self.core.move_run = run;
        self.core.destination = Some(destination);
    }

    /// Returns the node id at the current route cursor.
    #[must_use]
    pub fn current_route_node(&self) -> Option<i32> {
        self.path.path_nodes.get(self.path.path_index).copied()
    }

    /// Advances the route cursor after reaching the current node.
    pub fn advance_route(&mut self) -> Option<i32> {
        if self.path.path_index < self.path.path_nodes.len() {
            self.path.path_index += 1;
        }

        self.current_route_node()
    }

    /// Clears any active navigation route while retaining patrol path state.
    pub fn clear_route(&mut self) {
        self.path.path_nodes.clear();
        self.path.path_index = 0;
        self.core.move_run = false;
    }

    /// Turns the agent horizontally toward one world point.
    pub fn face_point(&mut self, point: WorldVector) {
        let offset = point.minus(self.position);

        if offset.horizontal_length() <= f64::EPSILON {
            return;
        }

        self.core.yaw_degrees = offset.x.atan2(offset.z).to_degrees();
    }

    /// Arms a scripted fire order with aim ticks and optional target node.
    pub fn arm_fire(&mut self, aim_ticks: i32, target_node: Option<i32>) {
        self.fire.fire_aim_ticks = aim_ticks.max(0);
        self.fire.fire_target_node = target_node;
    }

    /// Advances scripted movement and one fire-order tick.
    pub fn advance_order(
        &mut self,
        delta_seconds: f64,
        world: &crate::player::CollisionWorld,
    ) -> bool {
        self.advance_order_with_fire_ticks(delta_seconds, 1, world) > 0
    }

    /// Advances scripted movement once and returns how many fire-order ticks fired.
    pub fn advance_order_with_fire_ticks(
        &mut self,
        delta_seconds: f64,
        fire_ticks: u32,
        world: &crate::player::CollisionWorld,
    ) -> u32 {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        if self.state == AiAgentState::Dead {
            return 0;
        }

        if let Some(destination) = self.core.destination {
            let offset = destination.minus(self.position);
            let distance = offset.horizontal_length();

            if distance <= 0.05 {
                self.core.destination = None;
            } else if delta > 0.0 {
                self.face_point(destination);

                let speed = if self.core.move_run {
                    self.combat.movement.run_speed
                } else {
                    self.combat.movement.walk_speed
                };
                let step = (speed * delta).min(distance);
                let next = self.position.offset_by(offset.normalized().scale(step));
                let blocked = !world.is_empty()
                    && world
                        .segment_hit(
                            self.position.offset_by(WorldVector::vertical(1.0)),
                            next.offset_by(WorldVector::vertical(1.0)),
                        )
                        .is_some();

                if blocked {
                    self.core.destination = None;
                } else {
                    self.position = next;
                }
            }
        }

        let engage = self.state == AiAgentState::Engage && self.core.ready_to_fire;
        let mut fired = 0;

        for _ in 0..fire_ticks {
            self.tick_muzzle_flash();

            if engage && self.advance_fire_order() {
                self.trigger_muzzle_flash();
                fired += 1;
            }
        }

        fired
    }

    /// Updates perception from potential hostile actors with line-of-sight results.
    pub fn perceive<'a, I>(&mut self, candidates: I, tick: u64) -> Option<i32>
    where
        I: IntoIterator<Item = &'a PerceptionCandidate>,
    {
        if self.state == AiAgentState::Dead {
            return None;
        }

        let yaw = self.core.yaw_degrees.to_radians();
        let forward = WorldVector::horizontal(yaw.sin(), yaw.cos());
        let legacy_cone = self.perception.cone_half_angle_degrees.to_radians().cos();
        let alarm = self.script.alarm_active || self.target.target_id.is_some();
        let mut selected = None;
        let mut selected_position = None;
        let mut best = f64::INFINITY;
        let candidates: Vec<&PerceptionCandidate> = candidates.into_iter().collect();

        for candidate in candidates.iter().copied() {
            if candidate.team == self.core.team || !candidate.has_line_of_sight {
                continue;
            }

            let offset = candidate.position.minus(self.position);
            let distance = offset.length();
            let visible = if let Some(views) = self.script.perception_views {
                candidate_visible_in_views(views, forward, offset, distance, alarm)
            } else {
                if distance > self.perception.sight_range {
                    false
                } else {
                    let alignment = if distance <= f64::EPSILON {
                        1.0
                    } else {
                        let unit = offset.normalized();

                        unit.x * forward.x + unit.y * forward.y + unit.z * forward.z
                    };

                    alignment >= legacy_cone
                }
            };

            if visible && distance < best {
                best = distance;
                selected = Some(candidate.id);
                selected_position = Some(candidate.position);
            }
        }

        if let Some(target) = selected {
            if self.state != AiAgentState::Engage {
                self.combat.begin_engage_delay();
            }

            self.target.target_id = Some(target);
            self.target.target_position = selected_position;
            self.state = AiAgentState::Engage;
            self.core.last_engage_tick = tick;

            if let Some(position) = selected_position {
                self.face_point(position);
            }

            let yaw = self.core.yaw_degrees.to_radians();
            self.core.ready_to_fire = self.aligned(target, &candidates, yaw);

            return selected;
        }

        if self.state == AiAgentState::Engage {
            let expired = self
                .combat
                .weapon_state
                .config
                .zip(self.target.target_position)
                .is_none_or(|(config, _)| {
                    let timeout = (f64::from(
                        config
                            .ai_combat_combat
                            .combat_targeting_timeout_seconds
                            .max(0.0),
                    ) * 30.0)
                        .round() as u64;

                    tick.saturating_sub(self.core.last_engage_tick) > timeout
                });

            if expired {
                self.state = AiAgentState::Alert;
                self.target.target_id = None;
                self.target.target_position = None;
            }

            self.core.ready_to_fire = false;
        }

        selected
    }

    /// Returns the widest configured sight range used for pre-filtering candidates.
    #[must_use]
    pub fn max_sight_range(&self) -> f64 {
        self.script
            .perception_views
            .map_or(self.perception.sight_range, |views| {
                views.max_sight_range().max(self.perception.sight_range)
            })
    }

    /// Reports whether a candidate lies within the firing aim cone.
    fn aligned(&self, target: i32, candidates: &[&PerceptionCandidate], yaw: f64) -> bool {
        let forward = WorldVector::horizontal(yaw.sin(), yaw.cos());
        let cos_aim = self.perception.aim_tolerance_degrees.to_radians().cos();

        for candidate in candidates {
            if candidate.id != target {
                continue;
            }

            let offset = candidate.position.minus(self.position).normalized();
            let alignment = offset.x * forward.x + offset.z * forward.z;

            return alignment >= cos_aim;
        }

        false
    }

    /// Applies one stimulus event to state and patrol command data.
    pub fn apply_event(&mut self, event: &AiEvent) {
        if self.state == AiAgentState::Dead {
            return;
        }

        match event {
            AiEvent::Noise { position, radius } => {
                if self.position.minus(*position).length()
                    <= self.perception.hearing_range.min(*radius)
                {
                    self.state = AiAgentState::Alert;
                }
            }
            AiEvent::Gunshot { position, radius } => {
                if self.position.minus(*position).length() <= *radius
                    && matches!(self.state, AiAgentState::Idle | AiAgentState::Patrol)
                {
                    self.state = AiAgentState::Alert;
                }
            }
            AiEvent::Damage { attacker_id, .. } => {
                self.target.target_id = Some(*attacker_id);
                self.state = AiAgentState::Engage;
            }
            AiEvent::Alarm { active } => {
                self.script.alarm_active = *active;

                if *active {
                    self.state = AiAgentState::Alert;
                }
            }
            AiEvent::Patrol { nodes } => {
                self.patrol.patrol_nodes = nodes.clone();
                self.patrol.patrol_index = 0;

                if !nodes.is_empty() {
                    self.state = AiAgentState::Patrol;
                }
            }
            AiEvent::Dead => self.enter_dead(),
        }
    }

    /// Advances patrol cursor and emits a fire decision when engaged.
    pub fn tick(&mut self, tick: u64) -> bool {
        if self.state == AiAgentState::Dead {
            return false;
        }

        if self.state == AiAgentState::Patrol && !self.patrol.patrol_nodes.is_empty() {
            self.patrol.patrol_index =
                (self.patrol.patrol_index + 1) % self.patrol.patrol_nodes.len();
        }

        if self.state == AiAgentState::Engage && tick > self.core.last_engage_tick {
            self.core.last_engage_tick = tick;

            if self.core.ready_to_fire {
                return true;
            }
        }

        false
    }
}

/// Returns whether a candidate offset lies inside the primary or secondary cone.
fn candidate_visible_in_views(
    views: AiPerceptionViews,
    forward: WorldVector,
    offset: WorldVector,
    distance: f64,
    alarm: bool,
) -> bool {
    view_cone_contains(views.primary, forward, offset, distance, alarm)
        || view_cone_contains(views.secondary, forward, offset, distance, alarm)
}

/// Tests one candidate against a single authored primary or secondary view cone.
fn view_cone_contains(
    view: AiViewCone,
    forward: WorldVector,
    offset: WorldVector,
    distance: f64,
    alarm: bool,
) -> bool {
    let range = if alarm {
        view.alarm_range
    } else {
        view.normal_range
    };

    if distance > range {
        return false;
    }

    if distance <= f64::EPSILON {
        return true;
    }

    let horizontal = offset.horizontal_length();
    let elevation = offset.y.atan2(horizontal).abs().to_degrees();

    if elevation > view.pitch_half_angle_degrees {
        return false;
    }

    if horizontal <= f64::EPSILON {
        return true;
    }

    let offset_yaw = offset.x.atan2(offset.z);
    let forward_yaw = forward.x.atan2(forward.z);
    let mut delta = (offset_yaw - forward_yaw).abs().to_degrees();

    if delta > 180.0 {
        delta = 360.0 - delta;
    }

    delta <= view.yaw_half_angle_degrees
}
