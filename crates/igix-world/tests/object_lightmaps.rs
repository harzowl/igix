//! Opt-in retail corpus checks for object lightmap ref alignment.

mod support;

use igix_world::WorldScene;

fn placement_lightmap_ref(
    scene: &WorldScene,
    raw: usize,
    model: &str,
    path: &[usize],
) -> Option<(String, u32)> {
    let placement = scene.geometry.placements.iter().find(|placement| {
        placement.raw_task_index == raw
            && placement.model_name == model
            && placement.attachment_path == path
    })?;
    let binding = placement.lightmap.as_ref()?;

    Some((binding.logical_name.clone(), binding.ref_index))
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level11_lightmap_sets_bind_buildings_and_magic_children() {
    let scene = support::world_scene("location0/level11");

    assert_eq!(
        placement_lightmap_ref(&scene, 1772, "428_04_1", &[]),
        Some(("obj00063".to_owned(), 0))
    );
    assert_eq!(
        placement_lightmap_ref(&scene, 1689, "403_12_1", &[]),
        Some(("obj00057".to_owned(), 0))
    );
    assert_eq!(
        placement_lightmap_ref(&scene, 1762, "614_10_1", &[0, 0]),
        Some(("obj00063".to_owned(), 141))
    );
    assert_eq!(placement_lightmap_ref(&scene, 1663, "123_02_1", &[]), None);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level14_lightmap_refs_pair_displaced_models() {
    let scene = support::world_scene("location0/level14");

    assert_eq!(
        placement_lightmap_ref(&scene, 722, "478_04_1", &[]),
        Some(("obj00034".to_owned(), 61))
    );
    assert_eq!(
        placement_lightmap_ref(&scene, 721, "228_01_1", &[]),
        Some(("obj00034".to_owned(), 62))
    );
    assert_eq!(
        placement_lightmap_ref(&scene, 520, "switch", &[]),
        Some(("obj00010".to_owned(), 24))
    );
    assert_eq!(
        placement_lightmap_ref(&scene, 526, "202_01_1", &[]),
        Some(("obj00010".to_owned(), 31))
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level5_and_level13_lightmap_refs_pair_displaced_blocks() {
    let level5 = support::world_scene("location0/level5");

    for (raw, expected_ref) in [(944, 145), (945, 186), (946, 205)] {
        assert_eq!(
            placement_lightmap_ref(&level5, raw, "203_01_1", &[]),
            Some(("obj00011".to_owned(), expected_ref))
        );
    }

    let level13 = support::world_scene("location0/level13");

    for (raw, expected_ref) in [(876, 124), (877, 133), (878, 142)] {
        assert_eq!(
            placement_lightmap_ref(&level13, raw, "600_01_1", &[]),
            Some(("obj00021".to_owned(), expected_ref))
        );
    }

    assert_eq!(
        placement_lightmap_ref(&level13, 788, "215_01_1", &[]),
        Some(("obj00018".to_owned(), 244))
    );
    assert_eq!(
        placement_lightmap_ref(&level13, 802, "206_01_1", &[]),
        Some(("obj00018".to_owned(), 300))
    );
}
