//! Active weapon view-model selection helper tests.

use crate::view_model::view_model_weapon_active;

#[test]
fn view_model_matches_active_gameplay_weapon() {
    assert!(view_model_weapon_active(Some(7), 7));
    assert!(!view_model_weapon_active(Some(7), 1));
    assert!(!view_model_weapon_active(None, 7));
}
