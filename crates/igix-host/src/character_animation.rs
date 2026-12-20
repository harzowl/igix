//! Host sync from native AI animation selections to renderer characters.

use bevy::prelude::{Query, Res};
use igix_gameplay::GameplaySession;
use igix_render::CharacterAnimationSelection;

use crate::gameplay::ViewerGameplay;

/// Resolves one renderer placement's current scripted AI animation clip.
#[must_use]
pub(crate) fn selected_ai_clip(session: &GameplaySession, raw_task_index: usize) -> Option<i32> {
    let soldier_task_id = session
        .mission()
        .static_models
        .iter()
        .find(|record| record.header.raw_task_index == raw_task_index)
        .map(|record| record.header.task_id)?;
    let agent = (0..session.mission().human_ai.len())
        .filter_map(|index| session.ai_agent(index))
        .find(|agent| agent.soldier_task_id == soldier_task_id)?;

    clip_id_from_agent(agent.animation_clip_id)
}

/// Converts one AI script clip id into an optional renderer override.
#[must_use]
pub(crate) fn clip_id_from_agent(clip_id: i32) -> Option<i32> {
    (clip_id >= 0).then_some(clip_id)
}

/// Applies scripted AI animation selections to dynamic renderer characters.
pub(crate) fn update_character_animations(
    gameplay: Option<Res<ViewerGameplay>>,
    mut selections: Query<&mut CharacterAnimationSelection>,
) {
    let Some(gameplay) = gameplay else {
        return;
    };

    for mut selection in &mut selections {
        let clip = selected_ai_clip(&gameplay.session, selection.raw_task_index);

        if selection.clip_id != clip {
            selection.clip_id = clip;
        }
    }
}
