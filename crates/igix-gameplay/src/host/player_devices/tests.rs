//! Retail corpus tests for player mine and missile device profiles.

use crate::GameplaySession;
use crate::player::{CollisionBox, CollisionWorld, PlayerInput, WorldVector};
use crate::systems::EffectDescriptor;
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::corpus_root;

use crate::definitions::WeaponDefinition;

use super::super::player_fire::PlayerFireKind;
use super::{mine_profile, missile_profile};

/// Loads a level1 session and clones one named weapon definition.
fn level1_session_with_weapon(constant: &str) -> (GameplaySession, WeaponDefinition) {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse("location0/level1").expect("mission path");
    let session = GameplaySession::load(&root, &mission_path, WorldVector::ZERO, 0.0)
        .expect("level1 session");
    let weapon = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == constant)
        .cloned()
        .unwrap_or_else(|| panic!("missing {constant}"));

    (session, weapon)
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_mine_profile_and_detonation_follow_loaded_extras() {
    let (mut session, weapon) = level1_session_with_weapon("WEAPON_ID_PROXIMITYMINE");
    let profile = mine_profile(&weapon)
        .expect("mine profile query")
        .expect("mine profile");

    assert_eq!(
        (
            profile.arming_seconds,
            profile.countdown_seconds,
            profile.activate_radius,
            profile.explosion_radius,
            profile.damage_factor,
        ),
        (3.0, 0.5, 2.5, 3.5, 0.25)
    );
    assert_eq!(
        PlayerFireKind::from_weapon(&weapon),
        Some(PlayerFireKind::Mine)
    );

    session.launch_player_mine(&weapon).expect("launch mine");

    let world = CollisionWorld::default();
    let exploded = (0..130).any(|_| {
        session
            .advance(1.0 / 30.0, &PlayerInput::default(), &[], &world)
            .expect("mine step");

        session.effect_descriptors().iter().any(|descriptor| {
            matches!(
                descriptor,
                EffectDescriptor::Explosion { radius, .. }
                    if (radius - 3.5).abs() < 0.01
            )
        })
    });

    assert!(exploded, "armed proximity mine should detonate");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_mine_profile_fails_closed_without_required_extra() {
    let (_session, mut weapon) = level1_session_with_weapon("WEAPON_ID_PROXIMITYMINE");
    let name = "Proximitymine - Countdown time (seconds)";

    weapon.extras.retain(|extra| {
        !matches!(extra, crate::definitions::WeaponExtra::Real { name: key, .. } if key.eq_ignore_ascii_case(name))
    });

    let error = mine_profile(&weapon).expect_err("missing mine extra must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains(name), "{}", error.reason());
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_missile_profile_and_impact_follow_loaded_metadata() {
    let (mut session, weapon) = level1_session_with_weapon("WEAPON_ID_RPG18");
    let profile = missile_profile(session.definitions(), &weapon)
        .expect("missile profile query")
        .expect("missile profile");

    assert_eq!(profile.speed, 150.0);
    assert_eq!(profile.max_range, 600.0);
    assert_eq!(profile.explosion_radius, 5.0);
    assert_eq!(profile.damage_factor, 0.25);
    assert_eq!(
        PlayerFireKind::from_weapon(&weapon),
        Some(PlayerFireKind::Missile)
    );

    let camera = session.camera_pose();
    let ahead = camera
        .position
        .offset_by(camera.direction.normalized().scale(5.0));
    let wall = CollisionBox {
        min: ahead.offset_by(WorldVector::new(-1.0, -1.0, -1.0)),
        max: ahead.offset_by(WorldVector::new(1.0, 1.0, 1.0)),
    };
    let world = CollisionWorld::from_boxes(&[wall]);

    session
        .launch_player_missile(&weapon)
        .expect("launch missile");

    let exploded = (0..30).any(|_| {
        session
            .advance(1.0 / 30.0, &PlayerInput::default(), &[], &world)
            .expect("missile step");

        session.effect_descriptors().iter().any(|descriptor| {
            matches!(
                descriptor,
                EffectDescriptor::Explosion { radius, .. }
                    if (radius - 5.0).abs() < 0.01
            )
        })
    });

    assert!(exploded, "missile should detonate on wall impact");
}
