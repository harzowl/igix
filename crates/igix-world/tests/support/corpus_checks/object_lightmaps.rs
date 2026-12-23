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
        .geometry
        .placements
        .iter()
        .filter(|placement| placement.lightmap.is_some())
        .count();

    assert_eq!(lightmapped, 533);
    assert!(
        scene
            .geometry
            .object_lightmap_textures
            .iter()
            .all(|texture| {
                texture.width > 0
                    && texture.height > 0
                    && texture.pixels.len() == (texture.width * texture.height) as usize
                    && texture.pixels.iter().all(|pixel| pixel.alpha == 255)
            })
    );
    assert!(scene.geometry.placements.iter().all(|placement| {
        placement.lightmap.as_ref().is_none_or(|binding| {
            !binding.page_texture_indices.is_empty()
                && binding
                    .page_texture_indices
                    .iter()
                    .all(|index| *index < scene.geometry.object_lightmap_textures.len())
        })
    }));
}

/// Checks perimeter wall segments bake terrain light per vertex instead of per placement.
fn verify_unbound_wall_segments(scene: &WorldScene) {
    for (task, model) in [(319_usize, "312_02_1"), (322, "312_03_1")] {
        let wall = scene
            .geometry
            .placements
            .iter()
            .find(|placement| placement.raw_task_index == task)
            .expect("perimeter wall segment");
        let colours = wall
            .shading
            .baked_vertex_colours
            .as_ref()
            .expect("wall baked vertex colours");
        let vertex_count: usize = scene.geometry.models[wall.mesh_index]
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

/// Checks level-3 building and attachment `.olm` bindings.
pub(super) fn verify_level3_building_bindings(scene: &WorldScene) {
    for (task, model, logical, attachment_model, attachment_ref) in [
        (657_usize, "409_01_1", "obj00000", "409_09_1", 5_u32),
        (1311, "490_01_1", "obj00027", "400_02_1", 75),
    ] {
        let placements: Vec<_> = scene
            .geometry
            .placements
            .iter()
            .filter(|placement| placement.raw_task_index == task)
            .collect();

        assert!(placements.len() > 1);
        assert!(
            placements
                .iter()
                .all(|placement| placement.lightmap.is_some())
        );

        let parent = placements
            .iter()
            .find(|placement| placement.kind == PlacementKind::Building)
            .expect("level-3 building placement");
        let binding = parent.lightmap.as_ref().expect("level-3 building lightmap");

        let attachment = placements
            .iter()
            .find(|placement| placement.attachment_path == [0])
            .expect("level-3 building attachment");
        let attachment_binding = attachment
            .lightmap
            .as_ref()
            .expect("level-3 attachment lightmap");

        assert_eq!(parent.model_name, model);
        assert_eq!(binding.logical_name, logical);
        assert_eq!(binding.ref_index, 0);
        assert_eq!(attachment.model_name, attachment_model);
        assert_eq!(attachment_binding.logical_name, logical);
        assert_eq!(attachment_binding.ref_index, attachment_ref);
        assert_ne!(attachment_binding.ref_index, binding.ref_index);
    }
}

/// Checks level-3 SCamera holder and camera models bind separate ref slots.
pub(super) fn verify_level3_security_camera_bindings(scene: &WorldScene) {
    for (task, logical, refs) in [
        (653_usize, "obj00000", [110_u32, 112_u32]),
        (1302, "obj00027", [455_u32, 457_u32]),
    ] {
        let cameras: Vec<_> = scene
            .geometry
            .placements
            .iter()
            .filter(|placement| {
                placement.raw_task_index == task && placement.kind == PlacementKind::SecurityCamera
            })
            .collect();

        assert_eq!(cameras.len(), 2);
        assert_eq!(cameras[0].model_name, "313_01_1");
        assert_eq!(cameras[1].model_name, "313_02_1");
        assert_eq!(cameras[0].model_instance_index, 0);
        assert_eq!(cameras[1].model_instance_index, 1);

        for (camera, expected_ref) in cameras.iter().zip(refs) {
            let binding = camera.lightmap.as_ref().expect("camera lightmap");

            assert_eq!(binding.logical_name, logical);
            assert_eq!(binding.ref_index, expected_ref);
        }
    }
}

/// Checks SecurityBuilding parent and interior attachment `.olm` pages.
fn verify_security_building_bindings(scene: &WorldScene) {
    let security = scene
        .geometry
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
    assert_eq!(scene.geometry.object_lightmap_textures[0].width, 256);
    assert_eq!(scene.geometry.object_lightmap_textures[0].height, 64);

    let interior = scene
        .geometry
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
