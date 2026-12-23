//! Native AI graph navigation backed by authored node and route tables.

use std::collections::{BTreeMap, HashMap};

use igix_core::EnginePosition;
use igix_core::RawPosition;
use igix_mission::{
    AiGraphNodeRecord, AiGraphPoint, AiGraphRecord, MissionData, PatrolPathCommandRecord, TaskTree,
};

use crate::coords::{MissionOriginExt, RawPositionExt};
use crate::player::WorldVector;

/// One decoded authored patrol command and its parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationPatrolCommand {
    /// Play one authored animation clip.
    Animation {
        /// Animation clip identifier.
        clip_id: i32,
    },

    /// Wait for the authored 30 Hz tick count.
    Delay {
        /// Delay duration in 30 Hz ticks.
        ticks: i32,
    },

    /// Move to one graph node using walk or run gait.
    Move {
        /// Target graph node identifier.
        node_id: i32,

        /// Whether the step uses run mode instead of walk mode.
        run: bool,
    },

    /// Enter the authored crouched patrol state.
    Crouch,

    /// Face one graph node.
    LookAtNode {
        /// Target graph node identifier.
        node_id: i32,
    },

    /// Patrol block boundary marker.
    End,

    /// Stop the patrol action.
    Quit,

    /// Select requested movement speed.
    SetSpeed {
        /// Authored speed parameter.
        parameter: i32,
    },
}

/// One authored patrol path step carrying a decoded command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationPatrolStep {
    /// Decoded patrol command and parameter.
    pub command: NavigationPatrolCommand,
}

impl NavigationPatrolStep {
    /// Builds one step carrying a decoded command.
    const fn new(command: NavigationPatrolCommand) -> Self {
        Self { command }
    }
}

/// One route waypoint with its dense node identifier and render-local position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavigationWaypoint {
    /// Dense node identifier within the owning graph.
    pub node_id: i32,

    /// Render-local world position of the node origin.
    pub position: WorldVector,
}

/// Immutable loaded navigation graphs with mission-origin coordinate conversion.
#[derive(Debug, Clone, PartialEq)]
pub struct NavigationGraph {
    /// Loaded `AIGraph` records in mission task order.
    graphs: Vec<AiGraphRecord>,

    /// Mission player origin in engine-space metres.
    origin: EnginePosition,

    /// Authored patrol path node steps keyed by PatrolPath task id.
    patrol_paths: BTreeMap<i32, Vec<NavigationPatrolStep>>,

    /// Initial authored patrol animation clips keyed by PatrolPath task id.
    patrol_start_clips: BTreeMap<i32, i32>,
}

impl NavigationGraph {
    /// Builds navigation graphs from one loaded mission.
    #[must_use]
    pub fn from_mission(mission: &MissionData) -> Self {
        Self {
            graphs: mission.summary_state.ai_graphs.clone(),
            origin: mission.mission_origin_engine(),
            patrol_paths: build_patrol_paths(mission),
            patrol_start_clips: build_patrol_start_clips(mission),
        }
    }

    /// Returns the authored graph-node steps for one patrol path task id.
    #[must_use]
    pub fn patrol_path(&self, task_id: i32) -> Option<&[NavigationPatrolStep]> {
        self.patrol_paths.get(&task_id).map(Vec::as_slice)
    }

    /// Returns the authored starting animation clip for one patrol path task id.
    #[must_use]
    pub fn patrol_start_clip(&self, task_id: i32) -> Option<i32> {
        self.patrol_start_clips.get(&task_id).copied()
    }

    /// Returns the number of loaded navigation graphs.
    #[must_use]
    pub fn graph_count(&self) -> usize {
        self.graphs.len()
    }

    /// Returns the total number of nodes across all loaded graphs.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.graphs.iter().map(|graph| graph.nodes().len()).sum()
    }

    /// Finds one loaded graph by its script task id.
    #[must_use]
    pub fn graph(&self, task_id: i32) -> Option<&AiGraphRecord> {
        self.graphs.iter().find(|graph| graph.task_id() == task_id)
    }

    /// Converts one graph raw world point into gameplay render-local coordinates.
    fn local_position(&self, point: AiGraphPoint) -> WorldVector {
        RawPosition {
            x: point.x,
            y: point.y,
            z: point.z,
        }
        .raw_to_local(self.origin)
    }

    /// Returns one node's render-local position when the graph and node exist.
    #[must_use]
    pub fn node_position(&self, task_id: i32, node_id: i32) -> Option<WorldVector> {
        self.graph(task_id)?
            .node_world_raw(node_id)
            .map(|point| self.local_position(point))
    }

    /// Finds the nearest eligible node to a render-local position.
    ///
    /// The score mirrors the retail radius-adjusted raw-space test while
    /// working in render-local metres. Returns `None` for missing graphs.
    #[must_use]
    pub fn nearest_node(
        &self,
        task_id: i32,
        position: WorldVector,
        include_view: bool,
    ) -> Option<i32> {
        let graph = self.graph(task_id)?;
        let mut best: Option<(i32, f64)> = None;

        for node in graph.nodes() {
            if !include_view && node.criteria.view {
                continue;
            }

            let score = node_score(self, graph, node, position);

            if best.is_none_or(|(_, previous)| score < previous) {
                best = Some((node.id, score));
            }
        }

        best.map(|(id, _)| id)
    }

    /// Returns the node-id hop sequence after `from` ending at `to`.
    #[must_use]
    pub fn route_hops(&self, task_id: i32, from: i32, to: i32) -> Option<Vec<i32>> {
        self.graph(task_id)?.route_hops(from, to)
    }

    /// Reports whether the nearest non-view node to a local position is a stair node.
    #[must_use]
    pub fn position_is_stair(&self, task_id: i32, position: WorldVector) -> bool {
        self.graph(task_id)
            .and_then(|graph| {
                self.nearest_node(task_id, position, false)
                    .and_then(|node_id| graph.node(node_id))
            })
            .is_some_and(|node| node.criteria.stair)
    }

    /// Selects a reachable non-view node beyond `threshold` from an event position.
    #[must_use]
    pub fn panic_node(
        &self,
        task_id: i32,
        position: WorldVector,
        event_position: WorldVector,
        threshold: f64,
    ) -> Option<i32> {
        let threshold = threshold.max(0.0);

        self.select_route_node(task_id, position, event_position, true, |_, from_event| {
            from_event > threshold
        })
    }

    /// Selects a reachable non-view cover node near the agent avoiding the threat.
    #[must_use]
    pub fn cover_node(
        &self,
        task_id: i32,
        position: WorldVector,
        threat_position: WorldVector,
        max_distance: f64,
    ) -> Option<i32> {
        let max_distance = max_distance.max(0.0);

        self.select_route_node(
            task_id,
            position,
            threat_position,
            false,
            |from_agent, _| from_agent <= max_distance,
        )
    }

    /// Finds the reachable non-view node with the best threat-distance score.
    fn select_route_node(
        &self,
        task_id: i32,
        position: WorldVector,
        threat_position: WorldVector,
        exclude_nearest: bool,
        eligible: impl Fn(f64, f64) -> bool,
    ) -> Option<i32> {
        let graph = self.graph(task_id)?;
        let nearest = self.nearest_node(task_id, position, false)?;
        let mut best: Option<(i32, f64)> = None;

        for node in graph.nodes() {
            if node.criteria.view || (exclude_nearest && node.id == nearest) {
                continue;
            }

            let point = graph.node_world_raw(node.id)?;
            let candidate = self.local_position(point);
            let from_agent = candidate.minus(position).length();
            let from_threat = candidate.minus(threat_position).length();

            if from_agent <= 1.0e-4
                || !eligible(from_agent, from_threat)
                || self.route_hops(task_id, nearest, node.id).is_none()
            {
                continue;
            }

            let score = from_threat - from_agent * 0.1;

            if best.is_none_or(|(_, previous)| score > previous) {
                best = Some((node.id, score));
            }
        }

        best.map(|(node_id, _)| node_id)
    }

    /// Resolves a route from a render-local position to one target node.
    ///
    /// The returned waypoints begin at the next node after the nearest start
    /// node and end at the target node. An empty vector means the start node
    /// already equals the target.
    #[must_use]
    pub fn route_to_node(
        &self,
        task_id: i32,
        position: WorldVector,
        target_node: i32,
    ) -> Option<Vec<NavigationWaypoint>> {
        let nearest = self.nearest_node(task_id, position, false)?;
        let hops = self.route_hops(task_id, nearest, target_node)?;

        hops.into_iter()
            .map(|node_id| {
                Some(NavigationWaypoint {
                    node_id,
                    position: self.node_position(task_id, node_id)?,
                })
            })
            .collect()
    }
}

/// Converts one authored patrol path command into a typed command step.
fn patrol_step(command: &PatrolPathCommandRecord) -> Option<NavigationPatrolStep> {
    let decoded = match command.command {
        0 => NavigationPatrolCommand::Animation {
            clip_id: command.parameter,
        },
        1 => NavigationPatrolCommand::Delay {
            ticks: command.parameter.max(0),
        },
        2 => NavigationPatrolCommand::Move {
            node_id: command.parameter,
            run: false,
        },
        3 => NavigationPatrolCommand::Move {
            node_id: command.parameter,
            run: true,
        },
        4 => NavigationPatrolCommand::Crouch,
        5 => NavigationPatrolCommand::LookAtNode {
            node_id: command.parameter,
        },
        6 => NavigationPatrolCommand::End,
        7 => NavigationPatrolCommand::Quit,
        8 => NavigationPatrolCommand::SetSpeed {
            parameter: command.parameter,
        },
        _ => return None,
    };

    if matches!(
        decoded,
        NavigationPatrolCommand::Move { node_id, .. }
            | NavigationPatrolCommand::LookAtNode { node_id }
            if node_id < 0
    ) {
        return None;
    }

    Some(NavigationPatrolStep::new(decoded))
}

/// Task-tree lookup of authored commands for one mission.
struct PatrolCommandIndex<'a> {
    /// Snapshot of mission task parent/child relationships.
    tree: TaskTree,

    /// Command records keyed by their raw task index.
    commands: HashMap<usize, &'a PatrolPathCommandRecord>,
}

impl<'a> PatrolCommandIndex<'a> {
    /// Builds the command lookup for one mission.
    fn new(mission: &'a MissionData) -> Self {
        let tree = TaskTree::build(&mission.world_state.raw_tasks);
        let commands = mission
            .model_state
            .patrol_commands
            .iter()
            .map(|command| (command.header.raw_task_index, command))
            .collect();

        Self { tree, commands }
    }

    /// Iterates authored commands attached directly to one patrol path.
    fn children(
        &self,
        raw_task_index: usize,
    ) -> impl Iterator<Item = &'a PatrolPathCommandRecord> + '_ {
        self.tree
            .children(raw_task_index)
            .iter()
            .filter_map(|child| self.commands.get(child).copied())
    }
}

/// Builds authored patrol path node sequences keyed by PatrolPath task id.
fn build_patrol_paths(mission: &MissionData) -> BTreeMap<i32, Vec<NavigationPatrolStep>> {
    let index = PatrolCommandIndex::new(mission);
    let mut paths = BTreeMap::new();

    for path in &mission.model_state.patrol_paths {
        let steps: Vec<NavigationPatrolStep> = index
            .children(path.header.raw_task_index)
            .filter_map(patrol_step)
            .collect();

        if !steps.is_empty() && path.header.task_id >= 0 {
            paths.insert(path.header.task_id, steps);
        }
    }

    paths
}

/// Builds starting animation clips keyed by PatrolPath task id.
fn build_patrol_start_clips(mission: &MissionData) -> BTreeMap<i32, i32> {
    let index = PatrolCommandIndex::new(mission);
    let mut clips = BTreeMap::new();

    for path in &mission.model_state.patrol_paths {
        if path.header.task_id < 0 {
            continue;
        }

        let clip = index
            .children(path.header.raw_task_index)
            .filter_map(patrol_step)
            .find_map(|step| match step.command {
                NavigationPatrolCommand::Animation { clip_id } => Some(clip_id),
                _ => None,
            });

        if let Some(clip) = clip {
            clips.insert(path.header.task_id, clip);
        }
    }

    clips
}

/// Computes the radius-adjusted local-space score for one graph node.
fn node_score(
    navigation: &NavigationGraph,
    graph: &AiGraphRecord,
    node: &AiGraphNodeRecord,
    position: WorldVector,
) -> f64 {
    let Some(point) = graph.node_world_raw(node.id) else {
        return f64::INFINITY;
    };

    navigation.local_position(point).minus(position).length() - f64::from(node.radius)
}
