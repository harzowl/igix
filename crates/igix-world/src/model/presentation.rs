//! Selectable object model variant loading for presentation tasks.

use igix_assets::ResourceStore;
use igix_core::EnginePosition;
use igix_mission::MissionData;

use super::load::ModelTables;
use super::{ModelPlacement, MtpCatalog, PresentationObjectPlacement, placement};
use crate::error::{WorldError, WorldErrorKind};

impl ModelTables {
    /// Builds selectable model variant placements for presentation object tasks.
    pub(super) fn add_presentation_variants(
        &mut self,
        mission: &MissionData,
        catalog: &MtpCatalog,
        store: &ResourceStore,
        origin_engine: EnginePosition,
    ) -> Result<(), WorldError> {
        for group in crate::static_objects::PresentationVariantGroup::collect(mission) {
            let Some(initial) = initial_placement(&self.load.placements, &group).cloned() else {
                continue;
            };
            let mut variants = vec![initial.clone()];

            for model_name in group.models {
                if model_name.eq_ignore_ascii_case(&initial.model_name) {
                    continue;
                }

                let Some(mesh_index) = optional_variant_mesh(self, &model_name, catalog, store)?
                else {
                    continue;
                };
                let entry = placement::PendingPlacement {
                    kind: group.kind,
                    raw_task_index: group.raw_task_index,
                    model_instance_index: initial.model_instance_index,
                    model_name,
                    position: group.position,
                    orientation: group.orientation,
                };
                let variant = ModelPlacement::from_pending(
                    entry,
                    mesh_index,
                    &self.load.models[mesh_index],
                    origin_engine,
                );

                variants.push(variant);
            }

            if variants.len() > 1 {
                self.load
                    .presentation_objects
                    .push(PresentationObjectPlacement {
                        raw_task_index: group.raw_task_index,
                        variants,
                    });
            }
        }

        Ok(())
    }
}

/// Finds the matching initial placement for one presentation variant group.
fn initial_placement<'a>(
    placements: &'a [ModelPlacement],
    group: &crate::static_objects::PresentationVariantGroup,
) -> Option<&'a ModelPlacement> {
    placements.iter().find(|placement| {
        placement.raw_task_index == group.raw_task_index
            && placement.kind == group.kind
            && placement.attachment_path.is_empty()
            && group.preferred_model.as_deref().map_or(true, |preferred| {
                placement.model_name.eq_ignore_ascii_case(preferred)
            })
    })
}

/// Resolves one variant mesh while skipping absent mappings or archive entries.
fn optional_variant_mesh(
    tables: &mut ModelTables,
    model_name: &str,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<Option<usize>, WorldError> {
    if !catalog.has_model_mapping(model_name) {
        return Ok(None);
    }

    let outcome = tables.resolve_model_index(model_name, catalog, store);

    match outcome {
        Ok(mesh_index) => Ok(Some(mesh_index)),
        Err(error) if optional_model_failure(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Reports whether a variant model failure may be skipped without aborting.
fn optional_model_failure(error: &WorldError) -> bool {
    matches!(
        error.kind(),
        WorldErrorKind::Asset | WorldErrorKind::MissingModelMapping
    )
}
