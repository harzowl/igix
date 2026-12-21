//! Authored patrol command lookup and navigation-graph waypoint construction.

use std::collections::{HashMap, HashSet};

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::{AiGraphPoint, AiGraphRecord, MissionData, PatrolPathCommandRecord, TaskTree};

use super::{PatrolBehavior, PatrolLeg, PatrolWaypoint};

/// Patrol command code selecting walk-to-node movement.
const PATROL_COMMAND_WALK: i32 = 2;

/// Patrol command code selecting run-to-node movement.
const PATROL_COMMAND_RUN: i32 = 3;

/// Minimum leg length in metres treated as a real movement segment.
const MIN_LEG_LENGTH: f32 = 1.0e-4;

/// Walk and run locomotion speeds used for authored patrol commands.
#[derive(Debug, Clone, Copy)]
pub(super) struct PatrolSpeeds {
    /// Movement speed in metres per second for walk patrol commands.
    pub(super) walk: f32,

    /// Movement speed in metres per second for run patrol commands.
    pub(super) run: f32,
}

/// One authored patrol command paired with its graph-node parameter.
#[derive(Debug, Clone, Copy)]
struct PatrolCommand {
    /// Patrol command code selecting walk or run travel.
    command: i32,

    /// Navigation-graph node identifier addressed by the command.
    node_id: i32,
}

/// Mission task-tree indexes used to resolve patrol scripts for soldiers.
pub(super) struct PatrolLookup<'a> {
    /// Mission task tree.
    tree: TaskTree,

    /// Raw task indices of patrol path containers.
    path_indices: HashSet<usize>,

    /// Patrol command records keyed by raw task index.
    commands: HashMap<usize, &'a PatrolPathCommandRecord>,

    /// Navigation graph id keyed by HumanAI raw task index.
    ai_graph_ids: HashMap<usize, i32>,

    /// Loaded navigation graph records keyed by script task id.
    graphs: HashMap<i32, &'a AiGraphRecord>,

    /// Mission player origin in engine-space metres.
    origin: EnginePosition,

    /// Loaded locomotion walk speed in metres per second.
    walk_speed: Option<f32>,

    /// Loaded locomotion run speed in metres per second.
    run_speed: Option<f32>,
}

impl<'a> PatrolLookup<'a> {
    /// Builds lookup sets from one extracted mission and loaded locomotion speeds.
    pub(super) fn new(
        mission: &'a MissionData,
        origin: EnginePosition,
        speeds: Option<PatrolSpeeds>,
    ) -> Self {
        let path_indices = mission
            .model_state
            .patrol_paths
            .iter()
            .map(|path| path.header.raw_task_index)
            .collect();
        let commands = mission
            .model_state
            .patrol_commands
            .iter()
            .map(|command| (command.header.raw_task_index, command))
            .collect();
        let ai_graph_ids = mission
            .model_state
            .human_ai
            .iter()
            .map(|record| (record.header.raw_task_index, record.graph_id))
            .collect();
        let graphs = mission
            .summary_state
            .ai_graphs
            .iter()
            .map(|graph| (graph.task_id(), graph))
            .collect();

        Self {
            tree: TaskTree::build(&mission.world_state.raw_tasks),
            path_indices,
            commands,
            ai_graph_ids,
            graphs,
            origin,
            walk_speed: speeds.map(|speeds| speeds.walk),
            run_speed: speeds.map(|speeds| speeds.run),
        }
    }

    /// Resolves authored graph-waypoint patrol motion for one soldier task.
    pub(super) fn patrol_for(&self, raw_task_index: usize) -> Option<PatrolBehavior> {
        let mut collect = PatrolCollect {
            tree: &self.tree,
            path_indices: &self.path_indices,
            commands: &self.commands,
            ai_graph_ids: &self.ai_graph_ids,
            commands_found: Vec::new(),
            graph_id: None,
        };

        collect.visit_children(raw_task_index);

        let graph_id = collect.graph_id?;
        let graph = self.graphs.get(&graph_id)?;
        let waypoints = self.waypoints(&collect.commands_found, graph);

        build_patrol_behavior(waypoints)
    }

    /// Converts walk/run patrol commands into graph-node local waypoints.
    fn waypoints(&self, commands: &[PatrolCommand], graph: &AiGraphRecord) -> Vec<PatrolWaypoint> {
        commands
            .iter()
            .filter_map(|command| {
                let speed = self.command_speed(command.command)?;
                let point = graph.node_world_raw(command.node_id)?;

                Some(PatrolWaypoint {
                    position: raw_point_to_render(point, self.origin),
                    speed,
                })
            })
            .collect()
    }
}

impl PatrolLookup<'_> {
    /// Maps one patrol command code to its loaded walk or run speed.
    fn command_speed(&self, command: i32) -> Option<f32> {
        match command {
            PATROL_COMMAND_WALK => self.walk_speed,
            PATROL_COMMAND_RUN => self.run_speed,
            _ => None,
        }
    }
}

/// Converts one raw graph point into render-local metres.
fn raw_point_to_render(point: AiGraphPoint, origin: EnginePosition) -> RenderPosition {
    RawPosition {
        x: point.x,
        y: point.y,
        z: point.z,
    }
    .to_engine()
    .rebase(origin)
}

/// Builds cyclic patrol legs from ordered node waypoints.
fn build_patrol_behavior(waypoints: Vec<PatrolWaypoint>) -> Option<PatrolBehavior> {
    if waypoints.len() < 2 {
        return None;
    }

    let count = waypoints.len();
    let mut legs = Vec::with_capacity(count);

    for index in 0..count {
        let next = (index + 1) % count;
        let start = waypoints[index].position;
        let end = waypoints[next].position;
        let speed = waypoints[next].speed;

        if !speed.is_finite() || speed <= 0.0 {
            continue;
        }

        let length = distance(start, end);

        if length > MIN_LEG_LENGTH {
            legs.push(patrol_leg(start, end, speed));
        }
    }

    if legs.is_empty() {
        return None;
    }

    Some(PatrolBehavior { legs })
}

/// Builds one cyclic patrol leg with its authored speed.
fn patrol_leg(start: RenderPosition, end: RenderPosition, speed: f32) -> PatrolLeg {
    PatrolLeg { start, end, speed }
}

/// Returns the Euclidean distance between two render-local positions.
fn distance(first: RenderPosition, second: RenderPosition) -> f32 {
    let dx = first.x - second.x;
    let dy = first.y - second.y;
    let dz = first.z - second.z;

    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Recursive collector for patrol commands and AI graph ids under one task.
struct PatrolCollect<'a> {
    /// Mission task tree.
    tree: &'a TaskTree,

    /// Raw task indices of patrol path containers.
    path_indices: &'a HashSet<usize>,

    /// Patrol command records keyed by raw task index.
    commands: &'a HashMap<usize, &'a PatrolPathCommandRecord>,

    /// Navigation graph ids keyed by HumanAI raw task index.
    ai_graph_ids: &'a HashMap<usize, i32>,

    /// Collected command and parameter pairs in task-tree order.
    commands_found: Vec<PatrolCommand>,

    /// Navigation graph id from the first HumanAI child found.
    graph_id: Option<i32>,
}

impl PatrolCollect<'_> {
    /// Visits all direct and nested children of one task index.
    fn visit_children(&mut self, parent: usize) {
        for &child in self.tree.children(parent) {
            if let Some(&graph_id) = self.ai_graph_ids.get(&child)
                && self.graph_id.is_none()
            {
                self.graph_id = Some(graph_id);
            }

            if self.path_indices.contains(&child) {
                self.collect_path_commands(child);
            }

            self.visit_children(child);
        }
    }

    /// Collects direct command children of one patrol path container.
    fn collect_path_commands(&mut self, path: usize) {
        for &child in self.tree.children(path) {
            if let Some(command) = self.commands.get(&child) {
                self.commands_found.push(PatrolCommand {
                    command: command.command,
                    node_id: command.parameter,
                });
            }
        }
    }
}
