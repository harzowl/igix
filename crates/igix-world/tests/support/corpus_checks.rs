//! Shared corpus assertions for level 1 static world checks.

mod object_lightmaps;

pub mod lighting;
pub mod spawn;
pub mod terrain;

use igix_mission::{MissionData, TaskTree};
use igix_world::{PlacementKind, PlacementLightingEffect, WorldScene};

fn verify_alpha_section_states(scene: &WorldScene) {
    let tree = scene
        .geometry
        .models
        .iter()
        .find(|model| model.model_name == "905_01_1")
        .expect("tree sprite model");
    assert!(tree.sections.iter().all(|section| {
        section.texture_name.as_deref() == Some("905_01_1_argb8888")
            && section.draw_state == igix_world::MaterialDrawState::model_sprite()
    }));

    let fence = scene
        .geometry
        .models
        .iter()
        .find(|model| model.model_name == "303_02_1")
        .expect("chain-link fence model");

    for texture in ["302_03_1_argb8888", "302_01_1_argb8888"] {
        assert!(fence.sections.iter().any(|section| {
            section.texture_name.as_deref() == Some(texture)
                && section.draw_state == igix_world::MaterialDrawState::model_sprite()
        }));
    }

    assert!(fence.sections.iter().any(|section| {
        section.texture_name.as_deref() == Some("302_02_1")
            && section.draw_state == igix_world::MaterialDrawState::model_section()
    }));
}

pub fn verify_models(scene: &WorldScene, data: &MissionData) {
    assert_eq!(scene.geometry.placements.len(), 943);
    assert_eq!(
        scene.geometry.placements.len(),
        data.world_state.buildings.len()
            + data.world_state.rigid_objects.len()
            + data.world_state.doors.len()
            + 80
            + 375
            + 19
            + 3
            + 26
            + 11
    );
    verify_placement_counts(scene);
    verify_model_meshes(scene);
    verify_alpha_section_states(scene);
    verify_object_lighting_effects(scene, data);
    object_lightmaps::verify_object_lightmaps(scene);
}

/// Asserts authored rigid-object and spline dirlight effects reach placements.
fn verify_object_lighting_effects(scene: &WorldScene, data: &MissionData) {
    for rigid in &data.world_state.rigid_objects {
        let expected = PlacementLightingEffect::from_authored(
            rigid.dirlight_ambient_effect,
            rigid.dirlight_angular_effect,
        );
        let placement = scene
            .geometry
            .placements
            .iter()
            .find(|placement| {
                placement.kind == PlacementKind::RigidObject
                    && placement.raw_task_index == rigid.header.raw_task_index
            })
            .expect("rigid placement");

        assert_eq!(placement.shading.lighting_effect, expected);
    }

    let tree = TaskTree::build(&data.world_state.raw_tasks);

    for spline in &data.effect_state.spline_objects {
        let expected = PlacementLightingEffect::from_authored(
            spline.dirlight_ambient_effect,
            spline.dirlight_angular_effect,
        );
        let ordered =
            igix_mission::ordered_spline_waypoints(data, &tree, spline.header.raw_task_index);

        for waypoint in ordered.iter().skip(1) {
            if let Some(placement) = scene.geometry.placements.iter().find(|placement| {
                placement.kind == PlacementKind::SplineSegment
                    && placement.raw_task_index == waypoint.header.raw_task_index
            }) {
                assert_eq!(placement.shading.lighting_effect, expected);
            }
        }
    }
}

/// Checks placement counts for each task family in the level-1 scene.
fn verify_placement_counts(scene: &WorldScene) {
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::Building),
            super::placement_count(scene, PlacementKind::RigidObject),
            super::placement_count(scene, PlacementKind::Door),
        ),
        (26, 380, 23)
    );
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::Fence),
            super::placement_count(scene, PlacementKind::Switch),
            super::placement_count(scene, PlacementKind::Terminal),
            super::placement_count(scene, PlacementKind::ExplodeObject),
            super::placement_count(scene, PlacementKind::SecurityCamera),
            super::placement_count(scene, PlacementKind::Wire),
            super::placement_count(scene, PlacementKind::SplineSegment),
            super::placement_count(scene, PlacementKind::Attachment),
            super::placement_count(scene, PlacementKind::GunPickup),
            super::placement_count(scene, PlacementKind::AmmoPickup),
        ),
        (1, 6, 2, 6, 10, 3, 19, 375, 6, 5)
    );
    verify_dynamic_family_counts(scene);
    verify_attachment_and_spline_models(scene);
}

/// Checks newer model-family placement counts in the level-1 scene.
fn verify_dynamic_family_counts(scene: &WorldScene) {
    assert_eq!(
        (
            super::placement_count(scene, PlacementKind::HumanSoldier),
            super::placement_count(scene, PlacementKind::Car),
            super::placement_count(scene, PlacementKind::Heli),
            super::placement_count(scene, PlacementKind::Plane),
            super::placement_count(scene, PlacementKind::Train),
            super::placement_count(scene, PlacementKind::AiStationaryGunHolder),
            super::placement_count(scene, PlacementKind::HumanSoldierFemale),
            super::placement_count(scene, PlacementKind::HumanSoldierRpg),
            super::placement_count(scene, PlacementKind::EnemyWeapon),
        ),
        (29, 1, 2, 0, 23, 0, 0, 0, 26)
    );
}

/// Returns whether a scene placement matches one kind and model name.
fn has_placement(scene: &WorldScene, kind: PlacementKind, model: &str) -> bool {
    scene
        .geometry
        .placements
        .iter()
        .any(|placement| placement.kind == kind && placement.model_name == model)
}

/// Checks attachment and spline segment presence and placement ordering.
fn verify_attachment_and_spline_models(scene: &WorldScene) {
    for ladder in ["314_01_1", "400_17_1", "400_18_1", "417_02_1", "435_02_1"] {
        assert!(has_placement(scene, PlacementKind::Attachment, ladder));
    }

    assert!(!has_placement(scene, PlacementKind::Attachment, "313_04_1"));
    assert!(has_placement(
        scene,
        PlacementKind::SplineSegment,
        "368_01_1"
    ));
    assert!(has_placement(
        scene,
        PlacementKind::SplineSegment,
        "320_02_1"
    ));
    assert!(
        scene
            .geometry
            .placements
            .windows(2)
            .all(|pair| pair[0].raw_task_index <= pair[1].raw_task_index)
    );
}

/// Checks model textures, section validity and placement matches.
fn verify_model_meshes(scene: &WorldScene) {
    assert!(
        scene.geometry.model_textures.iter().all(|texture| {
            texture.width > 0 && texture.height > 0 && !texture.pixels.is_empty()
        })
    );
    assert!(
        scene
            .geometry
            .models
            .iter()
            .all(|model| model.sections.iter().all(|section| {
                section
                    .texture_index
                    .is_none_or(|index| index < scene.geometry.model_textures.len())
                    && section.vertices.is_empty() == section.indices.is_empty()
            }))
    );
    assert!(scene.geometry.placements.iter().all(|placement| {
        let model = &scene.geometry.models[placement.mesh_index];
        placement.model_name == model.model_name
            && placement.render_bounds.min.x <= placement.render_bounds.max.x
            && placement.render_bounds.min.y <= placement.render_bounds.max.y
            && placement.render_bounds.min.z <= placement.render_bounds.max.z
    }));
    assert!(scene.geometry.placements.iter().all(|placement| {
        placement.lightmap.is_some() || placement.shading.baked_vertex_colours.is_some()
    }));
}

/// Checks level-3 interior building, attachment and multi-model camera bindings.
pub fn verify_level3_interior_lightmaps(scene: &WorldScene) {
    object_lightmaps::verify_level3_building_bindings(scene);
    object_lightmaps::verify_level3_security_camera_bindings(scene);
}
