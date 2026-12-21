//! Task-tree recovery and lightmap ref-slot layout from mission callbacks.

use std::collections::HashMap;

use igix_mission::{MissionData, RawTask, TaskTree};
use igix_qvm::Value;

use crate::model::MtpCatalog;

use super::metadata::{IndexedAttachment, MetadataLoader};
use igix_mission::TaskType;

/// Maximum attachment recursion depth accepted while laying out refs.
const MAX_ATTACHMENT_DEPTH: usize = 16;

/// One reference slot in a lightmap set's `.olm` index sequence.
pub(super) struct RefSlot {
    /// LOD model name contributing this ref.
    pub(super) model: String,

    /// Owning placement raw task index for LOD 0, or `None` for higher LODs.
    pub(super) task: Option<usize>,

    /// Owning placement model-instance index for LOD 0, or `None` for higher LODs.
    pub(super) model_instance: Option<usize>,

    /// Original `ATTA` record-index chain from the owning task model.
    pub(super) attachment_path: Vec<usize>,
}

/// Finds the first model stem argument of a raw task from the MTP name set.
pub(super) fn task_model(task: &RawTask, catalog: &MtpCatalog) -> Option<String> {
    task.arguments.iter().skip(3).find_map(|value| match value {
        Value::String { text } if catalog.contains_name(text) => Some(text.to_ascii_uppercase()),
        _ => None,
    })
}

impl RefSlot {
    /// Lays out all ref slots owned by one `LightmapInfo` task tree.
    pub(super) fn layout_set(
        owner_raw: &usize,
        owner_model: &str,
        mission: &MissionData,
        tree: &TaskTree,
        loader: &mut MetadataLoader<'_>,
    ) -> Vec<Self> {
        let catalog = loader.catalog();
        let static_models = static_task_models(mission);
        let owner_models = static_models
            .get(owner_raw)
            .cloned()
            .unwrap_or_else(|| vec![owner_model.to_owned()]);
        let mut slots = Vec::new();

        {
            let mut emitter = RefEmitter {
                loader,
                slots: &mut slots,
            };

            emit_task_models(&mut emitter, *owner_raw, &owner_models);
        }

        let mut descendants = Vec::new();

        for &child in tree.children(*owner_raw) {
            collect_descendants(child, tree, &mut descendants);
        }

        for raw_task in descendants {
            add_descendant_slots(
                raw_task,
                mission,
                catalog,
                loader,
                &static_models,
                &mut slots,
            );
        }

        slots
    }
}

/// Collects placed static-object model names keyed by raw task index.
fn static_task_models(mission: &MissionData) -> HashMap<usize, Vec<String>> {
    let mut models: HashMap<usize, Vec<String>> = HashMap::new();

    for instance in crate::static_objects::StaticObjectInstance::collect(mission) {
        models
            .entry(instance.raw_task_index)
            .or_default()
            .push(instance.model_name);
    }

    for train in &mission.model_state.trains {
        if crate::static_objects::usable_model(&train.parameters.model) {
            models
                .entry(train.header.raw_task_index)
                .or_default()
                .push(train.parameters.model.clone());
        }
    }

    models
}

/// Emits one script descendant's placed model refs in instance order.
fn add_descendant_slots(
    raw_task: usize,
    mission: &MissionData,
    catalog: &MtpCatalog,
    loader: &mut MetadataLoader<'_>,
    static_models: &HashMap<usize, Vec<String>>,
    slots: &mut Vec<RefSlot>,
) {
    let task = &mission.world_state.raw_tasks[raw_task];

    if TaskType::from_name(&task.type_name) == Some(TaskType::LightmapInfo) {
        return;
    }

    let models = static_models
        .get(&raw_task)
        .cloned()
        .or_else(|| task_model(task, catalog).map(|model| vec![model]));
    let Some(models) = models else {
        return;
    };
    let mut emitter = RefEmitter { loader, slots };

    emit_task_models(&mut emitter, raw_task, &models);
}

/// Emits refs for each placed model instance of one task in placement order.
fn emit_task_models(emitter: &mut RefEmitter<'_, '_>, raw_task: usize, models: &[String]) {
    for (model_instance, model) in models.iter().enumerate() {
        let mut path = Vec::new();

        emitter.emit_model(model, Some(raw_task), Some(model_instance), 0, &mut path);
    }
}

/// Collects one raw task subtree in pre-order.
fn collect_descendants(index: usize, tree: &TaskTree, out: &mut Vec<usize>) {
    out.push(index);

    for &child in tree.children(index) {
        collect_descendants(child, tree, out);
    }
}

/// Emits model LOD refs and recursively attached magic-object refs.
struct RefEmitter<'a, 'b> {
    /// Shared metadata loader for model chunks.
    loader: &'a mut MetadataLoader<'b>,

    /// Destination ref-slot list.
    slots: &'a mut Vec<RefSlot>,
}

impl RefEmitter<'_, '_> {
    /// Appends one object's LOD refs, then non-portal and portal attachments.
    fn emit_model(
        &mut self,
        model: &str,
        task: Option<usize>,
        model_instance: Option<usize>,
        depth: usize,
        path: &mut Vec<usize>,
    ) {
        if depth > MAX_ATTACHMENT_DEPTH {
            return;
        }

        let lods = self.loader.lod_names(model);

        if lods.is_empty() {
            return;
        }

        for (lod_index, lod_name) in lods.into_iter().enumerate() {
            let has_lightmap = self
                .loader
                .get(&lod_name)
                .is_some_and(|metadata| !metadata.dimensions.is_empty());

            // Models without LTMP pages contribute no `.olm` ref; keeping
            // them would shift every following ref slot out of alignment.
            if !has_lightmap {
                continue;
            }

            let root = lod_index == 0;

            self.slots.push(RefSlot {
                model: lod_name,
                task: if root { task } else { None },
                model_instance: if root { model_instance } else { None },
                attachment_path: path.clone(),
            });
        }

        let magic_children = self.loader.magic_children(model);

        for child in magic_children {
            self.emit_model(&child, None, None, depth + 1, path);
        }

        let Some(metadata) = self.loader.get(model) else {
            return;
        };
        let partitioned = partition_attachments(metadata.attachments, self.loader);

        for attachment in partitioned.non_portal {
            path.push(attachment.record_index);
            self.emit_model(
                &attachment.model_name,
                task,
                model_instance,
                depth + 1,
                path,
            );
            path.pop();
        }

        for attachment in partitioned.portal {
            path.push(attachment.record_index);
            self.emit_model(
                &attachment.model_name,
                task,
                model_instance,
                depth + 1,
                path,
            );
            path.pop();
        }
    }
}

/// Attachment lists separated by whether each child model has portals.
struct PartitionedAttachments {
    /// Child models without a non-empty portal chunk.
    non_portal: Vec<IndexedAttachment>,

    /// Child models carrying a non-empty portal chunk.
    portal: Vec<IndexedAttachment>,
}

/// Splits attachments into non-portal and portal child model lists.
fn partition_attachments(
    attachments: Vec<IndexedAttachment>,
    loader: &mut MetadataLoader<'_>,
) -> PartitionedAttachments {
    let mut non_portal = Vec::new();
    let mut portal = Vec::new();

    for attachment in attachments {
        let is_portal = loader
            .get(&attachment.model_name)
            .is_some_and(|child| child.has_portals);

        if is_portal {
            portal.push(attachment);
        } else {
            non_portal.push(attachment);
        }
    }

    PartitionedAttachments { non_portal, portal }
}
