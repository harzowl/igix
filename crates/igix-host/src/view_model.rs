//! Active player weapon applied to renderer first-person view-model variants.

use bevy::prelude::{Query, Res, Visibility};
use igix_render::ViewModelWeapon;

use crate::gameplay::ViewerGameplay;

/// Reports whether one view-model variant matches the active gameplay weapon.
#[must_use]
pub(crate) fn view_model_weapon_active(active_weapon_id: Option<i32>, weapon_id: i32) -> bool {
    active_weapon_id == Some(weapon_id)
}

/// Toggles renderer view-model variants from the active gameplay weapon.
pub(crate) fn update_player_view_model(
    gameplay: Option<Res<ViewerGameplay>>,
    mut models: Query<(&mut ViewModelWeapon, &mut Visibility)>,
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

    for (mut model, mut visibility) in &mut models {
        let selected = view_model_weapon_active(active_weapon_id, model.weapon_id);

        if model.active != selected {
            model.active = selected;
        }

        let target = if selected {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        if *visibility != target {
            *visibility = target;
        }
    }
}
