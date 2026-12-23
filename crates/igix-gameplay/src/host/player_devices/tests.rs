//! Retail corpus tests for player mine and missile device profiles.

use crate::GameplaySession;
use crate::player::{CollisionBox, CollisionWorld, PlayerInput, WorldVector};
use crate::systems::EffectDescriptor;

use crate::definitions::WeaponDefinition;

use super::super::player_fire::PlayerFireKind;
use super::super::player_m203::M203Profile;
use super::{mine_profile, missile_profile};
use crate::tests::fixtures::corpus_session;

/// Loads a level1 session and clones one named weapon definition.
fn level1_session_with_weapon(constant: &str) -> (GameplaySession, WeaponDefinition) {
    let session = corpus_session("location0/level1");
    let weapon = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.script_constant == constant)
        .cloned()
        .unwrap_or_else(|| panic!("missing {constant}"));

    (session, weapon)
}

/// Returns whether any current effect descriptor is an explosion of one radius.
fn has_explosion_with_radius(session: &GameplaySession, expected_radius: f32) -> bool {
    session.effect_descriptors().iter().any(|descriptor| {
        let EffectDescriptor::Explosion { radius, .. } = descriptor else {
            return false;
        };

        (*radius - expected_radius).abs() < 0.01
    })
}

/// Advances a session until an explosion of the expected radius appears.
fn wait_for_explosion(
    session: &mut GameplaySession,
    world: &CollisionWorld,
    steps: usize,
    expected_radius: f32,
    label: &str,
) -> bool {
    (0..steps).any(|_| {
        session
            .advance(1.0 / 30.0, &PlayerInput::default(), &[], world)
            .expect(label);

        has_explosion_with_radius(session, expected_radius)
    })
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
    let exploded = wait_for_explosion(&mut session, &world, 130, 3.5, "mine step");

    assert!(exploded, "armed proximity mine should detonate");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_mine_profile_fails_closed_without_required_extra() {
    let (_session, mut weapon) = level1_session_with_weapon("WEAPON_ID_PROXIMITYMINE");
    let name = "Proximitymine - Countdown time (seconds)";

    weapon.presentation.extras.retain(|extra| {
        !matches!(extra, crate::definitions::WeaponExtra::Real { name: key, .. } if key.eq_ignore_ascii_case(name))
    });

    let error = mine_profile(&weapon).expect_err("missing mine extra must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains(name), "{}", error.reason());
}

/// Loads one clone of the retail level9 M16A2 weapon definition.
fn level9_m16a2_weapon() -> crate::definitions::WeaponDefinition {
    corpus_session("location0/level9")
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.script_constant == "WEAPON_ID_M16A2")
        .cloned()
        .expect("M16A2 definition")
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_m203_profile_follows_loaded_m16a2_extras() {
    let weapon = level9_m16a2_weapon();
    let profile = M203Profile::resolve(&weapon)
        .expect("m203 profile query")
        .expect("m203 profile");

    assert!((profile.muzzle_speed - 75.0).abs() < 1.0e-9);
    assert_eq!(profile.blast.radius, 5.0);
    assert_eq!(profile.blast.falloff, 0.0);
    assert_eq!(profile.blast.damage_factor, 1.0);
    assert_eq!(profile.blast.fragments, 3);
    assert_eq!(profile.blast.fireballs, 1);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_m203_profile_fails_closed_without_required_extras() {
    let mut missing_model = level9_m16a2_weapon();
    missing_model.presentation.extras.retain(|extra| {
        !matches!(
            extra,
            crate::definitions::WeaponExtra::Text { name, .. } if name == "M203 - Model"
        )
    });

    let error = M203Profile::resolve(&missing_model).expect_err("missing M203 model");
    assert!(
        error.reason().contains("M203 - Model"),
        "{}",
        error.reason()
    );

    let mut missing_muzzle = level9_m16a2_weapon();
    missing_muzzle.presentation.extras.retain(|extra| {
        !matches!(
            extra,
            crate::definitions::WeaponExtra::Real { name, .. }
                if name == "M203 - Muzzle velocity (km/h)"
        )
    });

    let error = M203Profile::resolve(&missing_muzzle).expect_err("missing M203 muzzle");
    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(
        error.reason().contains("M203 - Muzzle velocity (km/h)"),
        "{}",
        error.reason()
    );
}

/// Asserts the emitted missile trail descriptor uses loaded size and growth.
fn assert_loaded_missile_trail_effect(session: &GameplaySession) {
    assert!(
        session.effect_descriptors().iter().any(|descriptor| {
            matches!(
                descriptor,
                EffectDescriptor::Sprite {
                    sprite: crate::systems::EffectSprite::SmokeSpriteTwo,
                    base_size,
                    size_delta,
                    ..
                } if (*base_size - 0.25).abs() < 1.0e-6
                    && (*size_delta - 1.0).abs() < 1.0e-6
            )
        }),
        "missile trail should consume loaded size and growth fields"
    );
}

/// Asserts the loaded RPG missile trail parameters.
fn assert_rpg_missile_trail(profile: &super::MissileProfile) {
    let trail = profile.trail.as_ref().expect("loaded missile trail");

    assert_eq!(trail.sprite, crate::systems::EffectSprite::SmokeSpriteTwo);
    assert_eq!(trail.emission_ticks, 4.0);
    assert_eq!(trail.emit_interval_ticks, 1);
    assert_eq!(trail.sample_spacing_metres, 0.25);
    assert_eq!(trail.base_size_metres, 0.25);
    assert_eq!(trail.max_size_metres, 0.5);
    assert_eq!(trail.duration_seconds, 1.0);
    assert!((trail.growth_per_second() - 1.0).abs() < 1.0e-6);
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
    assert_eq!(profile.explosion_radius, 2.5);
    assert_eq!(profile.explosion_falloff, 1.75);
    assert_eq!(profile.fragments, 10);
    assert_eq!(profile.fireballs, 5);
    assert_eq!(profile.damage_factor, 0.25);

    assert_rpg_missile_trail(&profile);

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

    let exploded = wait_for_explosion(&mut session, &world, 30, 2.5, "missile step");

    assert!(exploded, "missile should detonate on wall impact");

    assert_loaded_missile_trail_effect(&session);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_missile_profile_fails_closed_on_malformed_physics_payload() {
    let (session, weapon) = level1_session_with_weapon("WEAPON_ID_RPG18");
    let mut definitions = session.definitions().clone();
    let physics = definitions
        .physics_objects
        .iter_mut()
        .find(|physics| physics.spec.model == "110_02_1")
        .expect("RPG physics definition");

    physics.spec.payload[47] = crate::DataValue::Float { value: -1.0 };

    let error = missile_profile(&definitions, &weapon)
        .expect_err("malformed missile trail field must fail closed");

    assert_eq!(error.kind(), crate::GameplayErrorKind::InvalidValue);
    assert!(
        error.reason().contains("missile smoke base size"),
        "{}",
        error.reason()
    );
}
