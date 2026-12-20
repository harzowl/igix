//! Object task-state initialization, expression updates and interaction events.

mod events;
mod state;
mod steps;

pub(in crate::flow) use state::{ObjectState, initialize_task_state};
