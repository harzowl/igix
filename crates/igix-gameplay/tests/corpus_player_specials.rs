//! Opt-in retail checks for player knife, grenade and medipack actions.

mod support;

use igix_gameplay::definitions::{PlayerActionAnimation, WeaponFireClipDurations};
use igix_gameplay::player::{CollisionBox, CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::EffectDescriptor;

use support::player::{
    ammo_id, fire_once, has_tracer, level_session, level9_throwable_session, select_category,
    wait_for_explosion, weapon_id,
};

/// Builds a collision wall directly ahead of the player camera.
fn wall_ahead_world(session: &igix_gameplay::GameplaySession, distance: f64) -> CollisionWorld {
    let pose = session.camera_pose();
    let forward = pose.direction.normalized();
    let center = pose.position.offset_by(forward.scale(distance));
    let wall = CollisionBox {
        min: WorldVector::new(center.x - 1.0, center.y - 1.0, center.z - 1.0),
        max: WorldVector::new(center.x + 1.0, center.y + 1.0, center.z + 1.0),
    };

    CollisionWorld::from_boxes(&[wall])
}

/// Asserts the loaded knife fire and stab sound definitions exist.
fn assert_knife_sounds_loaded(session: &igix_gameplay::GameplaySession) {
    for name in ["knife_1", "knife_2", "stab_01"] {
        assert!(
            !session.definitions().sounds.playback_specs(name).is_empty(),
            "missing loaded {name} sound definition"
        );
    }
}

/// Builds a synthetic knife `FireAnim1..3` duration payload.
fn knife_fire_durations() -> WeaponFireClipDurations {
    WeaponFireClipDurations {
        primary: 0.7,
        secondary: 0.7,
        tertiary: 0.833_333_3,
    }
}

/// Asserts one knife action variant and its loaded full-body clip id.
fn assert_knife_variant(
    session: &igix_gameplay::GameplaySession,
    expected_variant: u8,
    expected_clip: i32,
) {
    assert_eq!(
        session.player_action_animation(),
        PlayerActionAnimation::Variant {
            index: expected_variant
        }
    );
    assert_eq!(
        session.player_animation_clips().weapon_clip,
        Some(expected_clip)
    );
}

/// Steps eleven cooldown ticks and fires one held knife stab.
fn step_held_knife_stab(
    session: &mut igix_gameplay::GameplaySession,
    input: &PlayerInput,
    world: &CollisionWorld,
) {
    for _ in 0..11 {
        session.step(input, &[], world).expect("knife cooldown");
    }

    session.step(input, &[], world).expect("knife stab");
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_knife_stab_plays_loaded_fire_sound_without_material_impact() {
    let mut session = level_session("location0/level1");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");

    assert_knife_sounds_loaded(&session);

    assert_eq!(select_category(&mut session, 0), knife);

    let _ = session.drain_transient_sound_requests();
    let world = wall_ahead_world(&session, 0.5);
    let frame = session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &world,
        )
        .expect("knife stab");

    let sounds: Vec<String> = session
        .drain_transient_sound_requests()
        .into_iter()
        .map(|request| request.sample_key)
        .collect();

    assert!(
        sounds.iter().any(|key| key == "KNIFE_1"),
        "loaded knife fire sample missing: {sounds:?}"
    );
    assert!(
        frame
            .effects
            .iter()
            .all(|descriptor| !matches!(descriptor, EffectDescriptor::Decal { .. })),
        "{:?}",
        frame.effects
    );
    assert!(
        session.effect_model_descriptors().is_empty(),
        "knife stab must not spawn impact fragments or casings"
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_player_knife_action_clips_cycle_fire_animation_variants() {
    let mut session = level_session("location0/level1");
    let knife = weapon_id(&session, "WEAPON_ID_KNIFE");
    let clips = session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.identity.weapon_id == knife)
        .expect("knife definition")
        .animations
        .fire
        .clone();

    assert_eq!(select_category(&mut session, 0), knife);
    session.set_weapon_action_clip_durations(std::collections::BTreeMap::from([(
        knife,
        knife_fire_durations(),
    )]));

    let fire = PlayerInput {
        fire: true,
        ..PlayerInput::default()
    };
    let world = CollisionWorld::default();

    session.step(&fire, &[], &world).expect("first stab");
    assert_knife_variant(&session, 0, clips.fire_primary);
    step_held_knife_stab(&mut session, &fire, &world);
    assert_knife_variant(&session, 1, clips.fire_secondary);
    step_held_knife_stab(&mut session, &fire, &world);
    assert_knife_variant(&session, 2, clips.fire_tertiary);
}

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
fn retail_player_grenade_fails_closed_without_loaded_launch_anchor() {
    let (mut session, _grenade, _flashbang) = level9_throwable_session();

    assert_eq!(select_category(&mut session, 6), _grenade);
    session.set_weapon_launch_points(std::collections::BTreeMap::new());

    let error = session
        .step(
            &PlayerInput {
                fire: true,
                ..PlayerInput::default()
            },
            &[],
            &CollisionWorld::default(),
        )
        .expect_err("missing launch anchor must fail closed");

    assert_eq!(error.kind(), igix_gameplay::GameplayErrorKind::InvalidValue);
    assert!(error.reason().contains("point 2"), "{}", error.reason());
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

/// Returns one reserve count for the supplied ammunition id.
fn reserve_count(session: &igix_gameplay::GameplaySession, ammo: i32) -> i32 {
    session
        .player_inventory()
        .ammo
        .get(&ammo)
        .copied()
        .unwrap_or(0)
}

/// Builds a wall collision box ahead of the player for M203 impact tests.
fn m203_wall_world(session: &igix_gameplay::GameplaySession) -> CollisionWorld {
    wall_ahead_world(session, 8.0)
}

/// Reports whether one explosion descriptor matches loaded radius and damage peak.
fn has_m203_explosion(
    session: &igix_gameplay::GameplaySession,
    radius: f32,
    damage_scale: f32,
) -> bool {
    session
        .effect_descriptors()
        .iter()
        .any(|descriptor| match descriptor {
            EffectDescriptor::Explosion {
                radius: found_radius,
                damage_scale: found_scale,
                ..
            } => {
                (*found_radius - radius).abs() < 0.01 && (*found_scale - damage_scale).abs() < 0.01
            }
            _ => false,
        })
}

/// Advances until the retail M203 explosion descriptor appears.
fn wait_for_m203_explosion(
    session: &mut igix_gameplay::GameplaySession,
    world: &CollisionWorld,
) -> bool {
    (0..20).any(|_| {
        session
            .step(&PlayerInput::default(), &[], world)
            .expect("m203 flight step");

        has_m203_explosion(session, 5.0, 1.0)
    })
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn retail_m16a2_m203_secondary_fire_uses_loaded_extras_and_ammo() {
    let mut session = level_session("location0/level9");
    let m16 = weapon_id(&session, "WEAPON_ID_M16A2");

    assert_eq!(session.player_weapon().expect("weapon").weapon_id, m16);

    let m203_ammo = ammo_id(&session, "AMMO_ID_M203");
    let world = m203_wall_world(&session);
    let alternate = PlayerInput {
        weapon: igix_gameplay::player::PlayerWeaponInput {
            alternate_fire: true,
            ..Default::default()
        },
        ..PlayerInput::default()
    };

    assert_eq!(reserve_count(&session, m203_ammo), 5);
    session
        .step(&alternate, &[], &world)
        .expect("m203 secondary fire");
    assert_eq!(reserve_count(&session, m203_ammo), 4);
    assert!(
        wait_for_m203_explosion(&mut session, &world),
        "retail M203 blast must use loaded radius and peak"
    );
}
