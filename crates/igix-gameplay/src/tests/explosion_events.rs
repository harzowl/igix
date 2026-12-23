//! Gameplay explosion event and magic-object destruction output tests.

use crate::player::WorldVector;
use crate::systems::EffectDescriptor;
use crate::tests::fixtures::write_root;
use crate::tests::loader::{root_files, session_from_fixture_root};

/// Builds one synthetic session over the standard fixture root.
fn fixture_session() -> (
    tempfile::TempDir,
    igix_assets::DataRoot,
    crate::GameplaySession,
) {
    let (temp, root) = write_root(&root_files());
    let session = session_from_fixture_root(&root);

    (temp, root, session)
}

#[test]
fn gameplay_queues_radial_explosions_and_rejects_non_finite_values() {
    let (_temp, _root, mut session) = fixture_session();
    let position = WorldVector::new(1.0, 2.0, 3.0);

    session.record_explosion_event(position, 4.0, 1.5, 0.75);
    session.record_explosion_event(position, f64::NAN, 1.0, 1.0);

    let events = session.drain_explosion_events();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].position, position);
    assert_eq!(events[0].radius, 4.0);
    assert_eq!(events[0].falloff, 1.5);
    assert_eq!(events[0].damage, 0.75);
    assert!(session.drain_explosion_events().is_empty());
}

#[test]
fn magic_object_destruction_consumes_loaded_effect_fields_and_sound() {
    let (_temp, _root, mut session) = fixture_session();
    let position = WorldVector::new(1.0, 2.0, 3.0);

    session.apply_magic_object_destruction("explo_02_m", position, 2.0, 5.0, 5, 2);

    let descriptors = session.effect_descriptors();
    let explosion = descriptors
        .iter()
        .find_map(|descriptor| match descriptor {
            EffectDescriptor::Explosion {
                position: found_position,
                radius,
                horizontal_scale,
                vertical_scale,
                fireballs,
                ..
            } => Some((
                *found_position,
                *radius,
                *horizontal_scale,
                *vertical_scale,
                *fireballs,
            )),
            _ => None,
        })
        .expect("magic explosion descriptor");

    assert_eq!(explosion.0, position);
    assert_eq!(explosion.1, 5.0);
    assert_eq!(explosion.2, 2.0);
    assert_eq!(explosion.3, 5.0);
    assert_eq!(explosion.4, 2);

    let sounds = session.drain_transient_sound_requests();

    assert!(sounds.iter().any(|sound| sound.sample_key == "explo_02_m"));
}

#[test]
fn missing_sound_definition_does_not_fabricate_a_sample_voice() {
    let (_temp, _root, mut session) = fixture_session();

    session.apply_magic_object_destruction(
        "unresolved_sound_name",
        WorldVector::new(1.0, 2.0, 3.0),
        2.0,
        5.0,
        5,
        2,
    );

    assert!(session.drain_transient_sound_requests().is_empty());
}
