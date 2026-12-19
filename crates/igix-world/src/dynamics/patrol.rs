//! Patrol command lookup and closed-form character patrol descriptors.

use std::collections::{HashMap, HashSet};

use igix_mission::{MissionData, PatrolPathCommandRecord};

use crate::geometry::SceneTransform;
use crate::task_tree::{TaskTree, build_task_tree};

use super::PatrolBehavior;

/// Forward distance in metres travelled each way by a walking patrol.
const PATROL_HALF_LENGTH: f32 = 0.8;

/// Speed in metres per second for a patrol walk command.
const PATROL_WALK_SPEED: f32 = 1.25;

/// Speed in metres per second for a patrol run command.
const PATROL_RUN_SPEED: f32 = 2.8;

/// Mission task-tree indexes used to resolve patrol scripts for soldiers.
pub(super) struct PatrolLookup<'a> {
    /// Mission task tree.
    tree: TaskTree,

    /// Raw task indices of patrol path containers.
    path_indices: HashSet<usize>,

    /// Patrol command records keyed by raw task index.
    commands: HashMap<usize, &'a PatrolPathCommandRecord>,

    /// Raw task indices of human AI records.
    ai_indices: HashSet<usize>,
}

impl<'a> PatrolLookup<'a> {
    /// Builds lookup sets from one extracted mission.
    pub(super) fn new(mission: &'a MissionData) -> Self {
        let path_indices = mission
            .patrol_paths
            .iter()
            .map(|path| path.header.raw_task_index)
            .collect();
        let commands = mission
            .patrol_commands
            .iter()
            .map(|command| (command.header.raw_task_index, command))
            .collect();
        let ai_indices = mission
            .human_ai
            .iter()
            .map(|record| record.header.raw_task_index)
            .collect();

        Self {
            tree: build_task_tree(&mission.raw_tasks),
            path_indices,
            commands,
            ai_indices,
        }
    }

    /// Resolves a walking patrol for one soldier task when commands and AI exist.
    pub(super) fn patrol_for(
        &self,
        raw_task_index: usize,
        initial: SceneTransform,
    ) -> Option<PatrolBehavior> {
        let mut collect = PatrolCollect {
            tree: &self.tree,
            path_indices: &self.path_indices,
            commands: &self.commands,
            ai_indices: &self.ai_indices,
            commands_found: Vec::new(),
            has_ai: false,
        };

        collect.visit_children(raw_task_index);

        if !collect.has_ai {
            return None;
        }

        let speed = command_speed(&collect.commands_found)?;
        let (forward_x, forward_z) = super::forward_axes(initial).unwrap_or((1.0, 0.0));

        Some(PatrolBehavior {
            forward_x,
            forward_z,
            half_length: PATROL_HALF_LENGTH,
            speed,
        })
    }
}

/// Recursive collector for patrol commands and AI children under one task.
struct PatrolCollect<'a> {
    /// Mission task tree.
    tree: &'a TaskTree,

    /// Raw task indices of patrol path containers.
    path_indices: &'a HashSet<usize>,

    /// Patrol command records keyed by raw task index.
    commands: &'a HashMap<usize, &'a PatrolPathCommandRecord>,

    /// Raw task indices of human AI records.
    ai_indices: &'a HashSet<usize>,

    /// Collected patrol commands in task-tree order.
    commands_found: Vec<i32>,

    /// Whether a HumanAI child was found.
    has_ai: bool,
}

impl PatrolCollect<'_> {
    /// Visits all direct and nested children of one task index.
    fn visit_children(&mut self, parent: usize) {
        let Some(children) = self.tree.children.get(parent) else {
            return;
        };

        for &child in children {
            if self.ai_indices.contains(&child) {
                self.has_ai = true;
            }

            if self.path_indices.contains(&child) {
                self.collect_path_commands(child);
            }

            self.visit_children(child);
        }
    }

    /// Collects direct command children of one patrol path container.
    fn collect_path_commands(&mut self, path: usize) {
        let Some(children) = self.tree.children.get(path) else {
            return;
        };

        for &child in children {
            if let Some(command) = self.commands.get(&child) {
                self.commands_found.push(command.command);
            }
        }
    }
}

/// Selects patrol speed from the first walk or run command.
fn command_speed(commands: &[i32]) -> Option<f32> {
    for &command in commands {
        match command {
            2 => return Some(PATROL_WALK_SPEED),
            3 => return Some(PATROL_RUN_SPEED),
            _ => {}
        }
    }

    None
}
