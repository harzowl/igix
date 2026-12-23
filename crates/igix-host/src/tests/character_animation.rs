//! AI animation selection and facing helper tests.

use igix_gameplay::definitions::WeaponAnimations;

use crate::character_animation::{clip_id_from_agent, facing_for_yaw, state_animation_clip};

/// Builds weapon animation clip ids with distinct state values.
fn weapon_animations() -> WeaponAnimations {
    WeaponAnimations {
        core: igix_gameplay::definitions::weapon_model::WeaponAnimationsCore {
            stand: 10,
            moving: 11,
            reload: 13,
        },
        fire: igix_gameplay::definitions::weapon_model::WeaponAnimationsFire {
            fire_primary: 12,
            fire_secondary: -1,
            fire_tertiary: -1,
        },
        upper: igix_gameplay::definitions::weapon_model::WeaponAnimationsUpper {
            upper_stand: 20,
            upper_walk: 21,
            upper_crouch: 22,
            upper_crouch_run: 23,
            upper_run: 24,
            upper_fire: 25,
            upper_reload: 26,
        },
    }
}

#[test]
fn selected_ai_clip_rejects_unset_clip_ids() {
    assert_eq!(clip_id_from_agent(-1), None);
    assert_eq!(clip_id_from_agent(0), Some(0));
    assert_eq!(clip_id_from_agent(42), Some(42));
}

#[test]
fn state_clip_prefers_weapon_movement_and_firing_clips() {
    let animations = weapon_animations();

    assert_eq!(
        state_animation_clip(Some(&animations), true, false, false, 4),
        Some(11)
    );
    assert_eq!(
        state_animation_clip(Some(&animations), false, true, false, 4),
        Some(12)
    );
    assert_eq!(
        state_animation_clip(Some(&animations), false, false, false, 4),
        Some(10)
    );
    assert_eq!(
        state_animation_clip(Some(&animations), true, true, true, 4),
        Some(13)
    );
    assert_eq!(state_animation_clip(None, true, false, false, 4), Some(4));
    assert_eq!(state_animation_clip(None, true, false, false, -1), None);
}

#[test]
fn facing_for_yaw_matches_forward_sine_cosine_axes() {
    let forward = facing_for_yaw(0.0);
    let right = facing_for_yaw(90.0);

    assert!(forward.x.abs() < 1.0e-6 && (forward.z - 1.0).abs() < 1.0e-6);
    assert!((right.x - 1.0).abs() < 1.0e-6 && right.z.abs() < 1.0e-6);
}
