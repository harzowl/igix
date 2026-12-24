//! Presentation variant selection helper tests.

use crate::object_presentation::{
    breakable_object_active, magic_object_model_active, presentation_variant_active,
};
use igix_world::{ExplodeMagicObjectEffect, ExplodeMagicObjectState};

#[test]
fn presentation_variant_matches_selected_model_case_insensitively() {
    assert!(presentation_variant_active(Some("ABC_01"), "abc_01"));
    assert!(presentation_variant_active(Some("abc_01"), "ABC_01"));
    assert!(!presentation_variant_active(Some("202_02_1"), "202_01_1"));
    assert!(!presentation_variant_active(None, "202_01_1"));
}

#[test]
fn magic_object_model_selection_switches_from_intact_to_destroyed() {
    let mut state = ExplodeMagicObjectState {
        placement_index: 3,
        raw_task_index: 9,
        model_instance_index: 0,
        attachment_path: vec![1],
        position: igix_core::RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        accumulated_blast: 0.0,
        threshold: 1.0,
        destroyed: false,
        intact_model: "300_01_1".to_owned(),
        destroyed_model: "300_02_1".to_owned(),
        sound_name: "explo_02_m".to_owned(),
        effect: ExplodeMagicObjectEffect {
            horizontal_scale: 2.0,
            vertical_scale: 5.0,
            owner_parameter: 3.0,
            auxiliary_parameter: 0.0,
            fragment_count: 5,
            fireball_count: 2,
        },
    };

    assert!(magic_object_model_active(&state, "300_01_1"));
    assert!(!magic_object_model_active(&state, "300_02_1"));

    state.destroyed = true;

    assert!(!magic_object_model_active(&state, "300_01_1"));
    assert!(magic_object_model_active(&state, "300_02_1"));
}

#[test]
fn broken_world_object_hides_only_its_placement_tag() {
    assert!(breakable_object_active(&[], 5));
    assert!(breakable_object_active(&[6], 5));
    assert!(!breakable_object_active(&[5, 6], 5));
}
