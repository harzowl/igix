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

/// Pushes one synthetic model and placement into the supplied world.
fn push_collision_placement(
    world: &mut igix_world::WorldScene,
    model_name: &str,
    kind: PlacementKind,
    raw_task_index: usize,
    attachment_path: Vec<usize>,
    collision_parts: Vec<ModelCollisionPart>,
) {
    let local_bounds = AxisAlignedBounds {
        min: RenderPosition::new(-10.0, 0.0, -10.0),
        max: RenderPosition::new(10.0, 1.0, 10.0),
    };

    world.geometry.models.push(ModelMesh {
        model_name: model_name.to_owned(),
        sections: Vec::new(),
        bounds: Some(local_bounds),
        bounding_radius: 15.0,
        attachments: Vec::new(),
        magic_vertices: Vec::new(),
        collision_parts,
    });
    world.geometry.placements.push(ModelPlacement {
        kind,
        model_name: model_name.to_owned(),
        mesh_index: 0,
        raw_task_index,
        model_instance_index: 0,
        local_radius: 15.0,
        lightmap: None,
        baked_vertex_colours: None,
        attachment_path,
        transform: SceneTransform::from_translation(RenderPosition::new(0.0, 0.0, 0.0)),
        source_position: RawPosition::ZERO,
        render_bounds: local_bounds,
    });
}

#[test]
fn world_collision_separates_default_world_and_player_layers() {
    let (mut world, _render) = fixture::world_and_render();

    push_collision_placement(
        &mut world,
        "two_layer_object",
        PlacementKind::Building,
        2000,
        Vec::new(),
        vec![
            flat_collision_part(ModelCollisionLayer::DefaultWorld, 0.0, 7),
            flat_collision_part(ModelCollisionLayer::Player, 0.1, 21),
        ],
    );

    let collision = crate::session::world_collision(&world, None).expect("stage collision");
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

/// Builds one synthetic glass attachment world optionally registered as breakable.
fn glass_attachment_world(breakable: bool) -> igix_world::WorldScene {
    let (mut world, _render) = fixture::world_and_render();

    push_collision_placement(
        &mut world,
        "glass_pane",
        PlacementKind::Attachment,
        2001,
        vec![0],
        vec![flat_collision_part(
            ModelCollisionLayer::DefaultWorld,
            0.0,
            14,
        )],
    );

    if breakable {
        world
            .presentation
            .effect_models
            .breakable_objects
            .push(igix_world::BreakableObject {
                placement_index: 0,
                kind: igix_world::BreakableKind::Glass,
                source: igix_world::BreakableSource {
                    raw_task_index: 2001,
                    model_instance_index: 0,
                    attachment_path: vec![0],
                    shards: Vec::new(),
                },
            });
    }

    world
}

#[test]
fn world_collision_adds_glass_attachments_only_for_glass_material_queries() {
    let world = glass_attachment_world(false);
    let with_glass =
        crate::session::world_collision(&world, Some(14)).expect("stage collision with glass");
    let hit = with_glass
        .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("glass attachment collision hit");

    assert_eq!(hit.material, 14);
    assert_eq!(hit.object_tag, None);

    let without_glass =
        crate::session::world_collision(&world, None).expect("stage collision without glass");
    assert!(
        without_glass
            .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
            .is_none()
    );
}

#[test]
fn tagged_breakable_collision_is_excluded_after_destruction() {
    let world = glass_attachment_world(true);
    let mut tagged = crate::session::world_collision(&world, None).expect("tagged collision");
    let hit = tagged
        .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
        .expect("tagged glass hit");

    assert_eq!(hit.object_tag, Some(0));

    tagged.set_disabled_tags([0]);
    assert!(
        tagged
            .segment_hit(WorldVector::vertical(1.0), WorldVector::vertical(-1.0))
            .is_none()
    );
}
