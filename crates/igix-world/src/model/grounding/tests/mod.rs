use std::collections::HashSet;

use igix_core::RawPosition;

use super::*;
use crate::geometry::{SceneNormal, SceneRotation, SceneTransform};
use crate::material::MaterialDrawState;
use crate::model::{ModelMeshSection, ModelVertex, PlacementKind};
use crate::texture::TextureCoordinate;

/// Builds a one-triangle model whose triangle lies at local height `surface_y`.
fn floor_mesh(surface_y: f32) -> ModelMesh {
    let vertices = vec![
        test_vertex(-1.0, surface_y, -1.0),
        test_vertex(1.0, surface_y, -1.0),
        test_vertex(0.0, surface_y, 1.0),
    ];
    let positions: Vec<RenderPosition> = vertices.iter().map(|v| v.position).collect();
    let bounds = AxisAlignedBounds::from_positions(&positions);

    ModelMesh {
        magic_vertices: Vec::new(),
        collision_parts: Vec::new(),
        attachments: Vec::new(),
        bounding_radius: 1.0,
        bounds,
        sections: vec![ModelMeshSection {
            texture_slot: None,
            texture_name: None,
            texture_index: None,
            vertices,
            indices: vec![0, 1, 2],
            bounds,
            lightmap_page: None,
            raw_header: Vec::new(),
            draw_state: MaterialDrawState::model_section(),
        }],
        model_name: "floor".to_owned(),
    }
}

/// Builds one test model vertex with a reordered literal for this module.
fn test_vertex(x: f32, y: f32, z: f32) -> ModelVertex {
    ModelVertex {
        colour: igix_formats_loop::Rgba8::opaque(255, 255, 255),
        secondary_uv: None,
        uv: TextureCoordinate::zero(),
        normal: SceneNormal {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        position: RenderPosition { x, y, z },
    }
}

/// Builds a skinned character mesh whose feet sit at local `-1.0`.
fn character_mesh() -> ModelMesh {
    ModelMesh {
        magic_vertices: Vec::new(),
        collision_parts: Vec::new(),
        attachments: Vec::new(),
        bounding_radius: 1.0,
        bounds: Some(AxisAlignedBounds {
            min: RenderPosition {
                x: -0.5,
                y: -1.0,
                z: -0.5,
            },
            max: RenderPosition {
                x: 0.5,
                y: 1.0,
                z: 0.5,
            },
        }),
        sections: Vec::new(),
        model_name: "character".to_owned(),
    }
}

/// Builds one immutable placement with a computed render bound.
fn placement(
    kind: PlacementKind,
    mesh: &ModelMesh,
    mesh_index: usize,
    raw_z: f32,
    translation_y: f32,
) -> ModelPlacement {
    let transform = SceneTransform {
        translation: RenderPosition {
            x: 0.0,
            y: translation_y,
            z: 0.0,
        },
        rotation: SceneRotation::identity(),
    };
    let local = mesh.local_bounds();

    ModelPlacement {
        kind,
        model_name: mesh.model_name.clone(),
        mesh_index,
        raw_task_index: if kind.anchors_at_feet() { 2 } else { 1 },
        model_instance_index: 0,
        local_radius: 1.0,
        lightmap: None,
        shading: crate::model::PlacementShading::default(),
        attachment_path: Vec::new(),
        transform,
        source_position: RawPosition {
            x: 0.0,
            y: 0.0,
            z: f64::from(raw_z),
        },
        render_bounds: transform.transform_bounds(&local),
    }
}

/// Runs character grounding over one floor placement and returns the character.
fn run_case(
    floor_y: f32,
    declared_z: f32,
    translation_y: f32,
    carried: &HashSet<usize>,
) -> ModelPlacement {
    let floor = floor_mesh(floor_y);
    let character = character_mesh();
    let origin = RawPosition::ZERO.to_engine();
    let mut placements = vec![
        placement(PlacementKind::RigidObject, &floor, 0, 0.0, 0.0),
        placement(
            PlacementKind::HumanSoldier,
            &character,
            1,
            declared_z,
            translation_y,
        ),
    ];

    ground_character_placements(
        &mut placements,
        &[floor, character],
        &TerrainScene::empty(),
        origin,
        carried,
    );

    placements.remove(1)
}

#[test]
fn grounds_character_on_floor_within_probe() {
    let character = run_case(0.0, 4096.0, 2.0, &HashSet::new());

    assert!((character.transform.translation.y - 1.0).abs() < 1.0e-6);
}

#[test]
fn keeps_authored_feet_when_no_support_is_in_range() {
    let character = run_case(-8.0, 4096.0, 2.0, &HashSet::new());

    assert!((character.transform.translation.y - 2.0).abs() < 1.0e-6);
}

#[test]
fn keeps_carried_character_at_authored_task_position() {
    let character = run_case(2.0, 4096.0, 2.0, &HashSet::from([2]));

    assert!((character.transform.translation.y - 1.0).abs() < 1.0e-6);
}
