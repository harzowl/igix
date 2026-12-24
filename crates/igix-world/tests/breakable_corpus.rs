//! Opt-in retail corpus checks for destructible glass placements.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_world::{BreakableKind, PlacementKind, WorldScene};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn all_levels_resolve_breakable_glass_shards() {
    let root = DataRoot::open(igix_test_support::corpus_root()).expect("corpus root");
    let mut glasses = 0;

    for level in 1..=14 {
        let mission = MissionPath::parse(&format!("location0/level{level}")).expect("path");
        let world = WorldScene::builder()
            .root(&root)
            .mission(&mission)
            .build()
            .expect("world scene");

        for object in &world.presentation.effect_models.breakable_objects {
            assert_eq!(object.kind, BreakableKind::Glass);
            assert_ne!(
                world.geometry.placements[object.placement_index].kind,
                PlacementKind::Fence
            );
            glasses += 1;

            assert!(!object.source.shards.is_empty());

            for shard in &object.source.shards {
                assert!(
                    world
                        .presentation
                        .effect_models
                        .mesh(&shard.model_name)
                        .is_some()
                );
            }
        }
    }

    assert!(glasses > 0);
}
