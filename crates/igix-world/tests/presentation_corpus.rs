//! Opt-in retail corpus tests for selectable object model variants.

mod support;

/// Verifies every presentation variant resolves its model and carries lighting.
fn assert_variants_lit(scene: &igix_world::WorldScene, context: &str) {
    for object in &scene.presentation.presentation_objects {
        assert!(object.variants.len() >= 2);

        for variant in &object.variants {
            assert_eq!(
                variant.model_name,
                scene.geometry.models[variant.mesh_index].model_name
            );
            assert!(
                variant.lightmap.is_some() || variant.shading.baked_vertex_colours.is_some(),
                "{context} task {} variant {} lacks lighting",
                object.raw_task_index,
                variant.model_name
            );
        }
    }
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_presentation_variants_resolve_terminal_and_explode_models() {
    let scene = support::world_scene("location0/level1");

    assert_eq!(scene.presentation.presentation_objects.len(), 27);
    assert_variants_lit(&scene, "level1");

    let terminal = scene
        .presentation
        .presentation_objects
        .iter()
        .find(|object| object.raw_task_index == 566)
        .expect("terminal 566 group");
    let names: Vec<&str> = terminal
        .variants
        .iter()
        .map(|variant| variant.model_name.as_str())
        .collect();

    assert_eq!(names, vec!["252_01_1", "203_02_1"]);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_levels_resolve_presentation_variant_models_with_lighting() {
    let mut total_groups = 0;

    for level in 1..=14 {
        let scene = support::world_scene(&format!("location0/level{level}"));
        let context = format!("level{level}");

        assert_variants_lit(&scene, &context);
        total_groups += scene.presentation.presentation_objects.len();
    }

    assert_eq!(total_groups, 464);
}
