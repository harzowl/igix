//! Host assembly tests for recovered two-layer model collision meshes.

use igix_core::{RawPosition, RenderPosition};
use igix_gameplay::player::WorldVector;
use igix_world::{
    AxisAlignedBounds, ModelCollisionLayer, ModelCollisionMaterial, ModelCollisionPart,
    ModelCollisionTriangle, ModelMesh, ModelPlacement, PlacementKind, SceneTransform,
};

use crate::tests::fixture;

/// Builds one flat collision part at a chosen height and material.
fn flat_collision_part(layer: ModelCollisionLayer, y: f32, material_id: i16) -> ModelCollisionPart {
    ModelCollisionPart {
        layer,
        vertices: vec![
            RenderPosition::new(-10.0, y, 10.0),
            RenderPosition::new(10.0, y, 10.0),
            RenderPosition::new(0.0, y, -10.0),
        ],
        triangles: vec![ModelCollisionTriangle {
            first: 0,
            second: 1,
            third: 2,
            material: 0,
        }],
        materials: vec![ModelCollisionMaterial {
            opacity: 0.0,
            portal: 0xffff,
            diffuse: 0,
            material_id,
        }],
    }
}

#[test]
fn world_collision_separates_default_world_and_player_layers() {
    let (mut world, _render) = fixture::world_and_render();
    let local_bounds = AxisAlignedBounds {
        min: RenderPosition::new(-10.0, 0.0, -10.0),
        max: RenderPosition::new(10.0, 1.0, 10.0),
    };

    world.geometry.models.push(ModelMesh {
        model_name: "two_layer_object".to_owned(),
        sections: Vec::new(),
        bounds: Some(local_bounds),
        bounding_radius: 15.0,
        attachments: Vec::new(),
        magic_vertices: Vec::new(),
        collision_parts: vec![
            flat_collision_part(ModelCollisionLayer::DefaultWorld, 0.0, 7),
            flat_collision_part(ModelCollisionLayer::Player, 0.1, 21),
        ],
    });
    world.geometry.placements.push(ModelPlacement {
        kind: PlacementKind::Building,
        model_name: "two_layer_object".to_owned(),
        mesh_index: 0,
        raw_task_index: 2000,
        model_instance_index: 0,
        local_radius: 15.0,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path: Vec::new(),
        transform: SceneTransform::from_translation(RenderPosition::new(0.0, 0.0, 0.0)),
        source_position: RawPosition::ZERO,
        render_bounds: local_bounds,
    });

    let collision = crate::session::world_collision(&world).expect("stage collision");
    let world_hit = collision
        .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("default world floor");
    let support = collision
        .ground_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("player hull support");

    assert_eq!(world_hit.material, 7);
    assert!(world_hit.point.y.abs() < 1.0e-6);
    assert!((support.point.y - 0.1).abs() < 1.0e-6);
    assert_eq!(support.material, 7);
}
