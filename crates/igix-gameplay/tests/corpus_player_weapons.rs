//! Opt-in retail checks for player loadout, ammo reserves and weapon selection.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_mission::TaskTree;
use igix_test_support::corpus_root;

/// Loads one fresh retail gameplay session at the mission spawn.
fn level_session(level: &str) -> GameplaySession {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse(level).expect("mission path");

    GameplaySession::load(&root, &mission_path, WorldVector::new(0.0, 0.0, 0.0), 0.0)
        .expect("level session")
}

/// Resolves one loaded weapon id by authored script constant.
fn weapon_id(session: &GameplaySession, constant: &str) -> i32 {
    session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == constant)
        .unwrap_or_else(|| panic!("missing {constant}"))
        .weapon_id
}

/// Resolves one loaded ammo id by authored script constant.
fn ammo_id(session: &GameplaySession, constant: &str) -> i32 {
    session
        .definitions()
        .ammo
        .iter()
        .find(|ammo| ammo.script_constant == constant)
        .unwrap_or_else(|| panic!("missing {constant}"))
        .ammo_id
}

/// Steps one input snapshot and returns the active weapon id.
fn step_weapon(session: &mut GameplaySession, input: PlayerInput) -> i32 {
    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("weapon step");

    session.player_weapon().expect("weapon").weapon_id
}

/// Steps one loaded category selection and returns the active weapon id.
fn select_category(session: &mut GameplaySession, slot: u8) -> i32 {
    step_weapon(
        session,
        PlayerInput {
            weapon_category: Some(slot),
            ..PlayerInput::default()
        },
    )
}

/// Steps one cycle-input selection and returns the active weapon id.
fn step_cycle(session: &mut GameplaySession, next: bool, previous: bool) -> i32 {
    step_weapon(
        session,
        PlayerInput {
            next_weapon: next,
            previous_weapon: previous,
            ..PlayerInput::default()
        },
    )
}

/// Steps one primary-fire input.
fn fire_once(session: &mut GameplaySession) {
    session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("fire");
}

/// Returns the authored weapon-cycle subset owned by the mission player.
fn owned_cycle_ids(session: &GameplaySession) -> Vec<i32> {
    let definitions = session.definitions();
    let mission = session.mission();
    let tree = TaskTree::build(&mission.raw_tasks);
    let player_raw = mission.human_players[0].header.raw_task_index;
    let mut owned = Vec::new();

    for gun in &mission.guns {
        let mut index = gun.header.raw_task_index;
        let mut descends = false;

        while let Some(parent) = tree.parent(index) {
            if parent == player_raw {
                descends = true;

                break;
            }

            index = parent;
        }

        if !descends {
            continue;
        }

        let id = weapon_id(session, gun.weapon_id.trim());

        if !owned.contains(&id) {
            owned.push(id);
        }
    }

    definitions
        .player
        .weapon_cycle
        .iter()
        .copied()
        .filter(|id| owned.contains(id))
        .collect()
}

/// Fires and reloads the active weapon until magazine and reserve are empty.
fn empty_active_weapon(session: &mut GameplaySession) {
    let current = session.player_weapon().expect("weapon").weapon_id;
    let definitions = session.definitions();
    let weapon = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == current)
        .expect("active weapon definition");
    let ammo = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.calibre_id)
        .expect("active ammo definition")
        .ammo_id;

    for _ in 0..1200 {
        let runtime = session.player_weapon().expect("weapon");
        let reserve = session
            .player_inventory()
            .ammo
            .get(&ammo)
            .copied()
            .unwrap_or(0);

        if runtime.clip <= 0 && reserve <= 0 {
            return;
        }

        fire_once(session);
    }

    panic!("weapon did not empty");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_fires_from_loaded_definition_cycle() {
    let mut session = level_session("location0/level1");
    let runtime = session.player_weapon().expect("player weapon runtime");
    let current = runtime.weapon_id;
    let definitions = session.definitions();
    let magazine = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == current)
        .expect("cycle weapon definition")
        .rounds_per_clip;

    assert!(definitions.player.weapon_cycle.contains(&current));
    assert_eq!(runtime.clip, magazine);
    assert!(!session.player_inventory().limits.is_empty());

    fire_once(&mut session);

    let runtime = session.player_weapon().expect("player weapon runtime");

    assert_eq!(runtime.clip, magazine - 1);
    assert_eq!(runtime.shots_fired, 1);
    assert!(session.effect_descriptors().iter().any(|descriptor| {
        matches!(
            descriptor,
            igix_gameplay::systems::EffectDescriptor::Tracer { .. }
        )
    }));
}

/// Reads capacity, reload ticks, ammo id and reserve count for one weapon.
fn reload_metadata(session: &GameplaySession, weapon_id: i32) -> (i32, usize, i32, i32) {
    let definitions = session.definitions();
    let weapon = definitions
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == weapon_id)
        .expect("active weapon definition");
    let ammo = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.calibre_id)
        .expect("active weapon ammo");
    let ticks = (f64::from(weapon.reload_time.max(0.0)) * 30.0)
        .ceil()
        .max(1.0) as usize;
    let reserve = session
        .player_inventory()
        .ammo
        .get(&ammo.ammo_id)
        .copied()
        .unwrap_or(0);

    (weapon.rounds_per_clip.max(0), ticks, ammo.ammo_id, reserve)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_reloads_from_authored_time_and_reserve() {
    let mut session = level_session("location0/level1");
    let weapon_id = session
        .player_weapon()
        .expect("player weapon runtime")
        .weapon_id;
    let (capacity, reload_ticks, ammo_id, reserve_before) = reload_metadata(&session, weapon_id);

    assert!(capacity > 1);
    assert!(reserve_before > 0);

    fire_once(&mut session);
    session
        .step(
            &PlayerInput {
                reload: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("start reload");

    assert!(session.player_weapon().expect("weapon").reloading);

    for _ in 0..reload_ticks {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("reload step");
    }

    let runtime = session.player_weapon().expect("weapon");

    assert!(!runtime.reloading);
    assert_eq!(runtime.clip, capacity);
    assert_eq!(
        session
            .player_inventory()
            .ammo
            .get(&ammo_id)
            .copied()
            .unwrap_or(0),
        reserve_before - 1
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_cycle_skips_unowned_entries() {
    let mut session = level_session("location0/level1");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let glock = weapon_id(&session, "WEAPON_ID_GLOCK");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    assert_eq!(owned_cycle_ids(&session), vec![knife, glock, mp5]);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert_eq!(step_cycle(&mut session, true, false), knife);
    assert_eq!(step_cycle(&mut session, true, false), glock);
    assert_eq!(step_cycle(&mut session, true, false), mp5);
    assert_eq!(step_cycle(&mut session, false, true), glock);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_runtime_persists_across_switches() {
    let mut session = level_session("location0/level1");
    let glock = weapon_id(&session, "WEAPON_ID_GLOCK");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let magazine = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.weapon_id == glock)
        .expect("glock")
        .rounds_per_clip;

    assert_eq!(step_cycle(&mut session, true, false), knife);
    assert_eq!(step_cycle(&mut session, true, false), glock);
    fire_once(&mut session);
    assert_eq!(session.player_weapon().expect("weapon").clip, magazine - 1);
    assert_eq!(step_cycle(&mut session, true, false), mp5);
    assert_eq!(step_cycle(&mut session, false, true), glock);
    assert_eq!(session.player_weapon().expect("weapon").clip, magazine - 1);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_loadout_reserves_follow_mission_add_ammo() {
    let session = level_session("location0/level1");
    let ammo_919 = ammo_id(&session, "AMMO_ID_919");
    let empty_key = session.definitions().player.ammo_limits[0].key;

    assert_eq!(session.player_inventory().limits.get(&ammo_919), Some(&196));
    assert_eq!(
        session
            .player_inventory()
            .ammo
            .get(&ammo_919)
            .copied()
            .unwrap_or(0),
        49
    );
    assert_eq!(
        session
            .player_inventory()
            .ammo
            .get(&empty_key)
            .copied()
            .unwrap_or(0),
        0
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_categories_follow_loaded_groups() {
    let mut session = level_session("location0/level1");
    let glock = weapon_id(&session, "WEAPON_ID_GLOCK");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    assert_eq!(select_category(&mut session, 1), glock);
    assert_eq!(select_category(&mut session, 0), knife);
    assert_eq!(select_category(&mut session, 2), mp5);
    assert_eq!(select_category(&mut session, 3), mp5);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_category_cursors_cycle_owned_weapons() {
    let mut session = level_session("location0/level9");
    let m16 = weapon_id(&session, "WEAPON_ID_M16A2");
    let grenade = weapon_id(&session, "WEAPON_ID_GRENADE");
    let flashbang = weapon_id(&session, "WEAPON_ID_FLASHBANG");
    let medipack = weapon_id(&session, "WEAPON_ID_MEDIPACK");

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, m16);
    assert_eq!(select_category(&mut session, 6), grenade);
    assert_eq!(select_category(&mut session, 6), flashbang);
    assert_eq!(select_category(&mut session, 6), grenade);
    assert_eq!(select_category(&mut session, 8), medipack);
    assert_eq!(select_category(&mut session, 6), grenade);
    assert_eq!(select_category(&mut session, 2), grenade);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_empty_non_selectable_weapons_are_skipped() {
    let mut session = level_session("location0/level9");
    let grenade = weapon_id(&session, "WEAPON_ID_GRENADE");
    let flashbang = weapon_id(&session, "WEAPON_ID_FLASHBANG");

    assert_eq!(select_category(&mut session, 6), grenade);
    empty_active_weapon(&mut session);
    assert_eq!(select_category(&mut session, 6), flashbang);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_hud_reports_loaded_name_and_ammo_counts() {
    let mut session = level_session("location0/level1");
    let initial = session.player_weapon_hud().expect("weapon hud");

    assert_eq!(initial.name, "Mp5 SD3");
    assert_eq!(initial.clip, 32);
    assert_eq!(initial.reserve, Some(49));

    fire_once(&mut session);

    let fired = session.player_weapon_hud().expect("weapon hud");

    assert_eq!(fired.clip, 31);
    assert_eq!(fired.reserve, Some(49));

    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    while session.player_weapon().expect("weapon").weapon_id != knife {
        step_cycle(&mut session, true, false);
    }

    let melee = session.player_weapon_hud().expect("weapon hud");

    assert_eq!(melee.name, "Knife");
    assert_eq!(melee.clip, 0);
    assert_eq!(melee.reserve, None);
}
