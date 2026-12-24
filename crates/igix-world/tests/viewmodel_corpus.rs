//! Opt-in retail corpus checks for first-person hand and weapon meshes.

mod support;

/// Loads retail gameplay definitions from the corpus root.
fn corpus_definitions() -> igix_gameplay::definitions::GameplayDefinitions {
    let root = igix_assets::DataRoot::open(igix_test_support::corpus_root()).expect("root");

    igix_gameplay::definitions::GameplayDefinitions::load(&root).expect("definitions")
}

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

    for model_name in [
        "113_01_1",
        "109_03_1",
        "108_05_1",
        "1009_01_1",
        "1011_01_1",
        "1012_01_1",
        "1013_01_1",
    ] {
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

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_samples_loaded_action_clips_at_runtime() {
    let definitions = corpus_definitions();
    let scene = support::world_scene("location0/level4");
    let variant = scene
        .presentation
        .view_model
        .variants
        .iter()
        .find(|variant| {
            definitions.weapons.iter().any(|weapon| {
                weapon.identity.weapon_id == variant.weapon_id
                    && weapon.animations.fire.fire_primary >= 0
            })
        })
        .expect("animated variant");
    let weapon = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.identity.weapon_id == variant.weapon_id)
        .expect("weapon definition");
    let stand_clip = weapon.animations.core.stand;
    let fire_clip = weapon.animations.fire.fire_primary;

    assert_eq!(variant.stand_clip(), stand_clip);
    assert!(variant.has_clip(stand_clip));
    assert!(variant.has_clip(fire_clip));

    let stand = variant.pose(stand_clip, 0.0).expect("stand pose");
    let fire = variant.pose(fire_clip, 0.25).expect("fire pose");

    assert_eq!(stand.hand.len(), variant.hand.sections.len());
    assert_eq!(stand.weapon.len(), variant.weapon.sections.len());
    assert_eq!(stand.parts.len(), variant.parts.len());
    assert_eq!(fire.parts.len(), variant.parts.len());
    assert_eq!(fire.hand.len(), stand.hand.len());
    assert_ne!(stand.hand, fire.hand);
    assert!(variant.pose(-1, 0.0).is_none());
    assert!(variant.pose(999_999, 0.0).is_none());
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn glock_reload_clip_exposes_authored_animation_trigger_sounds() {
    let definitions = corpus_definitions();
    let glock = definitions
        .weapon_by_script_constant("WEAPON_ID_GLOCK")
        .expect("glock");
    let reload_sound_trigger = definitions
        .anim_triggers
        .iter()
        .find(|trigger| trigger.sound_name() == Some("glock_reload_1"))
        .expect("glock reload animation trigger")
        .trigger_id;
    let scene = support::world_scene("location0/level4");
    let variant = scene
        .presentation
        .view_model
        .variant(glock.identity.weapon_id)
        .expect("glock variant");
    let reload_clip = glock.animations.core.reload;
    let duration = variant
        .clip_duration(reload_clip)
        .expect("reload clip duration");
    let triggers = variant.clip_event_triggers_between(reload_clip, -1.0, duration);

    assert_eq!(triggers.len(), 3);
    assert!(triggers.contains(&reload_sound_trigger));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn glock_view_model_splits_weapon_body_and_dynamic_attachments() {
    use igix_world::viewmodel::ViewModelWeaponPartRole;

    let scene = support::world_scene("location0/level4");
    let glock = scene
        .presentation
        .view_model
        .variants
        .iter()
        .find(|variant| variant.weapon.model_name == "117_01_1")
        .expect("glock variant");

    assert_eq!(glock.weapon.attachments.len(), 3);
    assert_eq!(glock.parts.len(), 2);

    let clip = glock
        .parts
        .iter()
        .find(|part| part.role == ViewModelWeaponPartRole::Clip)
        .expect("gun clip part");
    let moving = glock
        .parts
        .iter()
        .find(|part| part.role == ViewModelWeaponPartRole::MovingPart)
        .expect("gun moving part");
    assert_eq!(clip.mesh.model_name, "117_03_1");
    assert_eq!(moving.mesh.model_name, "117_02_1");

    let total_sections =
        glock.weapon.sections.len() + clip.mesh.sections.len() + moving.mesh.sections.len();
    let total_vertices = glock
        .weapon
        .sections
        .iter()
        .chain(&clip.mesh.sections)
        .chain(&moving.mesh.sections)
        .map(|section| section.vertices.len())
        .sum::<usize>();
    assert_eq!(total_sections, 6);
    assert_eq!(total_vertices, 902);
    assert!(
        glock
            .weapon
            .sections
            .iter()
            .any(|section| section.texture_name.as_deref() == Some("1005_01_1"))
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn glock_dynamic_weapon_parts_follow_fire_and_reload_skeleton_bones() {
    use igix_world::viewmodel::ViewModelWeaponPartRole;

    let definitions = corpus_definitions();
    let glock = definitions
        .weapon_by_script_constant("WEAPON_ID_GLOCK")
        .expect("glock");
    let scene = support::world_scene("location0/level4");
    let variant = scene
        .presentation
        .view_model
        .variant(glock.identity.weapon_id)
        .expect("glock variant");
    let stand_clip = glock.animations.core.stand;
    let fire_clip = glock.animations.fire.fire_primary;
    let reload_clip = glock.animations.core.reload;
    let stand = variant.pose(stand_clip, 0.0).expect("stand pose");
    let fire_time = variant.clip_duration(fire_clip).expect("fire duration") * 0.25;
    let fire = variant.pose(fire_clip, fire_time).expect("fire pose");
    let reload_time = variant.clip_duration(reload_clip).expect("reload duration") * 0.33;
    let reload = variant.pose(reload_clip, reload_time).expect("reload pose");
    let moving_index = variant
        .parts
        .iter()
        .position(|part| part.role == ViewModelWeaponPartRole::MovingPart)
        .expect("moving part index");
    let clip_index = variant
        .parts
        .iter()
        .position(|part| part.role == ViewModelWeaponPartRole::Clip)
        .expect("clip index");

    assert_ne!(
        stand.parts[moving_index].sections,
        fire.parts[moving_index].sections
    );
    assert_ne!(
        stand.parts[clip_index].sections,
        reload.parts[clip_index].sections
    );
}
