//! Native object model selection applied to renderer presentation variants.

use bevy::prelude::{Query, Res};
use igix_render::{BreakableVisual, PresentationVariant};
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

/// Reports whether one destructible placement remains intact for rendering.
#[must_use]
pub(crate) fn breakable_object_active(broken_tags: &[u32], placement_index: u32) -> bool {
    !broken_tags.contains(&placement_index)
}

/// Toggles destructible placement visibility from live gameplay destruction state.
pub(crate) fn update_breakable_objects(
    gameplay: Option<Res<ViewerGameplay>>,
    mut visuals: Query<&mut BreakableVisual>,
) {
    let _span = tracing::trace_span!("host_breakable_presentation").entered();
    let Some(gameplay) = gameplay else {
        return;
    };
    let broken = gameplay.session.broken_world_object_tags();

    for mut visual in &mut visuals {
        let active = breakable_object_active(&broken, visual.placement_index);

        if visual.active != active {
            visual.active = active;
        }
    }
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
