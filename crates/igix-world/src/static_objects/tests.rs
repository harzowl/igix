use igix_core::{RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

use crate::geometry::{AxisAlignedBounds, SceneNormal};
use crate::material::MaterialDrawState;
use crate::model::{
    ModelCollisionPart, ModelCollisionTriangle, ModelMesh, ModelMeshSection, ModelVertex,
};
use crate::static_objects::spline::{DeformedMesh, SplineSegmentSpec, WireSpec};

/// Builds one white test vertex with an upward normal at a render-local position.
fn vertex(position: RenderPosition) -> ModelVertex {
    ModelVertex {
        position,
        normal: SceneNormal {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        uv: crate::texture::TextureCoordinate::zero(),
        secondary_uv: None,
        colour: igix_formats_loop::Rgba8::opaque(255, 255, 255),
    }
}

/// Wraps test vertices in a single-section textured mesh.
fn source_mesh(vertices: Vec<ModelVertex>) -> ModelMesh {
    let positions: Vec<RenderPosition> = vertices.iter().map(|vertex| vertex.position).collect();

    ModelMesh {
        model_name: "test_model".to_owned(),
        sections: vec![ModelMeshSection {
            texture_slot: Some(0),
            texture_name: Some("test".to_owned()),
            texture_index: Some(0),
            bounds: AxisAlignedBounds::from_positions(&positions),
            vertices,
            indices: vec![0, 1, 0],
            lightmap_page: None,
            raw_header: vec![0; 0x1c],
            draw_state: MaterialDrawState::model_section(),
        }],
        bounds: AxisAlignedBounds::from_positions(&positions),
        bounding_radius: 1.0,
        attachments: Vec::new(),
        magic_vertices: Vec::new(),
        collision_parts: Vec::new(),
    }
}

/// Returns the engine-space world origin used as the test rebase anchor.
fn identity_origin() -> igix_core::EnginePosition {
    RawPosition::ZERO.to_engine()
}

/// Asserts a render-local position matches expected coordinates.
fn assert_near(actual: RenderPosition, expected: [f32; 3]) {
    assert!((actual.x - expected[0]).abs() < 1.0e-4);
    assert!((actual.y - expected[1]).abs() < 1.0e-4);
    assert!((actual.z - expected[2]).abs() < 1.0e-4);
}

/// Builds the two-vertex model used by spline deformation tests.
fn spline_source_mesh() -> ModelMesh {
    source_mesh(vec![
        vertex(RenderPosition {
            x: -0.5,
            y: 0.5,
            z: -0.25,
        }),
        vertex(RenderPosition {
            x: 0.5,
            y: 0.5,
            z: -0.25,
        }),
    ])
}

/// Builds one unit-length segment specification with an authored collision LOD.
fn spline_spec(raw_task_index: usize, collision_lod: i32) -> SplineSegmentSpec {
    SplineSegmentSpec {
        raw_task_index,
        model_name: "test_model".to_owned(),
        collision_lod,
        start: RawPosition::ZERO,
        end: RawPosition {
            x: 4096.0,
            y: 0.0,
            z: 0.0,
        },
        start_orientation: OrientationAngles::zero(),
        end_orientation: OrientationAngles::zero(),
        lighting_effect: crate::model::PlacementLightingEffect::default(),
    }
}

#[test]
fn spline_segment_maps_model_length_axis_and_cross_section() {
    let source = spline_source_mesh();
    let spec = spline_spec(1, 0);
    let spline = DeformedMesh::from_spline_mesh(&source, &source, &spec, identity_origin());
    let spline_start = spline.mesh.sections[0].vertices[0].position;
    let spline_end = spline.mesh.sections[0].vertices[1].position;

    assert_near(spline_start, [0.0, 0.5, -0.25]);
    assert_near(spline_end, [1.0, 0.5, -0.25]);
}

/// Builds one two-vertex collision part in the segment model's length axis.
fn spline_collision_part() -> ModelCollisionPart {
    ModelCollisionPart {
        vertices: vec![
            RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            RenderPosition {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
        ],
        triangles: vec![ModelCollisionTriangle {
            first: 0,
            second: 1,
            third: 0,
            material: 0,
        }],
        materials: Vec::new(),
    }
}

#[test]
fn spline_collision_lod_deforms_selected_collision_parts() {
    let source = spline_source_mesh();
    let mut collision_source = source.clone();
    collision_source.collision_parts = vec![spline_collision_part()];

    let spec = spline_spec(3, 1);
    let spline =
        DeformedMesh::from_spline_mesh(&source, &collision_source, &spec, identity_origin());

    assert_eq!(spline.mesh.collision_parts.len(), 1);
    assert_near(spline.mesh.collision_parts[0].vertices[0], [0.5, 0.0, 0.0]);
    assert_near(spline.mesh.collision_parts[0].vertices[1], [1.0, 0.0, 0.0]);
}

#[test]
fn wire_segment_stretches_model_y_axis_between_endpoints() {
    let source = source_mesh(vec![
        vertex(RenderPosition {
            x: 0.1,
            y: 0.2,
            z: 0.5,
        }),
        vertex(RenderPosition {
            x: -0.1,
            y: 0.2,
            z: -0.5,
        }),
    ]);
    let spec = WireSpec {
        raw_task_index: 2,
        model_name: "test_model".to_owned(),
        start: RawPosition::ZERO,
        stop: RawPosition {
            x: 8192.0,
            y: 0.0,
            z: 0.0,
        },
    };
    let wire = DeformedMesh::from_wire_mesh(&source, &spec, identity_origin());
    let wire_start = wire.mesh.sections[0].vertices[0].position;
    let wire_end = wire.mesh.sections[0].vertices[1].position;

    assert_near(wire_start, [0.0, 0.2, -0.1]);
    assert_near(wire_end, [2.0, 0.2, 0.1]);
}
