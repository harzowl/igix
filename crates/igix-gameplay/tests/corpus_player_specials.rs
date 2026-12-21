//! Opt-in retail checks for player knife, grenade and medipack actions.

mod support;

use support::player::{
    fire_once, has_tracer, level_session, level9_throwable_session, select_category,
    wait_for_explosion, weapon_id,
};

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_knife_stab_uses_unlimited_clip() {
    let mut session = level_session("location0/level1");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    assert_eq!(select_category(&mut session, 0), knife);

    let runtime = session.player_weapon().expect("weapon");

    assert_eq!(runtime.clip, -1);

    fire_once(&mut session);

    let runtime = session.player_weapon().expect("weapon");

    assert_eq!(runtime.clip, -1);
    assert_eq!(runtime.shots_fired, 1);
    assert!(!has_tracer(&session));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_grenades_use_loaded_ballistics_and_blast_extras() {
    let (mut session, grenade, flashbang) = level9_throwable_session();

    assert_eq!(select_category(&mut session, 6), grenade);
    fire_once(&mut session);

    assert_eq!(session.player_weapon().expect("weapon").clip, 0);
    assert!(!has_tracer(&session));
    assert_eq!(wait_for_explosion(&mut session, 7.0), Some(7.0));

    assert_eq!(select_category(&mut session, 6), flashbang);
    fire_once(&mut session);

    assert_eq!(session.player_weapon().expect("weapon").clip, 0);
    assert_eq!(wait_for_explosion(&mut session, 10.0), Some(10.0));
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_medipack_reads_authored_heal_factor() {
    let session = level_session("location0/level9");
    let medipack = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_MEDIPACK")
        .expect("medipack definition");

    assert!(medipack.presentation.extras.iter().any(|extra| {
        matches!(
            extra,
            igix_gameplay::definitions::WeaponExtra::Real { name, value }
                if name == "Factor of human max damage to add for each round"
                    && (*value - 0.01).abs() < 1.0e-6
        )
    }));
}
