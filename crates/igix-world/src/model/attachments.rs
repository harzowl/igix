//! MEF attachment expansion using global magic-object definitions.

use std::collections::HashMap;

use igix_assets::ResourceStore;
use igix_core::RenderPosition;
use igix_mission::{MagicObjectDefinition, MagicObjectParameters};

use crate::error::WorldError;
use crate::geometry::{AxisAlignedBounds, SceneTransform};
use crate::model::{
    AttachmentPlacementKey, ModelAttachment, ModelMesh, ModelMeshSection, ModelPlacement,
    PlacementKind,
};

use super::{ModelTables, MtpCatalog};
use crate::static_objects::usable_model;

/// Maximum nested attachment depth accepted during static expansion.
const MAX_ATTACHMENT_DEPTH: usize = 16;

/// Callback loading one resolved attachment child model mesh.
type AttachmentModelLoader<'a> = dyn FnMut(&str) -> Result<Option<ModelMesh>, WorldError> + 'a;

/// Magic-object definitions indexed by upper-case attachment part name.
pub(super) struct AttachmentRegistry<'a> {
    /// First matching definition per part name, matching engine lookup order.
    definitions: HashMap<String, &'a MagicObjectDefinition>,
}

impl<'a> AttachmentRegistry<'a> {
    /// Builds the first-wins lookup table from extracted definitions.
    pub(super) fn new(definitions: &'a [MagicObjectDefinition]) -> Self {
        let mut index = HashMap::new();

        for definition in definitions {
            index
                .entry(definition.part_name.to_ascii_uppercase())
                .or_insert(definition);
        }

        Self { definitions: index }
    }

    /// Resolves one attachment part to its child model stem and typed behavior.
    pub(super) fn resolve<'b>(&'b self, attachment_name: &str) -> Option<ResolvedAttachment<'b>> {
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
                task_type: definition.task_type.as_str(),
                behavior,
            });
        }

        usable_model(trimmed).then(|| ResolvedAttachment {
            model_name: trimmed.to_owned(),
            task_type: "",
            behavior: None,
        })
    }
}

/// Resolved model stem, task family and optional magic-object behavior for one attachment.
pub(super) struct ResolvedAttachment<'a> {
    /// Child model stem to resolve and instantiate.
    pub(super) model_name: String,

    /// Authored `DefineMagicObj` task-type token, or empty for an unclassified attachment.
    pub(super) task_type: &'a str,

    /// Typed behavior authored for the matched magic-object part.
    behavior: Option<&'a MagicObjectParameters>,
}

impl ModelMesh {
    /// Appends all resolved child attachment geometry into this standalone mesh.
    ///
    /// Used by rigid models that do not become parent placements with separate
    /// attachment children, such as first-person weapons, enemy carried weapons
    /// and transient effect meshes. Child transforms compose through nested
    /// attachments in model-local space, and texture indices already point into
    /// the shared model texture table. Returns whether any child geometry was
    /// appended.
    pub(super) fn merge_attachments(
        &mut self,
        registry: &AttachmentRegistry<'_>,
        load_model: &mut AttachmentModelLoader<'_>,
    ) -> Result<bool, WorldError> {
        let attachments = self.attachments.clone();
        let mut model_path = vec![self.model_name.to_ascii_uppercase()];
        let identity = SceneTransform::from_translation(RenderPosition::new(0.0, 0.0, 0.0));
        let appended = merge_attachment_children(
            self,
            &attachments,
            identity,
            &mut model_path,
            registry,
            load_model,
        )?;

        if appended {
            recompute_mesh_bounds(self);
        }

        Ok(appended)
    }
}

/// Recursively appends child attachment meshes under one composed transform.
fn merge_attachment_children(
    output: &mut ModelMesh,
    attachments: &[ModelAttachment],
    parent_transform: SceneTransform,
    model_path: &mut Vec<String>,
    registry: &AttachmentRegistry<'_>,
    load_model: &mut AttachmentModelLoader<'_>,
) -> Result<bool, WorldError> {
    if model_path.len() > MAX_ATTACHMENT_DEPTH {
        return Ok(false);
    }

    let mut appended = false;

    for attachment in attachments {
        let Some(resolved) = registry.resolve(&attachment.name) else {
            continue;
        };
        let model_name = resolved.model_name;
        let key = model_name.to_ascii_uppercase();

        if model_path.contains(&key) {
            continue;
        }

        let Some(child) = load_model(&model_name)? else {
            continue;
        };
        let transform = parent_transform.compose(attachment.translation, attachment.rotation);

        append_transformed_mesh(output, &child, transform);
        appended = true;
        model_path.push(key);
        appended |= merge_attachment_children(
            output,
            &child.attachments,
            transform,
            model_path,
            registry,
            load_model,
        )?;
        model_path.pop();
    }

    Ok(appended)
}

/// Appends one child mesh's transformed sections and magic anchors to an output mesh.
fn append_transformed_mesh(output: &mut ModelMesh, child: &ModelMesh, transform: SceneTransform) {
    for section in &child.sections {
        output.sections.push(transform_section(section, transform));
    }

    for point in &child.magic_vertices {
        output
            .magic_vertices
            .push(transform.transform_point(*point));
    }
}

/// Transforms one model section by an attachment transform and recomputes bounds.
fn transform_section(section: &ModelMeshSection, transform: SceneTransform) -> ModelMeshSection {
    let mut transformed = section.clone();

    for vertex in &mut transformed.vertices {
        vertex.apply_rigid_transform(transform);
    }

    let positions: Vec<RenderPosition> = transformed
        .vertices
        .iter()
        .map(|vertex| vertex.position)
        .collect();

    transformed.bounds = AxisAlignedBounds::from_positions(&positions);

    transformed
}

/// Recomputes combined bounds and radius across all mesh sections.
fn recompute_mesh_bounds(mesh: &mut ModelMesh) {
    let positions: Vec<RenderPosition> = mesh
        .sections
        .iter()
        .flat_map(|section| section.vertices.iter().map(|vertex| vertex.position))
        .collect();

    mesh.bounds = AxisAlignedBounds::from_positions(&positions);
    mesh.bounding_radius = mesh
        .bounds
        .as_ref()
        .map_or(0.0, AxisAlignedBounds::bounding_radius);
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
        baked_vertex_colours: lighting.baked_vertex_colours,
        attachment_path: attachment_path.to_vec(),
        transform,
        source_position: parent.source_position,
        render_bounds,
    }
}

#[cfg(test)]
mod tests {
    use igix_core::RenderPosition;

    use super::*;
    use crate::geometry::{SceneNormal, SceneRotation};
    use crate::material::MaterialDrawState;
    use crate::model::ModelVertex;
    use crate::texture::TextureCoordinate;

    /// Builds one single-vertex mesh with the supplied attachment records.
    fn test_mesh(
        name: &str,
        position: RenderPosition,
        attachments: Vec<ModelAttachment>,
    ) -> ModelMesh {
        let vertex = ModelVertex {
            position,
            normal: SceneNormal {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            uv: TextureCoordinate::zero(),
            secondary_uv: None,
            colour: igix_formats_loop::Rgba8::opaque(255, 255, 255),
        };
        let bounds = AxisAlignedBounds::from_positions(&[position]);

        ModelMesh {
            model_name: name.to_owned(),
            sections: vec![ModelMeshSection {
                texture_slot: None,
                texture_name: None,
                texture_index: None,
                vertices: vec![vertex],
                indices: vec![0, 0, 0],
                bounds,
                lightmap_page: None,
                raw_header: Vec::new(),
                draw_state: MaterialDrawState::model_section(),
            }],
            bounds,
            bounding_radius: 1.0,
            attachments,
            magic_vertices: vec![position],
            collision_parts: Vec::new(),
        }
    }

    /// Builds one identity-translated attachment record.
    fn attachment(name: &str, x: f32, y: f32, z: f32) -> ModelAttachment {
        ModelAttachment {
            name: name.to_owned(),
            translation: RenderPosition::new(x, y, z),
            rotation: SceneRotation::identity(),
        }
    }

    #[test]
    fn merge_attachments_composes_nested_child_transforms() {
        let point = RenderPosition::new;
        let mut root = test_mesh(
            "root",
            point(0.0, 0.0, 0.0),
            vec![attachment("child", 1.0, 0.0, 0.0)],
        );
        let registry = AttachmentRegistry::new(&[]);
        let appended = root
            .merge_attachments(&registry, &mut |name| {
                Ok(match name {
                    "child" => Some(test_mesh(
                        "child",
                        point(0.0, 1.0, 0.0),
                        vec![attachment("grandchild", 0.0, 0.0, 2.0)],
                    )),
                    "grandchild" => Some(test_mesh("grandchild", point(0.0, 0.0, 1.0), Vec::new())),
                    _ => None,
                })
            })
            .expect("merge attachments");

        assert!(appended);
        assert_eq!(root.sections.len(), 3);

        let positions: Vec<RenderPosition> = root
            .sections
            .iter()
            .map(|section| section.vertices[0].position)
            .collect();

        assert_eq!(
            positions,
            vec![
                point(0.0, 0.0, 0.0),
                point(1.0, 1.0, 0.0),
                point(1.0, 0.0, 3.0)
            ]
        );
        assert_eq!(root.magic_vertices.len(), 3);
        assert_eq!(
            root.bounds.expect("combined bounds").max,
            point(1.0, 1.0, 3.0)
        );
    }
}
