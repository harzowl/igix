//! Opt-in retail corpus checks for first-person hand and weapon meshes.

mod support;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level4_view_model_loads_human_view_hand_and_weapon_on_bone_three() {
    let scene = support::world_scene("location0/level4");

    assert!(scene.presentation.view_model.is_loaded());

    let initial_id = scene
        .presentation
        .view_model
        .initial_weapon_id()
        .expect("initial weapon");
    let variant = scene
        .presentation
        .view_model
        .variant(initial_id)
        .expect("initial variant");
    let hand = &variant.hand;
    let weapon = &variant.weapon;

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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_loads_selectable_cycle_weapon_variants() {
    let scene = support::world_scene("location0/level4");

    assert_eq!(scene.presentation.view_model.variants.len(), 18);

    for model_name in ["133_01_1", "103_01_1", "117_01_1", "108_01_1"] {
        assert!(
            scene
                .presentation
                .view_model
                .variants
                .iter()
                .any(|variant| variant.weapon.model_name == model_name),
            "missing view-model variant for {model_name}"
        );
    }

    let knife = scene
        .presentation
        .view_model
        .variants
        .iter()
        .find(|variant| variant.weapon.model_name == "133_01_1")
        .expect("knife variant");
    let mp5 = scene
        .presentation
        .view_model
        .variants
        .iter()
        .find(|variant| variant.weapon.model_name == "103_01_1")
        .expect("mp5 variant");

    assert_ne!(knife.weapon_id, mp5.weapon_id);
    assert_eq!(knife.hand.model_name, "005_01_1");
    assert_eq!(mp5.hand.model_name, "005_01_1");
    assert_ne!(knife.hand.bounds, mp5.hand.bounds);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn world_loads_transient_weapon_effect_models_and_gun_model_points() {
    let scene = support::world_scene("location0/level4");

    for model_name in ["113_01_1", "109_03_1", "108_05_1"] {
        let model = scene
            .presentation
            .effect_models
            .mesh(model_name)
            .unwrap_or_else(|| panic!("missing transient effect model {model_name}"));

        assert_eq!(model.model_name, model_name);
        assert!(
            model
                .sections
                .iter()
                .any(|section| !section.vertices.is_empty() && section.texture_index.is_some()),
            "effect model {model_name} has no textured geometry"
        );
    }

    for model_name in ["117_01_1", "103_01_1"] {
        let variant = scene
            .presentation
            .view_model
            .variants
            .iter()
            .find(|variant| variant.weapon.model_name == model_name)
            .unwrap_or_else(|| panic!("missing view-model variant {model_name}"));

        assert!(
            variant.weapon.magic_vertices.len() > 3,
            "weapon model {model_name} lacks loaded point 3"
        );
    }
}
