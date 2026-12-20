//! Parent/child task links recovered from nested Unit argument placeholders.

use igix_qvm::{RecordedCall, Value};

/// Parent and child links over recorded callback call indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallTree {
    /// Direct child call indices for every recorded call.
    pub(crate) children: Vec<Vec<usize>>,

    /// Recorded call indices that remain roots.
    pub(crate) roots: Vec<usize>,
}

/// Builds parent/child links from trailing `Unit` placeholders in call arguments.
pub(crate) fn build_call_tree(calls: &[RecordedCall]) -> CallTree {
    let mut children = vec![Vec::new(); calls.len()];
    let mut stack = Vec::new();

    for (index, call) in calls.iter().enumerate() {
        let mut unit_count = 0_usize;

        for value in &call.arguments {
            if matches!(value, Value::Unit) {
                unit_count += 1;
            }
        }

        let start = stack.len().saturating_sub(unit_count);
        let direct: Vec<usize> = stack.drain(start..).collect();

        children[index] = direct;
        stack.push(index);
    }

    CallTree {
        children,
        roots: stack,
    }
}
