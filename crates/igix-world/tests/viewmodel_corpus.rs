//! Opt-in retail corpus checks for first-person hand and weapon meshes.

mod support;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level4_view_model_loads_human_view_hand_and_weapon_on_bone_three() {
    let scene = support::world_scene("location0/level4");

    assert!(scene.view_model.is_loaded());

    let hand = scene.view_model.hand.as_ref().expect("hand mesh");
    let weapon = scene.view_model.weapon.as_ref().expect("weapon mesh");

    assert_eq!(hand.model_name, "005_01_1");
    assert_eq!(hand.sections.len(), 3);
    assert!(hand.sections.iter().all(|section| {
        section
            .texture_name
            .as_deref()
            .is_some_and(|name| name.starts_with("005_"))
            && section.texture_index.is_some()
            && !section.indices.is_empty()
    }));

    let hand_bounds = hand.bounds.expect("hand bounds");

    assert!(hand_bounds.min.z < -0.3 && hand_bounds.max.z > 0.1);
    assert!(hand_bounds.min.y < -0.6 && hand_bounds.max.y < 0.0);
    assert!(hand_bounds.max.x > 0.25 && hand_bounds.min.x < 0.0);

    assert_eq!(weapon.model_name, "133_01_1");
    assert_eq!(weapon.sections.len(), 4);
    assert!(weapon.sections.iter().any(|section| {
        section.texture_name.as_deref() == Some("133_01_1") && section.texture_index.is_some()
    }));

    let weapon_bounds = weapon.bounds.expect("weapon bounds");

    assert!(weapon_bounds.min.x > 0.0 && weapon_bounds.max.x < 0.3);
    assert!(weapon_bounds.min.y < -0.15 && weapon_bounds.max.y < 0.0);
    assert!(weapon_bounds.min.z < -0.5 && weapon_bounds.max.z > -0.3);
}
