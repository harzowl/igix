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

/// Resolved active weapon, clip and view-model offset for one host frame.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ViewModelSync {
    /// Active gameplay weapon id, or `None` during cutscenes.
    active_weapon_id: Option<i32>,

    /// Requested weapon animation clip id.
    clip_id: Option<i32>,

    /// Whether the requested clip repeats.
    clip_loops: bool,

    /// Fire animation restart counter; increments once per shot.
    clip_serial: u64,

    /// Extra world-vertical offset from the recovered landing reaction.
    vertical_offset_metres: f32,
}

impl ViewModelSync {
    /// Resolves one frame's view-model selection from gameplay state.
    fn from_gameplay(gameplay: &ViewerGameplay) -> Self {
        if gameplay.session.cutscene_active() {
            return Self {
                active_weapon_id: None,
                clip_id: None,
                clip_loops: false,
                clip_serial: 0,
                vertical_offset_metres: 0.0,
            };
        }

        let active_weapon_id = gameplay
            .session
            .player_weapon()
            .map(|runtime| runtime.weapon_id);
        let clips = gameplay.session.player_animation_clips();
        let clip_serial = gameplay.session.player_animation_serial();
        let vertical_offset_metres = gameplay.session.camera_pose().view_model_offset_metres as f32;

        Self {
            active_weapon_id,
            clip_id: clips.weapon_clip,
            clip_loops: clips.weapon_clip_loops,
            clip_serial,
            vertical_offset_metres,
        }
    }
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
    let sync = ViewModelSync::from_gameplay(&gameplay);

    for mut item in &mut models {
        apply_view_model_sync(&mut item.model, &mut item.visibility, sync);
    }
}

/// Applies one frame's active weapon, clip and visibility selection to a variant.
fn apply_view_model_sync(
    model: &mut ViewModelWeapon,
    visibility: &mut Visibility,
    sync: ViewModelSync,
) {
    let selected = view_model_weapon_active(sync.active_weapon_id, model.weapon_id);

    if model.active != selected {
        model.active = selected;
    }

    let clip = view_model_clip_request(sync.active_weapon_id, model.weapon_id, sync.clip_id);

    if model.clip_id != clip {
        model.clip_id = clip;
    }

    if model.clip_loops != sync.clip_loops {
        model.clip_loops = sync.clip_loops;
    }

    if model.clip_serial != sync.clip_serial {
        model.clip_serial = sync.clip_serial;
    }

    if model.vertical_offset_metres != sync.vertical_offset_metres {
        model.vertical_offset_metres = sync.vertical_offset_metres;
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
