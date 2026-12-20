//! Opt-in retail corpus counts for gameplay definitions and mission tasks.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::definitions::load_gameplay_definitions;
use igix_gameplay::mission::{GameplayTaskFamily, project_mission_gameplay};
use igix_mission::load_mission;
use igix_test_support::corpus_root;

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn common_gameplay_definitions_match_measured_counts_and_overrides() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let definitions = load_gameplay_definitions(&root).expect("load definitions");

    assert_eq!(definitions.weapon_seeds.len(), 24);
    assert_eq!(definitions.weapons.len(), 24);
    assert_eq!(definitions.ammo.len(), 14);
    assert_eq!(definitions.player.weapon_cycle.len(), 18);
    assert_eq!(
        definitions
            .player
            .categories
            .iter()
            .map(|group| group.weapon_ids.len())
            .collect::<Vec<_>>(),
        vec![1, 3, 3, 3, 2, 1, 3, 1, 1]
    );
    assert_eq!(definitions.player.ammo_limits.len(), 5);
    assert_eq!(definitions.materials.len(), 24);
    assert_eq!(definitions.sounds.count_kind("sound"), 361);
    assert_eq!(definitions.sounds.count_kind("graph"), 10);
    assert_eq!(definitions.sounds.count_kind("trigger_once"), 7);

    let glock = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock");
    let seed = definitions
        .weapon_seeds
        .iter()
        .find(|weapon| weapon.script_constant == "WEAPON_ID_GLOCK")
        .expect("glock seed");

    assert_eq!(seed.damage_factor, 0.25);
    assert_eq!(glock.damage_factor, 0.2);
    assert!(glock.config_script.is_some());
    assert_eq!(
        definitions
            .weapons
            .iter()
            .map(|weapon| weapon.extras.len())
            .sum::<usize>(),
        23
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn level1_mission_gameplay_projection_preserves_all_tasks() {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission = MissionPath::parse("location0/level1").expect("mission path");
    let data = load_mission(&root, &mission).expect("load mission");
    let projected = project_mission_gameplay(&data).expect("project gameplay");

    assert_eq!(projected.tasks.len(), data.raw_tasks.len());
    assert!(projected.tasks_in(GameplayTaskFamily::Trigger).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Pickup).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Effect).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Ai).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Patrol).count() > 0);
    assert!(projected.tasks_in(GameplayTaskFamily::Vehicle).count() > 0);
}
