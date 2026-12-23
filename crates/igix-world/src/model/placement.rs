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

    /// Raw task position triple.
    pub position: ObjectPosition,

    /// Raw task orientation triple.
    pub orientation: OrientationAngles,

    /// Stable raw task index.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Model stem string.
    pub model_name: String,

    /// Authored dirlight response for this placement.
    pub lighting_effect: crate::model::PlacementLightingEffect,
}

impl PendingPlacement {
    /// Collects typed building, rigid-object and door tasks into pending entries.
    pub(crate) fn collect(mission: &MissionData) -> Vec<Self> {
        let mut pending = Vec::new();

        for building in &mission.world_state.buildings {
            if usable_model(&building.placement.model_name.model) {
                pending.push(Self {
                    kind: PlacementKind::Building,
                    raw_task_index: building.header.raw_task_index,
                    model_instance_index: 0,
                    model_name: building.placement.model_name.model.clone(),
                    position: building.placement.position,
                    orientation: building.placement.orientation,
                    lighting_effect: crate::model::PlacementLightingEffect::default(),
                });
            }
        }

        for rigid in &mission.world_state.rigid_objects {
            if usable_model(&rigid.model) {
                pending.push(Self {
                    kind: PlacementKind::RigidObject,
                    raw_task_index: rigid.header.raw_task_index,
                    model_instance_index: 0,
                    model_name: rigid.model.clone(),
                    position: rigid.position,
                    orientation: rigid.orientation,
                    lighting_effect: crate::model::PlacementLightingEffect::from_authored(
                        rigid.dirlight_ambient_effect,
                        rigid.dirlight_angular_effect,
                    ),
                });
            }
        }

        for door in &mission.world_state.doors {
            if usable_model(&door.state.model) {
                pending.push(Self {
                    kind: PlacementKind::Door,
                    raw_task_index: door.header.raw_task_index,
                    model_instance_index: 0,
                    model_name: door.state.model.clone(),
                    position: door.position_start,
                    orientation: door.orientation,
                    lighting_effect: crate::model::PlacementLightingEffect::default(),
                });
            }
        }

        pending
    }
}

impl ModelPlacement {
    /// Builds one render-local placement from a pending task entry and its mesh.
    pub(crate) fn from_pending(
        entry: PendingPlacement,
        mesh_index: usize,
        mesh: &ModelMesh,
        origin_engine: EnginePosition,
    ) -> Self {
        let source_position = raw_position(entry.position.x, entry.position.y, entry.position.z);
        let mut translation = rebase_engine(source_position.to_engine(), origin_engine);
        let rotation = SceneRotation::from_raw_angles(entry.orientation);

        if entry.kind.anchors_at_feet()
            && let Some(bounds) = mesh.bounds
        {
            translation.y -= bounds.min.y;
        }

        let transform = SceneTransform {
            translation,
            rotation,
        };
        let local_bounds = mesh.local_bounds();
        let render_bounds = transform.transform_bounds(&local_bounds);
        let lighting = crate::model::UnbakedPlacementLighting::empty();

        Self {
            kind: entry.kind,
            model_name: entry.model_name,
            mesh_index,
            raw_task_index: entry.raw_task_index,
            model_instance_index: entry.model_instance_index,
            local_radius: mesh.bounding_radius,
            lightmap: lighting.lightmap,
            shading: crate::model::PlacementShading {
                baked_vertex_colours: lighting.baked_vertex_colours,
                lighting_effect: entry.lighting_effect,
            },
            attachment_path: Vec::new(),
            transform,
            source_position,
            render_bounds,
        }
    }

    /// Builds one identity placement for a mesh already baked in render-local space.
    pub(crate) fn from_generated(
        kind: PlacementKind,
        raw_task_index: usize,
        model_name: &str,
        source_position: RawPosition,
        mesh_index: usize,
        mesh: &ModelMesh,
        lighting_effect: crate::model::PlacementLightingEffect,
    ) -> Self {
        let zero = RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let render_bounds = mesh.local_bounds();
        let lighting = crate::model::UnbakedPlacementLighting::empty();

        Self {
            kind,
            model_name: model_name.to_owned(),
            mesh_index,
            raw_task_index,
            model_instance_index: 0,
            local_radius: mesh.bounding_radius,
            lightmap: lighting.lightmap,
            shading: crate::model::PlacementShading {
                baked_vertex_colours: lighting.baked_vertex_colours,
                lighting_effect,
            },
            attachment_path: Vec::new(),
            transform: SceneTransform::from_translation(zero),
            source_position,
            render_bounds,
        }
    }
}

impl ModelMesh {
    /// Returns model-local bounds, substituting a zero point for unbounded meshes.
    pub(super) fn local_bounds(&self) -> AxisAlignedBounds {
        let zero = RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };

        self.bounds.unwrap_or(AxisAlignedBounds {
            min: zero,
            max: zero,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use igix_core::RawPosition;
    use igix_mission::OrientationAngles;

    /// Builds a mesh whose local feet sit one metre below its origin.
    fn low_origin_mesh() -> ModelMesh {
        ModelMesh {
            model_name: "character".to_owned(),
            sections: Vec::new(),
            bounds: Some(AxisAlignedBounds {
                min: RenderPosition {
                    x: -0.5,
                    y: -1.0,
                    z: -0.5,
                },
                max: RenderPosition {
                    x: 0.5,
                    y: 0.8,
                    z: 0.5,
                },
            }),
            bounding_radius: 1.0,
            attachments: Vec::new(),
            magic_vertices: Vec::new(),
            collision_parts: Vec::new(),
        }
    }

    /// Builds one pending placement at the raw origin.
    fn pending(kind: PlacementKind) -> PendingPlacement {
        PendingPlacement {
            kind,
            raw_task_index: 1,
            model_instance_index: 0,
            model_name: "character".to_owned(),
            position: ObjectPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            orientation: OrientationAngles::zero(),
            lighting_effect: crate::model::PlacementLightingEffect::default(),
        }
    }

    #[test]
    fn character_placement_lifts_lowest_local_point_to_task_position() {
        let origin = RawPosition::ZERO.to_engine();
        let mesh = low_origin_mesh();
        let character =
            ModelPlacement::from_pending(pending(PlacementKind::HumanSoldier), 0, &mesh, origin);
        let vehicle = ModelPlacement::from_pending(pending(PlacementKind::Car), 0, &mesh, origin);

        assert!((character.transform.translation.y - 1.0).abs() < 1.0e-6);
        assert!(vehicle.transform.translation.y.abs() < 1.0e-6);
    }
}
