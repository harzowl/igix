//! Native object model selection applied to renderer presentation variants.

use bevy::prelude::{Query, Res};
use igix_render::PresentationVariant;
use igix_world::ExplodeMagicObjectState;

use crate::gameplay::ViewerGameplay;

/// Reports whether one variant matches the selected object model stem.
#[must_use]
pub(crate) fn presentation_variant_active(selected: Option<&str>, model_name: &str) -> bool {
    selected.is_some_and(|selected| selected.eq_ignore_ascii_case(model_name))
}

/// Reports whether an exploding magic attachment currently shows one model stem.
#[must_use]
pub(crate) fn magic_object_model_active(state: &ExplodeMagicObjectState, model_name: &str) -> bool {
    let selected = if state.destroyed {
        &state.destroyed_model
    } else {
        &state.intact_model
    };

    selected.eq_ignore_ascii_case(model_name)
}

/// Toggles renderer presentation variants from live mission and world state.
pub(crate) fn update_object_model_variants(
    gameplay: Option<Res<ViewerGameplay>>,
    mut variants: Query<&mut PresentationVariant>,
) {
    let _span = tracing::trace_span!("host_object_presentation").entered();
    let Some(gameplay) = gameplay else {
        return;
    };
    let selections = gameplay.session.object_models();
    let magic_states = gameplay.vehicles.explode_magic_object_states();

    for mut variant in &mut variants {
        let active = if variant.attachment_path.is_empty() {
            let Some(selection) = selections
                .iter()
                .find(|selection| selection.raw_task_index == variant.raw_task_index)
            else {
                continue;
            };

            presentation_variant_active(selection.model.as_deref(), &variant.model_name)
        } else {
            let Some(state) = magic_states.iter().find(|state| {
                state.raw_task_index == variant.raw_task_index
                    && state.model_instance_index == variant.model_instance_index
                    && state.attachment_path == variant.attachment_path
            }) else {
                continue;
            };

            magic_object_model_active(state, &variant.model_name)
        };

        if variant.active != active {
            variant.active = active;
        }
    }
}
