//! MEF attachment expansion using global magic-object definitions.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::MagicObjectDefinition;

use crate::error::{WorldError, WorldErrorKind};
use crate::model::{ModelAttachment, ModelMesh, ModelPlacement, PlacementKind};

use super::placement::placement_local_bounds;
use super::{ModelTables, MtpCatalog};
use crate::static_objects::usable_model;

/// Maximum nested attachment depth accepted during static expansion.
const MAX_ATTACHMENT_DEPTH: usize = 16;

/// Magic-object definitions indexed by upper-case attachment part name.
struct AttachmentRegistry<'a> {
    /// First matching definition per part name, matching engine lookup order.
    definitions: HashMap<String, &'a MagicObjectDefinition>,
}

impl<'a> AttachmentRegistry<'a> {
    /// Builds the first-wins lookup table from extracted definitions.
    fn new(definitions: &'a [MagicObjectDefinition]) -> Self {
        let mut index = HashMap::new();

        for definition in definitions {
            index
                .entry(definition.part_name.to_ascii_uppercase())
                .or_insert(definition);
        }

        Self { definitions: index }
    }

    /// Returns the child model stem for one visible attachment part.
    fn model_for(&self, attachment_name: &str) -> Option<String> {
        let trimmed = attachment_name.trim();

        if trimmed.is_empty() {
            return None;
        }

        if let Some(definition) = self.definitions.get(&trimmed.to_ascii_uppercase()) {
            if !visible_task_type(&definition.task_type) {
                return None;
            }

            return usable_model(&definition.model_name)
                .then(|| definition.model_name.trim().to_owned());
        }

        usable_model(trimmed).then(|| trimmed.to_owned())
    }
}

/// Reports whether attachment task behavior has visible static geometry.
fn visible_task_type(task_type: &str) -> bool {
    !matches!(
        task_type,
        "TASKTYPE_DEATHZONE" | "TASKTYPE_HITZONE" | "TASKTYPE_SCAMERALENSVIEWCONE"
    )
}

/// Expands all visible static attachments recursively from existing placements.
pub(super) fn expand_attachments(
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    definitions: &[MagicObjectDefinition],
) -> Result<(), WorldError> {
    let registry = AttachmentRegistry::new(definitions);
    let initial_count = tables.load.placements.len();

    for root_index in 0..initial_count {
        let model_name = tables.load.placements[root_index]
            .model_name
            .to_ascii_uppercase();
        let mut model_path = vec![model_name];
        let mut attachment_path = Vec::new();

        expand_children(
            tables,
            catalog,
            store,
            &registry,
            root_index,
            &mut model_path,
            &mut attachment_path,
        )?;
    }

    Ok(())
}

/// Recursively appends attachment placements for one parent placement.
fn expand_children(
    tables: &mut ModelTables,
    catalog: &MtpCatalog,
    store: &ResourceStore,
    registry: &AttachmentRegistry<'_>,
    parent_index: usize,
    model_path: &mut Vec<String>,
    attachment_path: &mut Vec<usize>,
) -> Result<(), WorldError> {
    if model_path.len() > MAX_ATTACHMENT_DEPTH {
        return Ok(());
    }

    let parent = tables.load.placements[parent_index].clone();
    let attachments = tables.load.models[parent.mesh_index].attachments.clone();

    for (record_index, attachment) in attachments.into_iter().enumerate() {
        let Some(model_name) = registry.model_for(&attachment.name) else {
            continue;
        };
        let key = model_name.to_ascii_uppercase();

        if model_path.contains(&key) {
            continue;
        }

        let Some(mesh_index) = try_resolve_model(tables, &model_name, catalog, store)? else {
            continue;
        };
        let mesh = tables.load.models[mesh_index].clone();

        attachment_path.push(record_index);

        let child = build_attachment_placement(
            &parent,
            &attachment,
            &model_name,
            mesh_index,
            &mesh,
            attachment_path,
        );
        let child_index = tables.load.placements.len();
        tables.load.placements.push(child);
        model_path.push(key);
        expand_children(
            tables,
            catalog,
            store,
            registry,
            child_index,
            model_path,
            attachment_path,
        )?;
        model_path.pop();
        attachment_path.pop();
    }

    Ok(())
}

/// Resolves an attachment model while tolerating absent mapping or archive entries.
fn try_resolve_model(
    tables: &mut ModelTables,
    model_name: &str,
    catalog: &MtpCatalog,
    store: &ResourceStore,
) -> Result<Option<usize>, WorldError> {
    if !catalog.contains_name(model_name) {
        return Ok(None);
    }

    match tables.resolve_model_index(model_name, catalog, store) {
        Ok(index) => Ok(Some(index)),
        Err(error)
            if matches!(
                error.kind(),
                WorldErrorKind::Asset | WorldErrorKind::MissingModelMapping
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Builds one render-local placement composed from parent and attachment transforms.
fn build_attachment_placement(
    parent: &ModelPlacement,
    attachment: &ModelAttachment,
    model_name: &str,
    mesh_index: usize,
    mesh: &ModelMesh,
    attachment_path: &[usize],
) -> ModelPlacement {
    let transform = parent
        .transform
        .compose(attachment.translation, attachment.rotation);
    let local_bounds = placement_local_bounds(mesh);
    let render_bounds = transform.transform_bounds(&local_bounds);

    ModelPlacement {
        kind: PlacementKind::Attachment,
        model_name: model_name.to_owned(),
        mesh_index,
        raw_task_index: parent.raw_task_index,
        model_instance_index: parent.model_instance_index,
        transform,
        source_position: parent.source_position,
        render_bounds,
        local_radius: mesh.bounding_radius,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: attachment_path.to_vec(),
    }
}
