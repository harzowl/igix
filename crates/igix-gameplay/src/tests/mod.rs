//! Unit and opt-in corpus tests for gameplay data loading.

/// Asserts that one drained event list contains a named object sound request.
pub(crate) fn assert_object_sound_event(
    events: &[crate::flow::MissionObjectEvent],
    expected: &str,
) {
    assert!(events.iter().any(|event| matches!(
        event,
        crate::flow::MissionObjectEvent::ObjectSound { sound_name, .. } if sound_name == expected
    )));
}

mod ai_config;
mod ai_evasive;
mod anim_task;
mod collision;
mod conditional_sound;
mod cutscene_objects;
mod definitions;
mod effects_qvm;
mod effects_runtime;
mod explosion_events;
mod fences;
pub(crate) mod fixtures;
mod flow;
mod flow_areas;
mod flow_cutscene;
mod flow_cutscene_filter;
mod flow_defaults;
mod flow_status;
mod flow_support;
mod gameplay_fields;
mod loader;
mod localization;
mod movement;
pub(crate) mod navigation;
mod object_audio;
mod object_behaviors;
mod object_defaults;
mod object_interactions;
mod object_selection;
mod object_support;
mod objects;
mod player;
mod player_fire;
mod player_profile;
mod player_sounds;
mod projection;
mod script_families;
mod script_helpers;
mod stationary_gun;
mod systems;
