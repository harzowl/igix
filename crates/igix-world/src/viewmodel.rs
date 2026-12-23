//! Retail first-person hand and equipped weapon view-model meshes.

use igix_core::RenderPosition;

use crate::geometry::{AxisAlignedBounds, SceneDirection, SceneNormal};
use crate::model::BonePoseTransform;
use crate::model::{ModelMesh, ModelVertex};

/// One selectable first-person hand and weapon model variant.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewModelVariant {
    /// Authored weapon id selecting this variant.
    pub weapon_id: i32,

    /// `005_01_1` HumanView arm/hand mesh posed with this weapon's stand clip.
    pub hand: ModelMesh,

    /// Equipped weapon mesh attached at the recovered HumanView weapon bone.
    pub weapon: ModelMesh,
}

/// Camera-relative first-person hand and weapon variants decoded from retail models.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewModelScene {
    /// Loaded weapon variants in authored cycle order.
    pub variants: Vec<ViewModelVariant>,
}

impl ViewModelScene {
    /// Reports whether any first-person hand and weapon variant was loaded.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        !self.variants.is_empty()
    }

    /// Returns the first loaded variant weapon id used before gameplay sync.
    #[must_use]
    pub fn initial_weapon_id(&self) -> Option<i32> {
        self.variants.first().map(|variant| variant.weapon_id)
    }

    /// Finds the loaded variant matching one authored weapon id.
    #[must_use]
    pub fn variant(&self, weapon_id: i32) -> Option<&ViewModelVariant> {
        self.variants
            .iter()
            .find(|variant| variant.weapon_id == weapon_id)
    }
}

impl ModelMesh {
    /// Transforms every vertex and normal of a rigid mesh into one bone's frame.
    ///
    /// Retail attaches the weapon model at HumanView skeleton-5 bone 3, using the
    /// bone's posed translation and rotation as the rigid model transform.
    pub(crate) fn attach_to_bone(&mut self, bone: BonePoseTransform) {
        for section in &mut self.sections {
            for vertex in &mut section.vertices {
                transform_vertex(vertex, bone);
            }

            section.bounds = bounds_for_vertices(section.vertices.iter());
        }

        for point in &mut self.magic_vertices {
            *point = transform_point(*point, bone);
        }

        self.bounds =
            bounds_for_vertices(self.sections.iter().flat_map(|section| &section.vertices));
        self.bounding_radius = self.bounds.map_or(0.0, radius_for_bounds);
    }
}

/// Applies one bone rotation and translation to a point.
fn transform_point(point: RenderPosition, bone: BonePoseTransform) -> RenderPosition {
    let rotated = bone.rotation.rotate_position(point);

    RenderPosition {
        x: rotated.x + bone.position.x,
        y: rotated.y + bone.position.y,
        z: rotated.z + bone.position.z,
    }
}

/// Applies one bone rotation and translation to a vertex position and normal.
fn transform_vertex(vertex: &mut ModelVertex, bone: BonePoseTransform) {
    let normal = bone.rotation.rotate_direction(SceneDirection {
        x: vertex.normal.x,
        y: vertex.normal.y,
        z: vertex.normal.z,
    });

    vertex.position = transform_point(vertex.position, bone);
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
