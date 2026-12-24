//! Host sync from native AI animation, facing and motion state to renderer characters.

use bevy::prelude::{Query, Res};
use igix_core::RenderPosition;
use igix_gameplay::GameplaySession;
use igix_gameplay::definitions::WeaponAnimations;
use igix_gameplay::systems::AiAgentState;
use igix_render::CharacterAnimationSelection;
use igix_world::SceneDirection;

use crate::gameplay::ViewerGameplay;

/// Resolves one renderer placement's authored AI agent by raw soldier task index.
fn agent_for_placement(
    session: &GameplaySession,
    raw_task_index: usize,
) -> Option<&igix_gameplay::systems::AiAgent> {
    (0..session.mission().model_state.human_ai.len())
        .filter_map(|index| session.ai_agent(index))
        .find(|agent| agent.target.soldier_raw_task_index == Some(raw_task_index))
}

/// Resolves one renderer placement's current gameplay animation clip.
#[must_use]
pub(crate) fn selected_ai_clip(session: &GameplaySession, raw_task_index: usize) -> Option<i32> {
    let agent = agent_for_placement(session, raw_task_index)?;

    if agent.state == AiAgentState::Dead
        || (session.cutscene_active() && agent.core.animation.clip_id >= 0)
    {
        return clip_id_from_agent(agent.core.animation.clip_id);
    }

    let animations = agent.combat.weapon_state.weapon_id.and_then(|weapon_id| {
        session
            .definitions()
            .weapons
            .iter()
            .find(|weapon| weapon.identity.weapon_id == weapon_id)
            .map(|weapon| &weapon.animations)
    });

    state_animation_clip(
        animations,
        agent.core.destination.is_some(),
        agent.combat.ai_combat_shot.shot_cooldown_ticks > 0,
        agent.combat.weapon_state.reload_ticks_remaining > 0,
        agent.core.animation.clip_id,
    )
}

/// Chooses a weapon full-body clip for movement, firing or standing state.
#[must_use]
pub(crate) fn state_animation_clip(
    animations: Option<&WeaponAnimations>,
    moving: bool,
    firing: bool,
    reloading: bool,
    script_clip: i32,
) -> Option<i32> {
    let state_clip = animations.and_then(|animations| {
        let stand = clip_id_from_agent(animations.core.stand);

        if reloading {
            clip_id_from_agent(animations.core.reload).or(stand)
        } else if moving {
            clip_id_from_agent(animations.core.moving).or(stand)
        } else if firing {
            clip_id_from_agent(animations.fire.fire_primary).or(stand)
        } else {
            stand
        }
    });

    state_clip.or_else(|| clip_id_from_agent(script_clip))
}

/// Converts one AI yaw in degrees into a horizontal engine forward direction.
#[must_use]
pub(crate) fn facing_for_yaw(yaw_degrees: f64) -> SceneDirection {
    let yaw = yaw_degrees.to_radians();

    SceneDirection::horizontal(yaw.sin() as f32, yaw.cos() as f32)
}

/// Converts one AI script clip id into an optional renderer override.
#[must_use]
pub(crate) fn clip_id_from_agent(clip_id: i32) -> Option<i32> {
    (clip_id >= 0).then_some(clip_id)
}

/// Applies gameplay animation, position and facing state to dynamic characters.
pub(crate) fn update_character_animations(
    gameplay: Option<Res<ViewerGameplay>>,
    mut selections: Query<&mut CharacterAnimationSelection>,
) {
    let _span = tracing::trace_span!("host_character_animation").entered();
    let Some(gameplay) = gameplay else {
        return;
    };
    let cutscene_active = gameplay.session.cutscene_active();

    for mut selection in &mut selections {
        sync_character_selection(&mut selection, &gameplay.session, cutscene_active);
    }
}

/// Synchronizes one renderer character selection from its authored AI agent.
fn sync_character_selection(
    selection: &mut CharacterAnimationSelection,
    session: &GameplaySession,
    cutscene_active: bool,
) {
    let Some(agent) = agent_for_placement(session, selection.raw_task_index) else {
        return;
    };
    let clip = selected_ai_clip(session, selection.raw_task_index);
    let scripted_cutscene = cutscene_active && agent.core.animation.clip_id >= 0;
    let facing = (!cutscene_active).then(|| facing_for_yaw(agent.core.yaw_degrees));
    let translation = (!cutscene_active).then(|| RenderPosition {
        x: agent.position.x as f32,
        y: selection.base_y,
        z: agent.position.z as f32,
    });
    let clip_time = scripted_cutscene.then_some(agent.core.animation.elapsed_seconds);

    if selection.clip_id != clip {
        selection.clip_id = clip;
    }

    if selection.facing != facing {
        selection.facing = facing;
    }

    if selection.translation != translation {
        selection.translation = translation;
    }

    if selection.clip_time != clip_time {
        selection.clip_time = clip_time;
    }

    if selection.apply_root_motion != scripted_cutscene {
        selection.apply_root_motion = scripted_cutscene;
    }

    if selection.lock_transform != cutscene_active {
        selection.lock_transform = cutscene_active;
    }

    let muzzle_flash_visible = !cutscene_active && agent.muzzle_flash_visible();

    if selection.muzzle_flash_visible != muzzle_flash_visible {
        selection.muzzle_flash_visible = muzzle_flash_visible;
    }
}
