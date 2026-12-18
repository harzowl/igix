//! Parent/child links recovered from nested `Task_New` unit placeholders.

use igix_mission::RawTask;
use igix_qvm::Value;

/// Parsed parent/child links inferred from nested callback argument units.
pub(crate) struct TaskTree {
    /// Direct children raw task indices in argument order.
    pub(crate) children: Vec<Vec<usize>>,

    /// Parent raw task index when nested inside another task call.
    pub(crate) parent: Vec<Option<usize>>,
}

/// Builds task children and parents from nested `Task_New` unit arguments.
pub(crate) fn build_task_tree(tasks: &[RawTask]) -> TaskTree {
    let mut children = vec![Vec::new(); tasks.len()];
    let mut parent = vec![None; tasks.len()];
    let mut stack: Vec<usize> = Vec::new();

    for (index, task) in tasks.iter().enumerate() {
        let unit_count = task
            .arguments
            .iter()
            .filter(|value| matches!(value, Value::Unit))
            .count();
        let start = stack.len().saturating_sub(unit_count);
        let task_children: Vec<usize> = stack.drain(start..).collect();

        for &child in &task_children {
            parent[child] = Some(index);
        }

        children[index] = task_children;
        stack.push(index);
    }

    TaskTree { children, parent }
}
