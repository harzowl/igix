//! Shared player-weapon corpus test helpers.

use igix_gameplay::GameplaySession;
use igix_gameplay::player::{CollisionWorld, PlayerInput, WorldVector};
use igix_gameplay::systems::EffectDescriptor;

/// Loads one fresh retail gameplay session at the mission spawn.
pub(crate) fn level_session(level: &str) -> GameplaySession {
    let mut session = super::corpus_session(level, WorldVector::ZERO, 0.0);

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
        .find(|weapon| weapon.identity.script_constant == constant)
        .unwrap_or_else(|| panic!("missing {constant}"))
        .identity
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

/// Steps one loaded category selection and returns the equipped weapon id.
pub(crate) fn select_category(session: &mut GameplaySession, slot: u8) -> i32 {
    select_and_complete(
        session,
        PlayerInput {
            weapon: igix_gameplay::player::PlayerWeaponInput {
                weapon_category: Some(slot),
                ..Default::default()
            },
            ..PlayerInput::default()
        },
    )
}

/// Steps one cycle-input selection and returns the equipped weapon id.
pub(crate) fn step_cycle(session: &mut GameplaySession, next: bool, previous: bool) -> i32 {
    select_and_complete(
        session,
        PlayerInput {
            weapon: igix_gameplay::player::PlayerWeaponInput {
                next_weapon: next,
                previous_weapon: previous,
                ..Default::default()
            },
            ..PlayerInput::default()
        },
    )
}

/// Applies one selection input, completes holster/equip, and returns weapon id.
fn select_and_complete(session: &mut GameplaySession, input: PlayerInput) -> i32 {
    step_weapon(session, input);
    complete_weapon_switch(session);

    session.player_weapon().expect("weapon").weapon_id
}

/// Advances neutral ticks until any holster/equip view-model switch completes.
pub(crate) fn complete_weapon_switch(session: &mut GameplaySession) {
    for _ in 0..64 {
        let rotation = session.player_view_model_rotation();

        if rotation.x_radians == 0.0 && rotation.z_radians == 0.0 {
            return;
        }

        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("switch step");
    }

    panic!("weapon switch animation did not finish");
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

/// Returns the radius of one explosion descriptor matching the expected value.
fn explosion_radius(descriptor: &EffectDescriptor, expected_radius: f32) -> Option<f32> {
    let EffectDescriptor::Explosion { radius, .. } = descriptor else {
        return None;
    };

    ((radius - expected_radius).abs() < 0.01).then_some(*radius)
}

/// Steps until an explosion descriptor at the expected radius appears.
pub(crate) fn wait_for_explosion(
    session: &mut GameplaySession,
    expected_radius: f32,
) -> Option<f32> {
    for _ in 0..180 {
        session
            .step(&PlayerInput::default(), &[], &CollisionWorld::default())
            .expect("explosion step");

        if let Some(radius) = session
            .effect_descriptors()
            .iter()
            .find_map(|descriptor| explosion_radius(descriptor, expected_radius))
        {
            return Some(radius);
        }
    }

    None
}
