//! AI animation selection helper tests.

use crate::character_animation::clip_id_from_agent;

#[test]
fn selected_ai_clip_rejects_unset_clip_ids() {
    assert_eq!(clip_id_from_agent(-1), None);
    assert_eq!(clip_id_from_agent(0), Some(0));
    assert_eq!(clip_id_from_agent(42), Some(42));
}
