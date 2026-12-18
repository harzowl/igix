//! Object lightmap and baked wall lighting corpus assertions.

use igix_world::{PlacementKind, WorldScene};

/// Checks lightmap bindings, wall fallback colours and attachment pages.
pub(super) fn verify_object_lightmaps(scene: &WorldScene) {
    verify_lightmap_bindings(scene);
    verify_unbound_wall_segments(scene);
    verify_security_building_bindings(scene);
}

/// Checks lightmapped placement count, page pixels and atlas indices.
fn verify_lightmap_bindings(scene: &WorldScene) {
    let lightmapped = scene
        .placements
        .iter()
        .filter(|placement| placement.lightmap.is_some())
        .count();

    assert_eq!(lightmapped, 533);
    assert!(scene.object_lightmap_textures.iter().all(|texture| {
        texture.width > 0
            && texture.height > 0
            && texture.pixels.len() == (texture.width * texture.height) as usize
            && texture.pixels.iter().all(|pixel| pixel.alpha == 255)
    }));
    assert!(scene.placements.iter().all(|placement| {
        placement.lightmap.as_ref().is_none_or(|binding| {
            !binding.page_texture_indices.is_empty()
                && binding
                    .page_texture_indices
                    .iter()
                    .all(|index| *index < scene.object_lightmap_textures.len())
        })
    }));
}

/// Checks perimeter wall segments bake terrain light per vertex instead of per placement.
fn verify_unbound_wall_segments(scene: &WorldScene) {
    for (task, model) in [(319_usize, "312_02_1"), (322, "312_03_1")] {
        let wall = scene
            .placements
            .iter()
            .find(|placement| placement.raw_task_index == task)
            .expect("perimeter wall segment");
        let colours = wall
            .baked_vertex_colours
            .as_ref()
            .expect("wall baked vertex colours");
        let vertex_count: usize = scene.models[wall.mesh_index]
            .sections
            .iter()
            .map(|section| section.vertices.len())
            .sum();

        assert_eq!(wall.model_name, model);
        assert!(wall.lightmap.is_none());
        assert_eq!(colours.len(), vertex_count);
        assert!(colours.windows(2).any(|pair| pair[0] != pair[1]));
    }
}

/// Checks SecurityBuilding parent and interior attachment `.olm` pages.
fn verify_security_building_bindings(scene: &WorldScene) {
    let security = scene
        .placements
        .iter()
        .find(|placement| placement.raw_task_index == 569)
        .expect("SecurityBuilding placement");
    let binding = security
        .lightmap
        .as_ref()
        .expect("SecurityBuilding lightmap");

    assert_eq!(binding.logical_name, "obj00014");
    assert_eq!(binding.ref_index, 0);
    assert_eq!(binding.page_texture_indices, vec![0]);
    assert_eq!(scene.object_lightmap_textures[0].width, 256);
    assert_eq!(scene.object_lightmap_textures[0].height, 64);

    let interior = scene
        .placements
        .iter()
        .find(|placement| {
            placement.raw_task_index == 569
                && placement.kind == PlacementKind::Attachment
                && placement.attachment_path == [0]
        })
        .expect("SecurityBuilding attachment");
    let interior_binding = interior
        .lightmap
        .as_ref()
        .expect("SecurityBuilding attachment lightmap");

    assert_eq!(interior.model_name, "400_02_1");
    assert_eq!(interior_binding.logical_name, "obj00014");
    assert_eq!(interior_binding.ref_index, 41);
    assert_eq!(interior_binding.page_texture_indices, vec![16]);
}
