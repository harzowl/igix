//! Presentation variant selection helper tests.

use crate::object_presentation::presentation_variant_active;

#[test]
fn presentation_variant_matches_selected_model_case_insensitively() {
    assert!(presentation_variant_active(Some("ABC_01"), "abc_01"));
    assert!(presentation_variant_active(Some("abc_01"), "ABC_01"));
    assert!(!presentation_variant_active(Some("202_02_1"), "202_01_1"));
    assert!(!presentation_variant_active(None, "202_01_1"));
}
