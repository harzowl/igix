//! Active weapon view-model selection helper tests.

use crate::view_model::{view_model_clip_request, view_model_weapon_active};

#[test]
fn view_model_matches_active_gameplay_weapon() {
    assert!(view_model_weapon_active(Some(7), 7));
    assert!(!view_model_weapon_active(Some(7), 1));
    assert!(!view_model_weapon_active(None, 7));
}

#[test]
fn view_model_clip_requests_only_apply_to_the_active_weapon() {
    assert_eq!(view_model_clip_request(Some(7), 7, Some(16)), Some(16));
    assert_eq!(view_model_clip_request(Some(7), 7, None), None);
    assert_eq!(view_model_clip_request(Some(7), 1, Some(16)), None);
    assert_eq!(view_model_clip_request(None, 7, Some(16)), None);
}
