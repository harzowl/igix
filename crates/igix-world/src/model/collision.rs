//! MEF collision chunk conversion into model-local engine coordinates.

use crate::model::skin::{PosedSkinnedVertex, RawVector};
use crate::model::{ModelCollisionMaterial, ModelCollisionPart, ModelCollisionTriangle};

impl ModelCollisionPart {
    /// Converts one MEF collision part into model-local engine metres.
    pub(crate) fn from_mef(part: &igix_formats_mef::MefCollisionPart) -> Self {
        let vertices = part
            .vertices
            .iter()
            .map(|vertex| {
                PosedSkinnedVertex::from_raw(
                    RawVector {
                        x: vertex.x,
                        y: vertex.y,
                        z: vertex.z,
                    },
                    RawVector::Y_AXIS,
                )
                .position
            })
            .collect();
        let triangles = part
            .triangles
            .iter()
            .map(|triangle| ModelCollisionTriangle {
                first: u32::from(triangle.first),
                second: u32::from(triangle.second),
                third: u32::from(triangle.third),
                material: triangle.material,
            })
            .collect();
        let materials = part
            .materials
            .iter()
            .map(|material| ModelCollisionMaterial {
                opacity: material.opacity,
                portal: material.portal,
                diffuse: material.diffuse,
                material_id: material.material_id,
            })
            .collect();

        Self {
            layer: part.layer,
            vertices,
            triangles,
            materials,
        }
    }
}
