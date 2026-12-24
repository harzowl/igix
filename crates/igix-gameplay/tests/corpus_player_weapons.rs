//! Opt-in retail checks for player loadout, ammo reserves and weapon selection.

mod support;

use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::{AmmoDisplayType, PlayerActionAnimation, SightDisplayType};
use igix_gameplay::player::{CollisionWorld, PlayerInput, PlayerWeaponInput};
use igix_mission::TaskTree;

use support::player::{
    ammo_id, complete_weapon_switch, fire_once, level_session, level9_throwable_session,
    select_category, step_cycle, step_weapon, weapon_id,
};

/// Returns the authored weapon-cycle subset owned by the mission player.
fn owned_cycle_ids(session: &GameplaySession) -> Vec<i32> {
    let definitions = session.definitions();
    let mission = session.mission();
    let tree = TaskTree::build(&mission.world_state.raw_tasks);
    let player_raw = mission.world_state.human_players[0].header.raw_task_index;
    let mut owned = Vec::new();

    for gun in &mission.model_state.guns {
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
        .find(|weapon| weapon.identity.weapon_id == current)
        .expect("active weapon definition");
    let ammo = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id)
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
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("release trigger");
    }

    panic!("weapon did not empty");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_weapon_animation_clips_preserve_authored_token_order() {
    let session = level_session("location0/level1");
    let definitions = session.definitions();
    let glock = definitions
        .weapon_by_script_constant("WEAPON_ID_GLOCK")
        .expect("GLOCK weapon");
    let m16 = definitions
        .weapon_by_script_constant("WEAPON_ID_M16A2")
        .expect("M16A2 weapon");
    let uzix2 = definitions
        .weapon_by_script_constant("WEAPON_ID_UZIX2")
        .expect("UZIX2 weapon");

    assert_eq!(glock.animations.core.stand, 14);
    assert_eq!(glock.animations.core.moving, 15);
    assert_eq!(glock.animations.fire.fire_primary, 16);
    assert_eq!(glock.animations.fire.fire_secondary, -1);
    assert_eq!(glock.animations.fire.fire_tertiary, -1);
    assert_eq!(glock.animations.core.reload, 17);
    assert_eq!(m16.animations.fire.fire_primary, 4);
    assert_eq!(m16.animations.fire.fire_secondary, 39);
    assert_eq!(m16.animations.fire.fire_tertiary, -1);
    assert_eq!(m16.animations.core.reload, 5);
    assert_eq!(uzix2.animations.fire.fire_primary, 72);
    assert_eq!(uzix2.animations.fire.fire_secondary, 73);
    assert_eq!(uzix2.animations.fire.fire_tertiary, 74);
    assert_eq!(uzix2.animations.core.reload, 75);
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
        .find(|weapon| weapon.identity.weapon_id == current)
        .expect("cycle weapon definition")
        .ballistics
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
        .find(|weapon| weapon.identity.weapon_id == weapon_id)
        .expect("active weapon definition");
    let ammo = definitions
        .ammo
        .iter()
        .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id)
        .expect("active weapon ammo");
    let ticks = (f64::from(weapon.ballistics.reload_time.max(0.0)) * 30.0)
        .ceil()
        .max(1.0) as usize;
    let reserve = session
        .player_inventory()
        .ammo
        .get(&ammo.ammo_id)
        .copied()
        .unwrap_or(0);

    (
        weapon.ballistics.rounds_per_clip.max(0),
        ticks,
        ammo.ammo_id,
        reserve,
    )
}

/// Builds one next-weapon press combined with fire and reload input.
fn next_weapon_input() -> PlayerInput {
    PlayerInput {
        fire: true,
        reload: true,
        weapon: PlayerWeaponInput {
            next_weapon: true,
            ..Default::default()
        },
        ..PlayerInput::default()
    }
}

/// Steps one neutral input snapshot on the empty collision world.
fn step_default(session: &mut GameplaySession) {
    session
        .step(&PlayerInput::default(), &[], &CollisionWorld::default())
        .expect("player step");
}

/// Steps several neutral input snapshots.
fn step_defaults(session: &mut GameplaySession, count: usize) {
    for _ in 0..count {
        step_default(session);
    }
}

/// Fires one shot and starts a reload, returning the active weapon id.
fn fire_and_start_reload(session: &mut GameplaySession) -> i32 {
    fire_once(session);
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

    session.player_weapon().expect("weapon").weapon_id
}

/// Asserts the active weapon magazine and reserve after reload completion.
fn assert_reload_completed(
    session: &GameplaySession,
    capacity: i32,
    ammo_id: i32,
    reserve_before: i32,
) {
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
fn retail_player_weapon_reloads_from_authored_time_and_reserve() {
    let mut session = level_session("location0/level1");
    let weapon_id = fire_and_start_reload(&mut session);
    let (capacity, reload_ticks, ammo_id, reserve_before) = reload_metadata(&session, weapon_id);

    assert!(capacity > 1);
    assert!(reserve_before > 0);
    assert!(session.player_weapon().expect("weapon").reloading);

    for _ in 0..reload_ticks {
        step_default(&mut session);
    }

    assert_reload_completed(&session, capacity, ammo_id, reserve_before);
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
        .find(|weapon| weapon.identity.weapon_id == glock)
        .expect("glock")
        .ballistics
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
    let (mut session, grenade, flashbang) = level9_throwable_session();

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
    assert_eq!(initial.ammo_display_name.as_deref(), Some("<919>"));
    assert_eq!(initial.sight_display, SightDisplayType::Crosshair);
    assert_eq!(initial.ammo_display, AmmoDisplayType::Clip);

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
    assert_eq!(melee.ammo_display_name, None);
    assert_eq!(melee.sight_display, SightDisplayType::None);
    assert_eq!(melee.ammo_display, AmmoDisplayType::None);
}

/// Returns one MP5SD zoom tick camera FOV scale.
fn mp5_zoom_fov(session: &mut GameplaySession, alternate_fire: bool) -> f64 {
    session
        .step(
            &PlayerInput {
                weapon: igix_gameplay::player::PlayerWeaponInput {
                    alternate_fire,
                    ..Default::default()
                },
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("MP5SD zoom tick")
        .player
        .camera
        .fov_scale
}

/// Returns the loaded MP5SD minimum horizontal FOV tangent.
fn mp5_zoom_minimum(session: &GameplaySession, mp5: i32) -> f64 {
    session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.weapon_id == mp5)
        .and_then(|weapon| {
            weapon.presentation.extras.iter().find_map(|extra| {
                if let igix_gameplay::definitions::WeaponExtra::Real { name, value } = extra
                    && name == "Zoom - Min FOV (degrees)"
                {
                    Some((f64::from(*value) * 0.5).to_radians().tan())
                } else {
                    None
                }
            })
        })
        .expect("MP5SD Zoom - Min FOV extra")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_zoom_weapon_uses_loaded_min_fov_extra() {
    let mut session = level_session("location0/level1");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let task_type = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.weapon_id == mp5)
        .and_then(|weapon| weapon.weapon_task_type.name())
        .map(str::to_owned);

    assert_eq!(task_type.as_deref(), Some("TASKTYPE_GUNMP5SD"));
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);

    let minimum = mp5_zoom_minimum(&session, mp5);
    let pressed = mp5_zoom_fov(&mut session, true);

    assert!((pressed - 1.0).abs() < 1.0e-6);

    let mut zoomed = pressed;

    for _ in 0..16 {
        zoomed = mp5_zoom_fov(&mut session, false);
    }

    assert!((zoomed - minimum).abs() < 1.0e-6);

    let _closed = mp5_zoom_fov(&mut session, true);
    let mut released = zoomed;

    for _ in 0..16 {
        released = mp5_zoom_fov(&mut session, false);
    }

    assert!((released - 1.0).abs() < 1.0e-6);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_binocular_weapon_uses_loaded_fov_extras() {
    let mut session = level_session("location0/level1");
    let binocular = weapon_id(&session, "WEAPON_ID_BINOCULARS");
    let has_extra = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.weapon_id == binocular)
        .is_some_and(|weapon| {
            weapon
                .presentation
                .extras
                .iter()
                .any(|extra| extra.name().contains("Binocular - Default FOV"))
        });

    assert!(has_extra);

    let state = session
        .step(
            &PlayerInput {
                weapon: igix_gameplay::player::PlayerWeaponInput {
                    binoculars: true,
                    ..Default::default()
                },
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect("toggle binoculars")
        .player
        .camera
        .fov_scale;

    assert!(state < 1.0);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_reload_queues_weapon_switch_until_completion() {
    let mut session = level_session("location0/level1");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    session.set_weapon_reload_clip_durations(std::collections::BTreeMap::from([(mp5, 4.0)]));
    fire_and_start_reload(&mut session);

    let (capacity, reload_ticks, ammo_id, reserve_before) = reload_metadata(&session, mp5);
    assert!(reload_ticks > 1);
    assert!(session.player_weapon().expect("weapon").reloading);

    let switched = step_weapon(&mut session, next_weapon_input());
    assert_eq!(switched, mp5);
    assert!(session.player_weapon().expect("weapon").reloading);

    step_defaults(&mut session, reload_ticks - 1);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert_reload_completed(&session, capacity, ammo_id, reserve_before);
    assert_eq!(
        session.player_action_animation(),
        PlayerActionAnimation::Reload
    );

    let animation_ticks = (4.0_f64 * 30.0).ceil() as usize;
    let remaining = animation_ticks - reload_ticks;
    step_defaults(&mut session, remaining - 1);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert_eq!(
        session.player_action_animation(),
        PlayerActionAnimation::Reload
    );

    step_default(&mut session);
    assert_eq!(
        session.player_action_animation(),
        PlayerActionAnimation::Stand
    );
    step_default(&mut session);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert!(session.player_view_model_rotation().x_radians < 0.0);
    complete_weapon_switch(&mut session);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, knife);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_switch_plays_nonskippable_holster_and_equip() {
    let mut session = level_session("location0/level1");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");
    let refilled_clip = session.player_weapon().expect("weapon").clip;

    let _ = step_weapon(&mut session, next_weapon_input());
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert!(session.player_view_model_rotation().x_radians < 0.0);

    let _ = step_weapon(&mut session, next_weapon_input());
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);
    assert_eq!(session.player_weapon().expect("weapon").clip, refilled_clip);

    let mut lower_steps = 0;

    while session.player_weapon().expect("weapon").weapon_id == mp5 && lower_steps < 32 {
        step_default(&mut session);
        lower_steps += 1;
    }

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, knife);
    assert!((session.player_view_model_rotation().x_radians + 0.610_865_24).abs() < 1.0e-5);
    assert!((session.player_view_model_rotation().z_radians + 0.349_065_87).abs() < 1.0e-5);

    let mut equip_steps = 0;

    while session.player_view_model_rotation().x_radians != 0.0 && equip_steps < 32 {
        step_default(&mut session);
        equip_steps += 1;
    }

    assert!(equip_steps >= 10);
    assert_eq!(session.player_view_model_rotation().x_radians, 0.0);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, knife);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_weapon_switch_interpolates_smoothly_at_sixty_hz() {
    let mut session = level_session("location0/level1");
    let mp5 = weapon_id(&session, "WEAPON_ID_MP5SD");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");
    let frame = 1.0 / 60.0;
    let input = next_weapon_input();
    let world = CollisionWorld::default();

    session
        .advance(frame, &input, &[], &world)
        .expect("first frame");
    assert_eq!(session.player_view_model_rotation().x_radians, 0.0);
    session
        .advance(frame, &input, &[], &world)
        .expect("switch start frame");
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, mp5);

    let half = session.player_view_model_rotation();
    assert!((half.x_radians + 0.058_177_643 / 2.0).abs() < 1.0e-5);
    assert!((half.z_radians + 0.033_244_368 / 2.0).abs() < 1.0e-5);

    session
        .advance(frame, &PlayerInput::default(), &[], &world)
        .expect("next frame");

    let full = session.player_view_model_rotation();
    assert!((full.x_radians + 0.058_177_643).abs() < 1.0e-5);
    assert!((full.z_radians + 0.033_244_368).abs() < 1.0e-5);

    let mut frames: usize = 0;

    while session.player_view_model_rotation().x_radians != 0.0 && frames < 64 {
        session
            .advance(frame, &PlayerInput::default(), &[], &world)
            .expect("equip frame");
        frames += 1;
    }

    assert!((frames + 2).abs_diff(44) <= 1);
    assert_eq!(session.player_weapon().expect("weapon").weapon_id, knife);
}
