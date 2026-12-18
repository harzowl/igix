//! Terrain modifier, heightmap, lightmap and discard extraction tests.

use crate::{MissionData, ObjectPosition};

use super::{extract_with, float, ident, int, task_call};

#[test]
fn extracts_modifier_heightmap_and_terrain_lightmap_tasks() {
    let modifier = task_call(
        "TextureModifier",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(8),
            int(1),
            int(2),
            int(128),
            ident("FALSE"),
        ],
    );
    let height = task_call(
        "HeightMap",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(11),
            int(128),
            ident("FALSE"),
            int(0),
            int(8),
            int(7),
        ],
    );
    let lightmap = task_call(
        "TerrainLightMap",
        -1,
        vec![
            float(1.0),
            float(2.0),
            float(3.0),
            int(10),
            int(64),
            int(254),
            ident("TRUE"),
        ],
    );
    let data = extract_with(vec![modifier, height, lightmap]).expect("terrain task extraction");

    assert_eq!(data.texture_modifiers.len(), 1);
    assert_eq!(data.texture_modifiers[0].material_index, 1);
    assert!(!data.texture_modifiers[0].is_edit);
    assert_eq!(data.height_maps.len(), 1);
    assert_eq!(data.height_maps[0].normal_smooth, 8);
    assert_eq!(data.terrain_light_maps.len(), 1);
    assert_eq!(data.terrain_light_maps[0].texture_index, 254);
    assert!(data.terrain_light_maps[0].generated_when_created);
}

#[test]
fn extracts_terrain_discard_tasks() {
    let discard = task_call(
        "DiscardTerrain",
        12,
        vec![float(4.0), float(5.0), float(6.0), int(15)],
    );
    let data: MissionData = extract_with(vec![discard]).expect("discard terrain extraction");

    assert_eq!(data.terrain_discards.len(), 1);
    assert_eq!(data.terrain_discards[0].header.task_id, 12);
    assert_eq!(
        data.terrain_discards[0].position,
        ObjectPosition {
            x: 4.0,
            y: 5.0,
            z: 6.0,
        }
    );
    assert_eq!(data.terrain_discards[0].level, 15);
}
