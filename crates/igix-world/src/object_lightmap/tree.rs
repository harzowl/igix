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

    /// Placement raw task index for LOD 0, or `None` for attachment refs.
    pub(super) task: Option<usize>,
}

/// Parsed parent/child links inferred from nested callback argument units.
pub(super) struct TaskTree {
    /// Direct children raw task indices in argument order.
    children: Vec<Vec<usize>>,

    /// Parent raw task index when nested inside another task call.
    pub(super) parent: Vec<Option<usize>>,
}

/// Builds task children and parents from nested `Task_New` unit arguments.
pub(super) fn build_task_tree(tasks: &[RawTask]) -> TaskTree {
    let mut children = vec![Vec::new(); tasks.len()];
    let mut parent = vec![None; tasks.len()];
    let mut stack: Vec<usize> = Vec::new();

    for (index, task) in tasks.iter().enumerate() {
        let unit_count = task
            .arguments
            .iter()
            .filter(|value| matches!(value, Value::Unit))
            .count();
        let start = stack.len().saturating_sub(unit_count);
        let task_children: Vec<usize> = stack.drain(start..).collect();

        for &child in &task_children {
            parent[child] = Some(index);
        }

        children[index] = task_children;
        stack.push(index);
    }

    TaskTree { children, parent }
}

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
        emitter.emit_model(owner_model, Some(*owner_raw), 0);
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
    emitter.emit_model(&model, Some(raw_task), 0);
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
    fn emit_model(&mut self, model: &str, task: Option<usize>, depth: usize) {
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
            });
        }

        let Some(metadata) = self.loader.get(model) else {
            return;
        };
        let (non_portal, portal) = partition_attachments(metadata.attachments, self.loader);

        for attachment in non_portal {
            self.emit_model(&attachment, None, depth + 1);
        }

        for attachment in portal {
            self.emit_model(&attachment, None, depth + 1);
        }
    }
}

/// Splits attachments into non-portal and portal child model lists.
fn partition_attachments(
    attachments: Vec<String>,
    loader: &mut MetadataLoader<'_>,
) -> (Vec<String>, Vec<String>) {
    let mut non_portal = Vec::new();
    let mut portal = Vec::new();

    for attachment in attachments {
        let is_portal = loader
            .get(&attachment)
            .is_some_and(|child| child.has_portals);

        if is_portal {
            portal.push(attachment);
        } else {
            non_portal.push(attachment);
        }
    }

    (non_portal, portal)
}
