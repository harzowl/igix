//! Deterministic AI perception, patrol state transitions and event dispatch.

use crate::player::WorldVector;

use super::ai_combat::{AiCombatState, advance_fire_order};
use super::ai_types::{AiAgentState, AiEvent, AiPerception};

/// One deterministic scripted AI agent.
#[derive(Debug, Clone, PartialEq)]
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
    pub state: AiAgentState,

    /// Perception thresholds loaded from script data.
    pub perception: AiPerception,

    /// Current hostile target id.
    pub target_id: Option<i32>,

    /// Last known target world position for combat timeout and evasive cover.
    pub target_position: Option<WorldVector>,

    /// Patrol node sequence from task data.
    pub patrol_nodes: Vec<i32>,

    /// Next patrol node cursor.
    pub patrol_index: usize,

    /// Last tick when the agent fired or engaged.
    pub last_engage_tick: u64,

    /// Whether the agent may dispatch a weapon shot now.
    pub ready_to_fire: bool,

    /// Last animation clip requested by a recovered AI action, or `-1`.
    pub animation_clip_id: i32,

    /// Authored owner soldier task id when paired with mission data.
    pub soldier_task_id: i32,

    /// Raw mission task index of the authored soldier placement when paired.
    pub soldier_raw_task_index: Option<usize>,

    /// Authored HumanAI script task id when paired with mission data.
    pub ai_task_id: i32,

    /// Optional movement destination supplied by a script action.
    pub destination: Option<WorldVector>,

    /// Script task id waiting for the agent to arrive and activate.
    pub activation_task_id: Option<i32>,

    /// Render-local position of the pending activation target.
    pub activation_position: Option<WorldVector>,

    /// Stationary-gun task id currently occupied by the agent.
    pub gunner_task_id: Option<i32>,

    /// Remaining scripted fire aim ticks.
    pub fire_aim_ticks: i32,

    /// Scripted fire target graph node when one was supplied.
    pub fire_target_node: Option<i32>,

    /// Render-local position of the active scripted fire target.
    pub fire_target_position: Option<WorldVector>,

    /// Authored navigation graph identifier bound to this agent, or `-1`.
    pub graph_id: i32,

    /// Remaining dense node ids along the active navigation route.
    pub path_nodes: Vec<i32>,

    /// Cursor of the next node in `path_nodes`.
    pub path_index: usize,

    /// Whether the active route uses the scripted run mode.
    pub move_run: bool,

    /// Authored patrol path steps owned by the current patrol action.
    pub patrol_path: Vec<crate::systems::NavigationPatrolStep>,

    /// Cursor of the current patrol step in `patrol_path`.
    pub patrol_path_index: usize,

    /// Authored weapon binding and firing cadence state.
    pub combat: AiCombatState,

    /// Current normalized actor health in `0..=max_health`.
    pub health: f32,

    /// Maximum normalized actor health from the human actor scale.
    pub max_health: f32,

    /// Raw script-controlled invulnerability setting; positive prevents damage.
    pub script_invulnerability: i32,

    /// Whether positive damage triggers an immediate scripted kill.
    pub script_instant_death: bool,

    /// Script-configured death animation clip id, or `-1`.
    pub death_animation_id: i32,
}

impl AiAgent {
    /// Creates an idle agent with script-provided perception limits.
    #[must_use]
    pub fn new(
        id: i32,
        team: i32,
        position: WorldVector,
        yaw_degrees: f64,
        perception: AiPerception,
    ) -> Self {
        Self {
            id,
            team,
            position,
            yaw_degrees,
            state: AiAgentState::Idle,
            perception,
            target_id: None,
            target_position: None,
            patrol_nodes: Vec::new(),
            patrol_index: 0,
            last_engage_tick: 0,
            ready_to_fire: false,
            animation_clip_id: -1,
            soldier_task_id: -1,
            soldier_raw_task_index: None,
            ai_task_id: -1,
            destination: None,
            activation_task_id: None,
            activation_position: None,
            gunner_task_id: None,
            fire_aim_ticks: 0,
            fire_target_node: None,
            fire_target_position: None,
            graph_id: -1,
            path_nodes: Vec::new(),
            path_index: 0,
            move_run: false,
            patrol_path: Vec::new(),
            patrol_path_index: 0,
            combat: AiCombatState::default(),
            health: 1.0,
            max_health: 1.0,
            script_invulnerability: 0,
            script_instant_death: false,
            death_animation_id: -1,
        }
    }

    /// Records the authored soldier and HumanAI task ids bound to this agent.
    #[must_use]
    pub fn with_source_task_ids(mut self, soldier_task_id: i32, ai_task_id: i32) -> Self {
        self.soldier_task_id = soldier_task_id;
        self.ai_task_id = ai_task_id;

        self
    }

    /// Records the raw mission task index owning the soldier placement.
    #[must_use]
    pub fn with_source_raw_task_index(mut self, raw_task_index: usize) -> Self {
        self.soldier_raw_task_index = Some(raw_task_index);

        self
    }

    /// Binds the authored navigation graph identifier used by node orders.
    #[must_use]
    pub fn with_graph_id(mut self, graph_id: i32) -> Self {
        self.graph_id = graph_id;

        self
    }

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
                            self.position.offset_by(WorldVector::from_yz(1.0, 0.0)),
                            next.offset_by(WorldVector::from_yz(1.0, 0.0)),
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
            return advance_fire_order(self);
        }

        false
    }

    /// Updates perception from candidate hostile actors `(id, team, pos, los)`.
    pub fn perceive<'a, I>(&mut self, candidates: I, tick: u64) -> Option<i32>
    where
        I: IntoIterator<Item = &'a (i32, i32, WorldVector, bool)>,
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
        let candidates: Vec<&(i32, i32, WorldVector, bool)> = candidates.into_iter().collect();

        for (id, team, position, has_los) in candidates.iter().copied() {
            if *team == self.team || !*has_los {
                continue;
            }

            let offset = position.minus(self.position);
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
                selected = Some(*id);
                selected_position = Some(*position);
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
    fn aligned(
        &self,
        target: i32,
        candidates: &[&(i32, i32, WorldVector, bool)],
        yaw: f64,
    ) -> bool {
        let forward = WorldVector::horizontal(yaw.sin(), yaw.cos());
        let cos_aim = self.perception.aim_tolerance_degrees.to_radians().cos();

        for (id, _, position, _) in candidates {
            if *id != target {
                continue;
            }

            let offset = position.minus(self.position).normalized();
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
