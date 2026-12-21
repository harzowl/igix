//! Deterministic AI perception, patrol state transitions and event dispatch.

use crate::player::WorldVector;

use super::ai_combat::AiCombatState;
use super::ai_types::{AiAgentState, AiEvent, AiPerception, PerceptionCandidate};

/// One deterministic scripted AI agent.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
pub struct AiAgent {
    /// Stable agent id.
    pub id: i32,

    /// Team id used for friendly/enemy filtering.
    pub team: i32,

    /// World position in metres.
    pub position: WorldVector,

    /// Forward facing yaw in degrees.
    pub yaw_degrees: f64,

    /// Current behaviour state.
    #[builder(skip = AiAgentState::Idle)]
    pub state: AiAgentState,

    /// Perception thresholds loaded from script data.
    pub perception: AiPerception,

    /// Current hostile target id.
    #[builder(skip = None)]
    pub target_id: Option<i32>,

    /// Last known target world position for combat timeout and evasive cover.
    #[builder(skip = None)]
    pub target_position: Option<WorldVector>,

    /// Patrol node sequence from task data.
    #[builder(skip = Vec::new())]
    pub patrol_nodes: Vec<i32>,

    /// Next patrol node cursor.
    #[builder(skip = 0)]
    pub patrol_index: usize,

    /// Last tick when the agent fired or engaged.
    #[builder(skip = 0)]
    pub last_engage_tick: u64,

    /// Whether the agent may dispatch a weapon shot now.
    #[builder(skip = false)]
    pub ready_to_fire: bool,

    /// Last animation clip requested by a recovered AI action, or `-1`.
    #[builder(skip = -1)]
    pub animation_clip_id: i32,

    /// Authored owner soldier task id when paired with mission data. Defaults to `-1`.
    #[builder(default = -1)]
    pub soldier_task_id: i32,

    /// Raw mission task index of the authored soldier placement when paired.
    /// Defaults to `None`.
    pub soldier_raw_task_index: Option<usize>,

    /// Authored HumanAI script task id when paired with mission data. Defaults to `-1`.
    #[builder(default = -1)]
    pub ai_task_id: i32,

    /// Optional movement destination supplied by a script action.
    #[builder(skip = None)]
    pub destination: Option<WorldVector>,

    /// Script task id waiting for the agent to arrive and activate.
    #[builder(skip = None)]
    pub activation_task_id: Option<i32>,

    /// Render-local position of the pending activation target.
    #[builder(skip = None)]
    pub activation_position: Option<WorldVector>,

    /// Stationary-gun task id currently occupied by the agent.
    #[builder(skip = None)]
    pub gunner_task_id: Option<i32>,

    /// Remaining scripted fire aim ticks.
    #[builder(skip = 0)]
    pub fire_aim_ticks: i32,

    /// Scripted fire target graph node when one was supplied.
    #[builder(skip = None)]
    pub fire_target_node: Option<i32>,

    /// Render-local position of the active scripted fire target.
    #[builder(skip = None)]
    pub fire_target_position: Option<WorldVector>,

    /// Authored navigation graph identifier bound to this agent, or `-1`. Defaults to `-1`.
    #[builder(default = -1)]
    pub graph_id: i32,

    /// Remaining dense node ids along the active navigation route.
    #[builder(skip = Vec::new())]
    pub path_nodes: Vec<i32>,

    /// Cursor of the next node in `path_nodes`.
    #[builder(skip = 0)]
    pub path_index: usize,

    /// Whether the active route uses the scripted run mode.
    #[builder(skip = false)]
    pub move_run: bool,

    /// Authored patrol path steps owned by the current patrol action.
    #[builder(skip = Vec::new())]
    pub patrol_path: Vec<crate::systems::NavigationPatrolStep>,

    /// Cursor of the current patrol step in `patrol_path`.
    #[builder(skip = 0)]
    pub patrol_path_index: usize,

    /// Authored weapon binding and firing cadence state.
    #[builder(skip = AiCombatState::default())]
    pub combat: AiCombatState,

    /// Current normalized actor health in `0..=max_health`.
    #[builder(skip = 1.0)]
    pub health: f32,

    /// Maximum normalized actor health from the human actor scale.
    #[builder(skip = 1.0)]
    pub max_health: f32,

    /// Raw script-controlled invulnerability setting; positive prevents damage.
    #[builder(skip = 0)]
    pub script_invulnerability: i32,

    /// Whether positive damage triggers an immediate scripted kill.
    #[builder(skip = false)]
    pub script_instant_death: bool,

    /// Script-configured death animation clip id, or `-1`.
    #[builder(skip = -1)]
    pub death_animation_id: i32,
}

impl AiAgent {
    /// Resets transient behavior when a template guard is newly spawned.
    pub fn activate(&mut self) {
        self.state = AiAgentState::Idle;
        self.target_id = None;
        self.target_position = None;
        self.patrol_nodes.clear();
        self.patrol_index = 0;
        self.last_engage_tick = 0;
        self.ready_to_fire = false;
        self.animation_clip_id = -1;
        self.destination = None;
        self.activation_task_id = None;
        self.activation_position = None;
        self.gunner_task_id = None;
        self.fire_aim_ticks = 0;
        self.fire_target_node = None;
        self.fire_target_position = None;
        self.path_nodes.clear();
        self.path_index = 0;
        self.move_run = false;
        self.patrol_path.clear();
        self.patrol_path_index = 0;
        self.combat.reset_transient();
        self.health = self.max_health;
        self.script_invulnerability = 0;
        self.script_instant_death = false;
        self.death_animation_id = -1;
    }

    /// Stores one script-supplied movement destination.
    pub fn set_destination(&mut self, destination: WorldVector) {
        self.destination = Some(destination);
    }

    /// Installs a resolved node route and its first movement destination.
    pub fn set_route(&mut self, nodes: Vec<i32>, destination: WorldVector, run: bool) {
        self.path_nodes = nodes;
        self.path_index = 0;
        self.move_run = run;
        self.destination = Some(destination);
    }

    /// Returns the node id at the current route cursor.
    #[must_use]
    pub fn current_route_node(&self) -> Option<i32> {
        self.path_nodes.get(self.path_index).copied()
    }

    /// Advances the route cursor after reaching the current node.
    pub fn advance_route(&mut self) -> Option<i32> {
        if self.path_index < self.path_nodes.len() {
            self.path_index += 1;
        }

        self.current_route_node()
    }

    /// Clears any active navigation route while retaining patrol path state.
    pub fn clear_route(&mut self) {
        self.path_nodes.clear();
        self.path_index = 0;
        self.move_run = false;
    }

    /// Turns the agent horizontally toward one world point.
    pub fn face_point(&mut self, point: WorldVector) {
        let offset = point.minus(self.position);

        if offset.horizontal_length() <= f64::EPSILON {
            return;
        }

        self.yaw_degrees = offset.x.atan2(offset.z).to_degrees();
    }

    /// Arms a scripted fire order with aim ticks and optional target node.
    pub fn arm_fire(&mut self, aim_ticks: i32, target_node: Option<i32>) {
        self.fire_aim_ticks = aim_ticks.max(0);
        self.fire_target_node = target_node;
    }

    /// Advances scripted movement and fire timing for one tick.
    pub fn advance_order(
        &mut self,
        delta_seconds: f64,
        world: &crate::player::CollisionWorld,
    ) -> bool {
        let delta = if delta_seconds.is_finite() && delta_seconds > 0.0 {
            delta_seconds
        } else {
            0.0
        };

        if self.state == AiAgentState::Dead {
            return false;
        }

        if let Some(destination) = self.destination {
            let offset = destination.minus(self.position);
            let distance = offset.horizontal_length();

            if distance <= 0.05 {
                self.destination = None;
            } else if delta > 0.0 {
                self.face_point(destination);

                let speed = if self.move_run {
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
                    self.destination = None;
                } else {
                    self.position = next;
                }
            }
        }

        if self.state == AiAgentState::Engage && self.ready_to_fire {
            return self.advance_fire_order();
        }

        false
    }

    /// Updates perception from potential hostile actors with line-of-sight results.
    pub fn perceive<'a, I>(&mut self, candidates: I, tick: u64) -> Option<i32>
    where
        I: IntoIterator<Item = &'a PerceptionCandidate>,
    {
        if self.state == AiAgentState::Dead {
            return None;
        }

        let yaw = self.yaw_degrees.to_radians();
        let forward = WorldVector::horizontal(yaw.sin(), yaw.cos());
        let cone = self.perception.cone_half_angle_degrees.to_radians().cos();
        let mut selected = None;
        let mut selected_position = None;
        let mut best = f64::INFINITY;
        let candidates: Vec<&PerceptionCandidate> = candidates.into_iter().collect();

        for candidate in candidates.iter().copied() {
            if candidate.team == self.team || !candidate.has_line_of_sight {
                continue;
            }

            let offset = candidate.position.minus(self.position);
            let distance = offset.length();

            if distance > self.perception.sight_range {
                continue;
            }

            let alignment = if distance <= f64::EPSILON {
                1.0
            } else {
                let unit = offset.normalized();

                unit.x * forward.x + unit.y * forward.y + unit.z * forward.z
            };

            if alignment >= cone && distance < best {
                best = distance;
                selected = Some(candidate.id);
                selected_position = Some(candidate.position);
            }
        }

        if let Some(target) = selected {
            if self.state != AiAgentState::Engage {
                self.combat.begin_engage_delay();
            }

            self.target_id = Some(target);
            self.target_position = selected_position;
            self.state = AiAgentState::Engage;
            self.last_engage_tick = tick;

            if let Some(position) = selected_position {
                self.face_point(position);
            }

            let yaw = self.yaw_degrees.to_radians();
            self.ready_to_fire = self.aligned(target, &candidates, yaw);

            return selected;
        }

        if self.state == AiAgentState::Engage {
            let expired = self
                .combat
                .config
                .zip(self.target_position)
                .is_none_or(|(config, _)| {
                    let timeout = (f64::from(config.combat_targeting_timeout_seconds.max(0.0))
                        * 30.0)
                        .round() as u64;

                    tick.saturating_sub(self.last_engage_tick) > timeout
                });

            if expired {
                self.state = AiAgentState::Alert;
                self.target_id = None;
                self.target_position = None;
            }

            self.ready_to_fire = false;
        }

        selected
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
            AiEvent::Damage { attacker_id, .. } => {
                self.target_id = Some(*attacker_id);
                self.state = AiAgentState::Engage;
            }
            AiEvent::Alarm { active } if *active => {
                self.state = AiAgentState::Alert;
            }
            AiEvent::Patrol { nodes } => {
                self.patrol_nodes = nodes.clone();
                self.patrol_index = 0;

                if !nodes.is_empty() {
                    self.state = AiAgentState::Patrol;
                }
            }
            AiEvent::Dead => self.enter_dead(),
            _ => {}
        }
    }

    /// Advances patrol cursor and emits a fire decision when engaged.
    pub fn tick(&mut self, tick: u64) -> bool {
        if self.state == AiAgentState::Dead {
            return false;
        }

        if self.state == AiAgentState::Patrol && !self.patrol_nodes.is_empty() {
            self.patrol_index = (self.patrol_index + 1) % self.patrol_nodes.len();
        }

        if self.state == AiAgentState::Engage && tick > self.last_engage_tick {
            self.last_engage_tick = tick;

            if self.ready_to_fire {
                return true;
            }
        }

        false
    }
}
