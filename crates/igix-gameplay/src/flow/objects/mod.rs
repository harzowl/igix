//! Object task-state initialization, expression updates and interaction events.

pub(in crate::flow) mod anim;
mod api;
mod area;
mod audio;
mod door;
mod effects;
mod effects_step;
mod elevator;
mod events;
mod guard;
pub(in crate::flow) mod init;
mod presentation;
mod scamera;
mod special_steps;
pub(in crate::flow) mod spline;
mod state;
mod status;
mod steps;

pub(in crate::flow) use area::register_criteria_constants;
pub(in crate::flow) use init::{initialize_behavior, missing_field};
pub(in crate::flow) use state::{ObjectBehavior, ObjectState, initialize_task_state};
pub(in crate::flow) use status::apply_status_message_text;
