//! Native object model selection applied to renderer presentation variants.

use bevy::prelude::{Query, Res};
use igix_render::PresentationVariant;

use crate::gameplay::ViewerGameplay;

/// Reports whether one variant matches the selected object model stem.
#[must_use]
pub(crate) fn presentation_variant_active(selected: Option<&str>, model_name: &str) -> bool {
    selected.is_some_and(|selected| selected.eq_ignore_ascii_case(model_name))
}

/// Toggles renderer presentation variants from live mission object task state.
pub(crate) fn update_object_model_variants(
    gameplay: Option<Res<ViewerGameplay>>,
    mut variants: Query<&mut PresentationVariant>,
) {
    let _span = tracing::trace_span!("host_object_presentation").entered();
    let Some(gameplay) = gameplay else {
        return;
    };
    let selections = gameplay.session.object_models();

    for mut variant in &mut variants {
        let Some(selection) = selections
            .iter()
            .find(|selection| selection.raw_task_index == variant.raw_task_index)
        else {
            continue;
        };
        let active = presentation_variant_active(selection.model.as_deref(), &variant.model_name);

        if variant.active != active {
            variant.active = active;
        }
    }
}
