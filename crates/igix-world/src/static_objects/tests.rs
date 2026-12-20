use igix_core::{RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

use crate::geometry::{AxisAlignedBounds, SceneNormal};
use crate::material::MaterialDrawState;
use crate::model::{ModelMesh, ModelMeshSection, ModelVertex};
use crate::static_objects::spline::{
    SplineSegmentSpec, WireSpec, deform_spline_mesh, deform_wire_mesh,
};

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
        colour: igix_formats_loop::Rgba8 {
            red: 255,
            green: 255,
            blue: 255,
            alpha: 255,
        },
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
    RawPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    }
    .to_engine()
}

/// Asserts a render-local position matches expected coordinates.
fn assert_near(actual: RenderPosition, expected: [f32; 3]) {
    assert!((actual.x - expected[0]).abs() < 1.0e-4);
    assert!((actual.y - expected[1]).abs() < 1.0e-4);
    assert!((actual.z - expected[2]).abs() < 1.0e-4);
}

#[test]
fn spline_segment_maps_model_length_axis_and_cross_section() {
    let source = source_mesh(vec![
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
    ]);
    let spec = SplineSegmentSpec {
        raw_task_index: 1,
        model_name: "test_model".to_owned(),
        start: RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        end: RawPosition {
            x: 4096.0,
            y: 0.0,
            z: 0.0,
        },
        start_orientation: OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: 0.0,
        },
        end_orientation: OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: 0.0,
        },
    };
    let spline = deform_spline_mesh(&source, &spec, identity_origin());
    let spline_start = spline.mesh.sections[0].vertices[0].position;
    let spline_end = spline.mesh.sections[0].vertices[1].position;

    assert_near(spline_start, [0.0, 0.5, -0.25]);
    assert_near(spline_end, [1.0, 0.5, -0.25]);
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
        start: RawPosition {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        stop: RawPosition {
            x: 8192.0,
            y: 0.0,
            z: 0.0,
        },
    };
    let wire = deform_wire_mesh(&source, &spec, identity_origin());
    let wire_start = wire.mesh.sections[0].vertices[0].position;
    let wire_end = wire.mesh.sections[0].vertices[1].position;

    assert_near(wire_start, [0.0, 0.2, -0.1]);
    assert_near(wire_end, [2.0, 0.2, 0.1]);
}
