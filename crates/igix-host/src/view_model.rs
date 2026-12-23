//! Active player weapon applied to renderer first-person view-model variants.

use bevy::ecs::query::QueryData;
use bevy::prelude::{Query, Res, Visibility};
use igix_render::ViewModelWeapon;

use crate::gameplay::ViewerGameplay;

/// Mutable weapon variant state and visibility for one renderer view model.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct ViewModelQuery {
    /// Weapon variant whose active flag reflects the gameplay weapon id.
    pub(crate) model: &'static mut ViewModelWeapon,

    /// Visibility component toggled with the active variant selection.
    pub(crate) visibility: &'static mut Visibility,
}

/// Reports whether one view-model variant matches the active gameplay weapon.
#[must_use]
pub(crate) fn view_model_weapon_active(active_weapon_id: Option<i32>, weapon_id: i32) -> bool {
    active_weapon_id == Some(weapon_id)
}

/// Resolves one renderer variant's requested clip from active selection state.
#[must_use]
pub(crate) fn view_model_clip_request(
    active_weapon_id: Option<i32>,
    weapon_id: i32,
    requested_clip: Option<i32>,
) -> Option<i32> {
    view_model_weapon_active(active_weapon_id, weapon_id)
        .then_some(requested_clip)
        .flatten()
}

/// Toggles renderer view-model variants from the active gameplay weapon.
pub(crate) fn update_player_view_model(
    gameplay: Option<Res<ViewerGameplay>>,
    mut models: Query<ViewModelQuery>,
) {
    let _span = tracing::trace_span!("host_view_model").entered();
    let Some(gameplay) = gameplay else {
        return;
    };
    let cutscene_active = gameplay.session.cutscene_active();
    let active_weapon_id = if cutscene_active {
        None
    } else {
        gameplay
            .session
            .player_weapon()
            .map(|runtime| runtime.weapon_id)
    };
    let requested_clip = if cutscene_active {
        None
    } else {
        gameplay.session.player_animation_clips().weapon_clip
    };

    for mut item in &mut models {
        let selected = view_model_weapon_active(active_weapon_id, item.model.weapon_id);

        if item.model.active != selected {
            item.model.active = selected;
        }

        let clip = view_model_clip_request(active_weapon_id, item.model.weapon_id, requested_clip);

        if item.model.clip_id != clip {
            item.model.clip_id = clip;
        }

        let target = if selected {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        if *item.visibility != target {
            *item.visibility = target;
        }
    }
}
