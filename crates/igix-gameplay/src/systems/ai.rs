//! Deterministic AI perception, patrol state transitions and event dispatch.

use crate::player::WorldVector;

/// Perception limits loaded from AI type and difficulty tables.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiPerception {
    /// Half-angle of the forward vision cone in degrees.
    pub cone_half_angle_degrees: f64,

    /// Maximum sight distance in metres.
    pub sight_range: f64,

    /// Hearing radius for noise events in metres.
    pub hearing_range: f64,

    /// Half-angle of the weapon firing cone in degrees.
    pub aim_tolerance_degrees: f64,
}

/// AI behaviour state values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiAgentState {
    /// Idle without current target.
    Idle,

    /// Following patrol commands.
    Patrol,

    /// Alert and investigating a stimulus.
    Alert,

    /// Engaged with a target.
    Engage,

    /// Dead and inactive.
    Dead,
}

/// Script/event inputs delivered to one AI agent.
#[derive(Debug, Clone, PartialEq)]
pub enum AiEvent {
    /// Noise stimulus at a world position.
    Noise {
        /// Stimulus world position.
        position: WorldVector,

        /// Audible radius in metres.
        radius: f64,
    },

    /// Damage stimulus from an attacker.
    Damage {
        /// Damage amount received.
        amount: f32,

        /// Attacker actor id.
        attacker_id: i32,
    },

    /// Alarm state change.
    Alarm {
        /// Whether alarm became active.
        active: bool,
    },

    /// Patrol waypoint command sequence.
    Patrol {
        /// Waypoint indices or node ids in command order.
        nodes: Vec<i32>,
    },

    /// Kill notification.
    Dead,
}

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
            patrol_nodes: Vec::new(),
            patrol_index: 0,
            last_engage_tick: 0,
            ready_to_fire: false,
            animation_clip_id: -1,
        }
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
        let forward = WorldVector::new(yaw.sin(), 0.0, yaw.cos());
        let cone = self.perception.cone_half_angle_degrees.to_radians().cos();
        let mut selected = None;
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
            }
        }

        if let Some(target) = selected {
            self.target_id = Some(target);
            self.state = AiAgentState::Engage;
            self.last_engage_tick = tick;
            self.ready_to_fire = self.aligned(target, &candidates, yaw);
        } else if self.state == AiAgentState::Engage {
            self.state = AiAgentState::Alert;
            self.target_id = None;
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
        let forward = WorldVector::new(yaw.sin(), 0.0, yaw.cos());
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
            AiEvent::Dead => {
                self.state = AiAgentState::Dead;
                self.ready_to_fire = false;
            }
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
