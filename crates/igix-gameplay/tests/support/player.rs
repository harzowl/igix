//! Shared player-weapon corpus test helpers.

use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_gameplay::GameplaySession;
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::EffectDescriptor;
use igix_test_support::corpus_root;

/// Loads one fresh retail gameplay session at the mission spawn.
pub(crate) fn level_session(level: &str) -> GameplaySession {
    let root = DataRoot::open(corpus_root()).expect("open corpus root");
    let mission_path = MissionPath::parse(level).expect("mission path");

    let mut session =
        GameplaySession::load(&root, &mission_path, WorldVector::new(0.0, 0.0, 0.0), 0.0)
            .expect("level session");

    skip_intro(&mut session);

    session
}

/// Releases scripted intro cutscenes through the mission break-key path.
fn skip_intro(session: &mut GameplaySession) {
    session.set_break_cutscene_key(true);

    for _ in 0..4 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("skip intro step");
    }

    session.set_break_cutscene_key(false);
}

/// Resolves one loaded weapon id by authored script constant.
pub(crate) fn weapon_id(session: &GameplaySession, constant: &str) -> i32 {
    session
        .definitions()
        .weapons
        .iter()
        .find(|weapon| weapon.script_constant == constant)
        .unwrap_or_else(|| panic!("missing {constant}"))
        .weapon_id
}

/// Resolves one loaded ammo id by authored script constant.
pub(crate) fn ammo_id(session: &GameplaySession, constant: &str) -> i32 {
    session
        .definitions()
        .ammo
        .iter()
        .find(|ammo| ammo.script_constant == constant)
        .unwrap_or_else(|| panic!("missing {constant}"))
        .ammo_id
}

/// Loads a level9 session with its owned grenade and flashbang weapon ids.
pub(crate) fn level9_throwable_session() -> (GameplaySession, i32, i32) {
    let session = level_session("location0/level9");
    let grenade = weapon_id(&session, "WEAPON_ID_GRENADE");
    let flashbang = weapon_id(&session, "WEAPON_ID_FLASHBANG");

    (session, grenade, flashbang)
}

/// Steps one input snapshot and returns the active weapon id.
pub(crate) fn step_weapon(session: &mut GameplaySession, input: PlayerInput) -> i32 {
    session
        .step(&input, &[], &CollisionWorld::default())
        .expect("weapon step");

    session.player_weapon().expect("weapon").weapon_id
}

/// Steps one loaded category selection and returns the active weapon id.
pub(crate) fn select_category(session: &mut GameplaySession, slot: u8) -> i32 {
    step_weapon(
        session,
        PlayerInput {
            weapon_category: Some(slot),
            ..PlayerInput::default()
        },
    )
}

/// Steps one cycle-input selection and returns the active weapon id.
pub(crate) fn step_cycle(session: &mut GameplaySession, next: bool, previous: bool) -> i32 {
    step_weapon(
        session,
        PlayerInput {
            next_weapon: next,
            previous_weapon: previous,
            ..PlayerInput::default()
        },
    )
}

/// Fires one primary-fire input.
pub(crate) fn fire_once(session: &mut GameplaySession) {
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

/// Reports whether any active effect descriptor is a tracer.
pub(crate) fn has_tracer(session: &GameplaySession) -> bool {
    session
        .effect_descriptors()
        .iter()
        .any(|descriptor| matches!(descriptor, EffectDescriptor::Tracer { .. }))
}

/// Steps until an explosion descriptor at the expected radius appears.
pub(crate) fn wait_for_explosion(
    session: &mut GameplaySession,
    expected_radius: f32,
) -> Option<f32> {
    for _ in 0..90 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("explosion step");

        if let Some(radius) = session.effect_descriptors().iter().find_map(|descriptor| {
            if let EffectDescriptor::Explosion { radius, .. } = descriptor
                && (radius - expected_radius).abs() < 0.01
            {
                Some(*radius)
            } else {
                None
            }
        }) {
            return Some(radius);
        }
    }

    None
}
