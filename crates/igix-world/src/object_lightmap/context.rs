//! Shared binding context for one lightmap info task.

use std::collections::{BTreeMap, HashMap};

use igix_mission::{MissionData, TaskTree};

use crate::model::{ModelMesh, ModelPlacement, MtpCatalog};

/// Shared inputs for binding one `LightmapInfo` task's refs.
pub(super) struct InfoContext<'a, 'b> {
    /// Mission owning raw tasks and lightmap info records.
    pub(super) mission: &'a MissionData,

    /// Logical archive path used in diagnostics.
    pub(super) archive_path: &'a str,

    /// Objective `.olm` payloads keyed by stem and ref index.
    pub(super) groups: &'a HashMap<String, BTreeMap<u32, &'b [u8]>>,

    /// Placement lookup by owning raw task, model-instance index and attachment path.
    pub(super) placement_by_raw: &'a HashMap<PlacementKey, usize>,

    /// Loaded model meshes checked for format-3 lightmap sections.
    pub(super) models: &'a [ModelMesh],

    /// Static placements in world scene order.
    pub(super) placements: &'a [ModelPlacement],

    /// Recovered task tree for ownership and descendants.
    pub(super) tree: &'a TaskTree,

    /// MTP catalog used for task model resolution.
    pub(super) catalog: &'a MtpCatalog,
}

/// Placement identity made of owning task, model instance and attachment chain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlacementKey {
    /// Raw mission task index owning the placement.
    pub(crate) raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub(crate) model_instance_index: usize,

    /// `ATTA` record-index chain from the task model to the placement.
    pub(crate) attachment_path: Vec<usize>,
}
