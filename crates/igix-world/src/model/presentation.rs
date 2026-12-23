//! Selectable object model variant loading for presentation tasks.

use igix_assets::ResourceStore;
use igix_core::EnginePosition;
use igix_mission::MissionData;

use super::load::{AttachmentPlacementKey, ModelTables};
use super::{ModelPlacement, MtpCatalog, PresentationObjectPlacement, placement};
use crate::dynamics::ExplodeMagicObjectConfig;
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
                    lighting_effect: initial.shading.lighting_effect,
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
                        model_instance_index: initial.model_instance_index,
                        attachment_path: initial.attachment_path.clone(),
                        variants,
                    });
            }
        }

        Ok(())
    }

    /// Builds intact and destroyed model variants for exploding magic attachments.
    pub(super) fn add_attachment_explode_variants(
        &mut self,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<(), WorldError> {
        let placements = self.load.placements.clone();
        let mut objects = Vec::new();

        for placement in &placements {
            if placement.attachment_path.is_empty() {
                continue;
            }

            let key = AttachmentPlacementKey::new(
                placement.raw_task_index,
                placement.model_instance_index,
                placement.attachment_path.clone(),
            );
            let Some(behavior) = self.load.attachment_behaviors.get(&key) else {
                continue;
            };
            let Some(config) = ExplodeMagicObjectConfig::from_magic(behavior) else {
                continue;
            };
            let Some(variants) = self.explode_attachment_variants(
                placement,
                &config.destroyed_model,
                catalog,
                store,
            )?
            else {
                continue;
            };

            objects.push(PresentationObjectPlacement {
                raw_task_index: placement.raw_task_index,
                model_instance_index: placement.model_instance_index,
                attachment_path: placement.attachment_path.clone(),
                variants,
            });
        }

        self.load.presentation_objects.extend(objects);

        Ok(())
    }

    /// Builds intact and destroyed variants for one exploding magic attachment.
    fn explode_attachment_variants(
        &mut self,
        placement: &ModelPlacement,
        destroyed_model: &str,
        catalog: &MtpCatalog,
        store: &ResourceStore,
    ) -> Result<Option<Vec<ModelPlacement>>, WorldError> {
        let mut variants = vec![placement.clone()];

        if destroyed_model.eq_ignore_ascii_case(&placement.model_name) {
            return Ok(Some(variants));
        }

        let Some(mesh_index) = optional_variant_mesh(self, destroyed_model, catalog, store)? else {
            return Ok(None);
        };
        let mesh = &self.load.models[mesh_index];
        let mut variant = placement.clone();

        variant.model_name = destroyed_model.to_owned();
        variant.mesh_index = mesh_index;
        variant.local_radius = mesh.bounding_radius;
        variant.lightmap = None;
        variant.shading.baked_vertex_colours = None;
        variant.render_bounds = placement.transform.transform_bounds(&mesh.local_bounds());
        variants.push(variant);

        Ok(Some(variants))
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
