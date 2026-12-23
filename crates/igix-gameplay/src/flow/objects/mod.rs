//! Object task-state initialization, expression updates and interaction events.

pub(in crate::flow) mod ambient;
mod anim;
mod api;
mod area;
mod attachment;
mod audio;
mod computer;
mod door;
mod effects;
mod effects_step;
mod elevator;
mod events;
mod guard;
pub(in crate::flow) mod init;
mod input;
mod presentation;
mod scamera;
mod special_steps;
pub(in crate::flow) mod spline;
mod state;
mod status;
mod steps;

pub use api::FenceActivityState;
pub(in crate::flow) use area::register_criteria_constants;
pub(in crate::flow) use attachment::derives_from_object_base;
pub(crate) use input::HumanInputConfig;
pub(in crate::flow) use state::{ObjectBehavior, ObjectState};
pub(in crate::flow) use status::apply_status_message_text;
