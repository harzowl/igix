//! MEF collision chunk conversion into model-local engine coordinates.

use crate::model::skin::{RawVector, convert_raw_vertex};
use crate::model::{ModelCollisionMaterial, ModelCollisionPart, ModelCollisionTriangle};

/// Converts one MEF collision part into model-local engine metres.
pub(crate) fn convert_collision_part(
    part: &igix_formats_mef::MefCollisionPart,
) -> ModelCollisionPart {
    let vertices = part
        .vertices
        .iter()
        .map(|vertex| {
            convert_raw_vertex(
                RawVector {
                    x: vertex.x,
                    y: vertex.y,
                    z: vertex.z,
                },
                RawVector {
                    x: 0.0,
                    y: 1.0,
                    z: 0.0,
                },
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

    ModelCollisionPart {
        vertices,
        triangles,
        materials,
    }
}
