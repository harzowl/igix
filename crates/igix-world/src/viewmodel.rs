//! Retail first-person hand and equipped weapon view-model meshes.

use igix_core::RenderPosition;

use crate::geometry::{AxisAlignedBounds, SceneDirection, SceneNormal};
use crate::model::BonePoseTransform;
use crate::model::{ModelMesh, ModelVertex};

/// Camera-relative first-person hand and weapon meshes decoded from retail models.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelScene {
    /// `005_01_1` HumanView arm/hand mesh posed with skeleton 5 idle clip 2.
    pub hand: Option<ModelMesh>,

    /// Equipped weapon mesh attached at the recovered HumanView weapon bone.
    pub weapon: Option<ModelMesh>,
}

impl ViewModelScene {
    /// Reports whether both first-person hand and weapon meshes were loaded.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.hand.is_some() && self.weapon.is_some()
    }
}

/// Transforms every vertex and normal of a rigid mesh into one bone's frame.
///
/// Retail attaches the weapon model at HumanView skeleton-5 bone 3, using the
/// bone's posed translation and rotation as the rigid model transform.
pub(crate) fn attach_to_bone(mesh: &mut ModelMesh, bone: BonePoseTransform) {
    for section in &mut mesh.sections {
        for vertex in &mut section.vertices {
            transform_vertex(vertex, bone);
        }

        section.bounds = bounds_for_vertices(section.vertices.iter());
    }

    mesh.bounds = bounds_for_vertices(mesh.sections.iter().flat_map(|section| &section.vertices));
    mesh.bounding_radius = mesh.bounds.map_or(0.0, radius_for_bounds);
}

/// Applies one bone rotation and translation to a vertex position and normal.
fn transform_vertex(vertex: &mut ModelVertex, bone: BonePoseTransform) {
    let rotated = bone.rotation.rotate_position(vertex.position);
    let normal = bone.rotation.rotate_direction(SceneDirection {
        x: vertex.normal.x,
        y: vertex.normal.y,
        z: vertex.normal.z,
    });

    vertex.position = RenderPosition {
        x: rotated.x + bone.position.x,
        y: rotated.y + bone.position.y,
        z: rotated.z + bone.position.z,
    };
    vertex.normal = SceneNormal {
        x: normal.x,
        y: normal.y,
        z: normal.z,
    };
}

/// Computes bounds for a vertex iterator in model-local engine metres.
fn bounds_for_vertices<'a>(
    vertices: impl Iterator<Item = &'a ModelVertex>,
) -> Option<AxisAlignedBounds> {
    let positions: Vec<RenderPosition> = vertices.map(|vertex| vertex.position).collect();

    AxisAlignedBounds::from_positions(&positions)
}

/// Computes a bounding radius covering all eight bounds corners.
fn radius_for_bounds(bounds: AxisAlignedBounds) -> f32 {
    let corners = [
        bounds.min,
        bounds.max,
        RenderPosition {
            x: bounds.min.x,
            y: bounds.max.y,
            z: bounds.min.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.min.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.min.x,
            y: bounds.min.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.max.y,
            z: bounds.min.z,
        },
        RenderPosition {
            x: bounds.min.x,
            y: bounds.max.y,
            z: bounds.max.z,
        },
        RenderPosition {
            x: bounds.max.x,
            y: bounds.min.y,
            z: bounds.min.z,
        },
    ];

    corners
        .into_iter()
        .map(|point| (point.x * point.x + point.y * point.y + point.z * point.z).sqrt())
        .fold(0.0_f32, f32::max)
}
