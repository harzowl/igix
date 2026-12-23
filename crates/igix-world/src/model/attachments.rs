//! MEF attachment expansion using global magic-object definitions.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_mission::{MagicObjectDefinition, MagicObjectParameters};

use crate::error::WorldError;
use crate::model::{
    AttachmentPlacementKey, ModelAttachment, ModelMesh, ModelPlacement, PlacementKind,
};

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

    /// Resolves one attachment part to its child model stem and typed behavior.
    fn resolve<'b>(&'b self, attachment_name: &str) -> Option<ResolvedAttachment<'b>> {
        let trimmed = attachment_name.trim();

        if trimmed.is_empty() {
            return None;
        }

        if let Some(definition) = self.definitions.get(&trimmed.to_ascii_uppercase()) {
            if !definition.has_visible_geometry() || !usable_model(&definition.model_name) {
                return None;
            }

            let behavior = (!matches!(definition.behavior, MagicObjectParameters::None))
                .then_some(&definition.behavior);

            return Some(ResolvedAttachment {
                model_name: definition.model_name.trim().to_owned(),
                behavior,
            });
        }

        usable_model(trimmed).then(|| ResolvedAttachment {
            model_name: trimmed.to_owned(),
            behavior: None,
        })
    }
}

/// Resolved model stem and optional magic-object behavior for one attachment.
struct ResolvedAttachment<'a> {
    /// Child model stem to resolve and instantiate.
    model_name: String,

    /// Typed behavior authored for the matched magic-object part.
    behavior: Option<&'a MagicObjectParameters>,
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

        let context = AttachmentContext {
            catalog,
            store,
            registry: &registry,
        };

        expand_children(
            tables,
            &context,
            root_index,
            &mut model_path,
            &mut attachment_path,
        )?;
    }

    Ok(())
}

/// Shared lookup context used while expanding attachment placements.
struct AttachmentContext<'a, 'b, 'c> {
    /// Model name catalog for resolving attachment stems.
    catalog: &'a MtpCatalog,

    /// Resource store for reading decoded attachment models.
    store: &'a ResourceStore,

    /// Magic-object definition lookup indexed by part name.
    registry: &'b AttachmentRegistry<'c>,
}

/// Recursively appends attachment placements for one parent placement.
fn expand_children(
    tables: &mut ModelTables,
    context: &AttachmentContext<'_, '_, '_>,
    parent_index: usize,
    model_path: &mut Vec<String>,
    attachment_path: &mut Vec<usize>,
) -> Result<(), WorldError> {
    if model_path.len() > MAX_ATTACHMENT_DEPTH {
        return Ok(());
    }

    let AttachmentChildren {
        parent,
        attachments,
    } = attachment_children(tables, parent_index);

    for (record_index, attachment) in attachments.into_iter().enumerate() {
        expand_child_attachment(
            tables,
            context,
            &parent,
            record_index,
            &attachment,
            model_path,
            attachment_path,
        )?;
    }

    Ok(())
}

/// Recursively expands one resolved attachment record below its parent placement.
fn expand_child_attachment(
    tables: &mut ModelTables,
    context: &AttachmentContext<'_, '_, '_>,
    parent: &ModelPlacement,
    record_index: usize,
    attachment: &ModelAttachment,
    model_path: &mut Vec<String>,
    attachment_path: &mut Vec<usize>,
) -> Result<(), WorldError> {
    let Some(resolved) = context.registry.resolve(&attachment.name) else {
        return Ok(());
    };
    let model_name = resolved.model_name;
    let key = model_name.to_ascii_uppercase();

    if model_path.contains(&key) {
        return Ok(());
    }

    let Some(mesh_index) = try_resolve_model(tables, &model_name, context.catalog, context.store)?
    else {
        return Ok(());
    };

    attachment_path.push(record_index);

    let child_index = append_child_placement(
        tables,
        parent,
        attachment,
        &model_name,
        mesh_index,
        attachment_path,
        resolved.behavior,
    );
    model_path.push(key);
    expand_children(tables, context, child_index, model_path, attachment_path)?;
    model_path.pop();
    attachment_path.pop();

    Ok(())
}

/// Appends one resolved attachment placement and returns its placement index.
fn append_child_placement(
    tables: &mut ModelTables,
    parent: &ModelPlacement,
    attachment: &ModelAttachment,
    model_name: &str,
    mesh_index: usize,
    attachment_path: &[usize],
    behavior: Option<&MagicObjectParameters>,
) -> usize {
    let mesh = tables.load.models[mesh_index].clone();
    let child = build_attachment_placement(
        parent,
        attachment,
        model_name,
        mesh_index,
        &mesh,
        attachment_path,
    );
    let child_index = tables.load.placements.len();
    let key = AttachmentPlacementKey::new(
        child.raw_task_index,
        child.model_instance_index,
        child.attachment_path.clone(),
    );

    if let Some(behavior) = behavior {
        tables
            .load
            .attachment_behaviors
            .insert(key, behavior.clone());
    }

    tables.load.placements.push(child);

    child_index
}

/// One parent placement paired with the attachments of its resolved mesh.
struct AttachmentChildren {
    /// Cloned parent placement receiving attachment children.
    parent: ModelPlacement,

    /// Attachment records in authored order.
    attachments: Vec<ModelAttachment>,
}

/// Clones a parent placement and its attachment list for recursion.
fn attachment_children(tables: &ModelTables, parent_index: usize) -> AttachmentChildren {
    let parent = tables.load.placements[parent_index].clone();
    let attachments = tables.load.models[parent.mesh_index].attachments.clone();

    AttachmentChildren {
        parent,
        attachments,
    }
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

    super::resolve_optional_model(tables, model_name, catalog, store)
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
    let lighting = crate::model::UnbakedPlacementLighting::empty();
    let local_bounds = mesh.local_bounds();
    let render_bounds = transform.transform_bounds(&local_bounds);

    ModelPlacement {
        kind: PlacementKind::Attachment,
        model_name: model_name.to_owned(),
        mesh_index,
        raw_task_index: parent.raw_task_index,
        model_instance_index: parent.model_instance_index,
        local_radius: mesh.bounding_radius,
        lightmap: lighting.lightmap,
        shading: crate::model::PlacementShading {
            baked_vertex_colours: lighting.baked_vertex_colours,
            lighting_effect: parent.shading.lighting_effect,
        },
        attachment_path: attachment_path.to_vec(),
        transform,
        source_position: parent.source_position,
        render_bounds,
    }
}
