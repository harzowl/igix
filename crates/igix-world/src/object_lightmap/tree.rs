//! Task-tree recovery and lightmap ref-slot layout from mission callbacks.

use igix_mission::{MissionData, RawTask};
use igix_qvm::Value;

use crate::model::MtpCatalog;

use super::metadata::MetadataLoader;

/// Maximum attachment recursion depth accepted while laying out refs.
const MAX_ATTACHMENT_DEPTH: usize = 16;

/// One reference slot in a lightmap set's `.olm` index sequence.
pub(super) struct RefSlot {
    /// LOD model name contributing this ref.
    pub(super) model: String,

    /// Owning placement raw task index for LOD 0, or `None` for higher LODs.
    pub(super) task: Option<usize>,

    /// Original `ATTA` record-index chain from the owning task model.
    pub(super) attachment_path: Vec<usize>,
}

/// Attachment child model paired with its original `ATTA` record index.
type IndexedAttachment = (usize, String);

pub(super) use crate::task_tree::{TaskTree, build_task_tree};

/// Finds the first model stem argument of a raw task from the MTP name set.
pub(super) fn task_model(task: &RawTask, catalog: &MtpCatalog) -> Option<String> {
    task.arguments.iter().skip(3).find_map(|value| match value {
        Value::String { text } if catalog.contains_name(text) => Some(text.to_ascii_uppercase()),
        _ => None,
    })
}

/// Lays out all ref slots owned by one `LightmapInfo` task tree.
pub(super) fn layout_lightmap_set(
    owner_raw: &usize,
    owner_model: &str,
    mission: &MissionData,
    tree: &TaskTree,
    loader: &mut MetadataLoader<'_>,
) -> Vec<RefSlot> {
    let catalog = loader.catalog();
    let mut slots = Vec::new();

    {
        let mut emitter = RefEmitter {
            loader,
            slots: &mut slots,
        };
        let mut path = Vec::new();

        emitter.emit_model(owner_model, Some(*owner_raw), 0, &mut path);
    }

    let mut descendants = Vec::new();

    if let Some(owner_children) = tree.children.get(*owner_raw) {
        for &child in owner_children {
            collect_descendants(child, &tree.children, &mut descendants);
        }
    }

    for raw_task in descendants {
        add_descendant_slots(raw_task, mission, catalog, loader, &mut slots);
    }

    slots
}

/// Emits one script descendant's model refs when it carries a known model.
fn add_descendant_slots(
    raw_task: usize,
    mission: &MissionData,
    catalog: &MtpCatalog,
    loader: &mut MetadataLoader<'_>,
    slots: &mut Vec<RefSlot>,
) {
    let task = &mission.raw_tasks[raw_task];

    if task.type_name == "LightmapInfo" {
        return;
    }

    let Some(model) = task_model(task, catalog) else {
        return;
    };

    let mut emitter = RefEmitter { loader, slots };
    let mut path = Vec::new();

    emitter.emit_model(&model, Some(raw_task), 0, &mut path);
}

/// Collects one raw task subtree in pre-order.
fn collect_descendants(index: usize, children: &[Vec<usize>], out: &mut Vec<usize>) {
    out.push(index);

    if let Some(task_children) = children.get(index) {
        for &child in task_children {
            collect_descendants(child, children, out);
        }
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
            self.slots.push(RefSlot {
                model: lod_name,
                task: if lod_index == 0 { task } else { None },
                attachment_path: path.clone(),
            });
        }

        let Some(metadata) = self.loader.get(model) else {
            return;
        };
        let (non_portal, portal) = partition_attachments(metadata.attachments, self.loader);

        for (record_index, attachment) in non_portal {
            path.push(record_index);
            self.emit_model(&attachment, task, depth + 1, path);
            path.pop();
        }

        for (record_index, attachment) in portal {
            path.push(record_index);
            self.emit_model(&attachment, task, depth + 1, path);
            path.pop();
        }
    }
}

/// Splits attachments into non-portal and portal child model lists.
fn partition_attachments(
    attachments: Vec<IndexedAttachment>,
    loader: &mut MetadataLoader<'_>,
) -> (Vec<IndexedAttachment>, Vec<IndexedAttachment>) {
    let mut non_portal = Vec::new();
    let mut portal = Vec::new();

    for (record_index, attachment) in attachments {
        let is_portal = loader
            .get(&attachment)
            .is_some_and(|child| child.has_portals);

        if is_portal {
            portal.push((record_index, attachment));
        } else {
            non_portal.push((record_index, attachment));
        }
    }

    (non_portal, portal)
}
