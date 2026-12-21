//! Parent/child links recovered from nested `Task_New` unit placeholders.

use igix_qvm::Value;

use crate::RawTask;

/// Parsed parent/child links inferred from nested callback argument units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskTree {
    /// Direct children raw task indices in argument order.
    children: Vec<Vec<usize>>,

    /// Parent raw task index when nested inside another task call.
    parent: Vec<Option<usize>>,
}

impl TaskTree {
    /// Builds task children and parents from nested `Task_New` unit arguments.
    #[must_use]
    pub fn build(tasks: &[RawTask]) -> Self {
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

        Self { children, parent }
    }

    /// Returns direct children of one raw task index.
    #[must_use]
    pub fn children(&self, index: usize) -> &[usize] {
        self.children.get(index).map_or(&[], Vec::as_slice)
    }

    /// Returns the parent raw task index when one task is nested.
    #[must_use]
    pub fn parent(&self, index: usize) -> Option<usize> {
        self.parent.get(index).copied().flatten()
    }

    /// Returns every ancestor raw task index from nearest parent to root.
    #[must_use]
    pub fn ancestors(&self, index: usize) -> Vec<usize> {
        let mut ancestors = Vec::new();
        let mut cursor = self.parent(index);

        while let Some(parent) = cursor {
            ancestors.push(parent);
            cursor = self.parent(parent);
        }

        ancestors
    }

    /// Returns whether one task has an ancestor with the requested type name.
    #[must_use]
    pub fn has_ancestor_type(&self, tasks: &[RawTask], index: usize, type_name: &str) -> bool {
        self.ancestors(index).into_iter().any(|parent| {
            tasks
                .get(parent)
                .is_some_and(|task| task.type_name == type_name)
        })
    }

    /// Finds the first descendant of one raw task with the requested type name.
    #[must_use]
    pub fn find_descendant_type(
        &self,
        tasks: &[RawTask],
        index: usize,
        type_name: &str,
    ) -> Option<usize> {
        for &child in self.children(index) {
            let task = tasks.get(child)?;

            if task.type_name == type_name {
                return Some(child);
            }

            if let Some(found) = self.find_descendant_type(tasks, child, type_name) {
                return Some(found);
            }
        }

        None
    }
}
