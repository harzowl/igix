//! Placement collection and render-local transform construction.

use igix_core::{EnginePosition, RawPosition, RenderPosition};
use igix_mission::{MissionData, ObjectPosition, OrientationAngles};

use crate::geometry::{
    AxisAlignedBounds, SceneRotation, SceneTransform, raw_position, rebase_engine,
};
use crate::model::{ModelMesh, ModelPlacement, PlacementKind};
use crate::static_objects::usable_model;

/// Temporary placement record before model meshes are resolved.
pub(crate) struct PendingPlacement {
    /// Mission task family.
    pub kind: PlacementKind,

    /// Stable raw task index.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Raw task position triple.
    pub position: ObjectPosition,

    /// Raw task orientation triple.
    pub orientation: OrientationAngles,

    /// Model stem string.
    pub model_name: String,
}

/// Collects typed building, rigid-object and door tasks into pending entries.
pub(crate) fn collect_pending_placements(mission: &MissionData) -> Vec<PendingPlacement> {
    let mut pending = Vec::new();

    for building in &mission.buildings {
        if usable_model(&building.model) {
            pending.push(PendingPlacement {
                kind: PlacementKind::Building,
                raw_task_index: building.header.raw_task_index,
                model_instance_index: 0,
                position: building.position,
                orientation: building.orientation,
                model_name: building.model.clone(),
            });
        }
    }

    for rigid in &mission.rigid_objects {
        if usable_model(&rigid.model) {
            pending.push(PendingPlacement {
                kind: PlacementKind::RigidObject,
                raw_task_index: rigid.header.raw_task_index,
                model_instance_index: 0,
                position: rigid.position,
                orientation: rigid.orientation,
                model_name: rigid.model.clone(),
            });
        }
    }

    for door in &mission.doors {
        if usable_model(&door.model) {
            pending.push(PendingPlacement {
                kind: PlacementKind::Door,
                raw_task_index: door.header.raw_task_index,
                model_instance_index: 0,
                position: door.position_start,
                orientation: door.orientation,
                model_name: door.model.clone(),
            });
        }
    }

    pending
}

/// Builds one render-local placement from a pending task entry and its mesh.
pub(crate) fn build_placement(
    entry: PendingPlacement,
    mesh_index: usize,
    mesh: &ModelMesh,
    origin_engine: EnginePosition,
) -> ModelPlacement {
    let source_position = raw_position(entry.position.x, entry.position.y, entry.position.z);
    let translation = rebase_engine(source_position.to_engine(), origin_engine);
    let rotation = SceneRotation::from_raw_angles(entry.orientation);
    let transform = SceneTransform {
        translation,
        rotation,
    };
    let local_bounds = placement_local_bounds(mesh);
    let render_bounds = transform.transform_bounds(&local_bounds);

    ModelPlacement {
        kind: entry.kind,
        model_name: entry.model_name,
        mesh_index,
        raw_task_index: entry.raw_task_index,
        model_instance_index: entry.model_instance_index,
        transform,
        source_position,
        render_bounds,
        local_radius: mesh.bounding_radius,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: Vec::new(),
    }
}

/// Builds one identity placement for a mesh already baked in render-local space.
pub(crate) fn build_generated_placement(
    kind: PlacementKind,
    raw_task_index: usize,
    model_name: &str,
    source_position: RawPosition,
    mesh_index: usize,
    mesh: &ModelMesh,
) -> ModelPlacement {
    let zero = RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let render_bounds = placement_local_bounds(mesh);

    ModelPlacement {
        kind,
        model_name: model_name.to_owned(),
        mesh_index,
        raw_task_index,
        model_instance_index: 0,
        transform: SceneTransform {
            translation: zero,
            rotation: SceneRotation::identity(),
        },
        source_position,
        render_bounds,
        local_radius: mesh.bounding_radius,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: Vec::new(),
    }
}

/// Returns model-local bounds, substituting a zero point for unbounded meshes.
pub(super) fn placement_local_bounds(mesh: &ModelMesh) -> AxisAlignedBounds {
    let zero = RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    mesh.bounds.unwrap_or(AxisAlignedBounds {
        min: zero,
        max: zero,
    })
}
