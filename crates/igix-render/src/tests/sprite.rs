use bevy::math::Vec3;
use bevy::mesh::{Indices, Mesh, VertexAttributeValues};
use bevy::prelude::{App, Assets, Mesh3d, Update};

use igix_world::{
    MaterialDrawState, ModelVertex, Rgba8, SceneNormal, SceneRotation, TextureCoordinate,
};

use super::spawn::headless_app;
use crate::scene::RenderSceneData;
use crate::sprite_runtime::{SpriteTriangle, sorted_triangle_indices, update_sprite_runtime};
use crate::systems::{CameraTracking, ObjectCullBound};
use crate::tests::fixture;

#[test]
fn sprite_triangle_order_sorts_far_before_near() {
    let centroids = vec![
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, 3.0),
        Vec3::new(0.0, 0.0, 2.0),
    ];
    let triangles = vec![
        SpriteTriangle {
            first: 0,
            second: 1,
            third: 2,
        },
        SpriteTriangle {
            first: 3,
            second: 4,
            third: 5,
        },
        SpriteTriangle {
            first: 6,
            second: 7,
            third: 8,
        },
    ];
    let forward =
        sorted_triangle_indices(&centroids, &triangles, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0));
    let backward = sorted_triangle_indices(
        &centroids,
        &triangles,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -1.0),
    );

    assert_eq!(forward, vec![3, 4, 5, 6, 7, 8, 0, 1, 2]);
    assert_eq!(backward, vec![0, 1, 2, 6, 7, 8, 3, 4, 5]);
}

#[test]
fn sprite_batches_merge_lightmapped_and_unlightmapped_sections() {
    let mut world = fixture::synthetic_scene();

    world.models[0].sections[0].draw_state = MaterialDrawState::model_sprite();
    world.models[0].sections[1].draw_state = MaterialDrawState::model_sprite();
    fixture::add_object_lightmap_page(&mut world);

    let scene = RenderSceneData::from_world(&world);
    let plan = &scene.plan;
    let assets = scene.assets.as_ref().expect("pending assets");

    assert_eq!(plan.model_batches.len(), 1);
    assert_eq!(
        plan.model_batches[0].state.blend,
        igix_world::BlendMode::AlphaBlend
    );
    assert!(plan.model_batches[0].lightmapped);

    let mesh = &assets.model_meshes[plan.model_batches[0].mesh_index];
    let Some(VertexAttributeValues::Float32x2(uv_b)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1) else {
        panic!("secondary UV attribute expected");
    };

    assert!(uv_b[0][0] >= 0.0);
    assert_eq!(&uv_b[3..], &vec![[-1.0, -1.0]; 9][..]);
}

#[test]
fn sprite_runtime_reorders_mesh_indices_when_camera_turns() {
    let world = sprite_test_world(two_depth_triangles(), vec![3, 4, 5, 0, 1, 2]);
    let mut app = sorted_app(RenderSceneData::from_world(&world));

    assert_eq!(sprite_indices(&mut app), vec![0, 2, 1, 3, 5, 4]);

    set_sprite_forward(&mut app, Vec3::new(0.0, 0.0, -1.0));

    assert_eq!(sprite_indices(&mut app), vec![3, 5, 4, 0, 2, 1]);
}

#[test]
fn sprite_triangle_order_stays_stable_when_camera_pitches() {
    let world = sprite_test_world(pitched_card_triangles(), vec![0, 1, 2, 3, 4, 5]);
    let mut app = sorted_app(RenderSceneData::from_world(&world));

    set_sprite_forward(&mut app, pitched_forward(-19.5));

    let first = sprite_indices(&mut app);

    set_sprite_forward(&mut app, pitched_forward(-21.7));

    let second = sprite_indices(&mut app);

    assert_eq!(first, vec![0, 2, 1, 3, 5, 4]);
    assert_eq!(second, first);
}

fn sprite_test_world(vertices: Vec<ModelVertex>, indices: Vec<u32>) -> igix_world::WorldScene {
    let mut world = fixture::synthetic_scene();

    world.models[0].sections.truncate(1);
    world.models[0].sections[0].draw_state = MaterialDrawState::model_sprite();
    world.models[0].sections[0].vertices = vertices;
    world.models[0].sections[0].indices = indices;
    world.placements.truncate(1);
    world.placements[0].transform.translation = igix_core::RenderPosition {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    world.placements[0].transform.rotation = SceneRotation::identity();

    world
}

fn sorted_app(scene: RenderSceneData) -> App {
    let mut app = headless_app(scene);

    app.add_systems(Update, update_sprite_runtime);
    set_sprite_forward(&mut app, Vec3::new(0.0, 0.0, 1.0));

    app
}

fn set_sprite_forward(app: &mut App, forward: Vec3) {
    let mut tracking = app.world_mut().resource_mut::<CameraTracking>();
    tracking.snapshot.position = Vec3::ZERO;
    tracking.snapshot.forward = forward;
    app.update();
}

fn pitched_forward(pitch_degrees: f32) -> Vec3 {
    let pitch = pitch_degrees.to_radians();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();

    Vec3::new(0.0, sin_pitch, cos_pitch)
}

fn pitched_card_triangles() -> Vec<ModelVertex> {
    model_vertices([
        (0.0, 11.0, 4.3),
        (1.0, 13.0, 4.3),
        (-1.0, 12.0, 4.3),
        (0.0, 5.0, 2.0),
        (1.0, 7.0, 2.0),
        (-1.0, 6.0, 2.0),
    ])
}

fn sprite_indices(app: &mut App) -> Vec<u32> {
    let mut query = app
        .world_mut()
        .query_filtered::<(&Mesh3d, &ObjectCullBound), ()>();
    let handle = query
        .iter(app.world())
        .next()
        .map(|(mesh, _)| mesh.0.clone())
        .expect("sprite batch entity");
    let mesh = app
        .world()
        .resource::<Assets<Mesh>>()
        .get(&handle)
        .expect("sprite mesh asset");

    match mesh.indices() {
        Some(Indices::U32(indices)) => indices.clone(),
        _ => panic!("sprite index buffer expected"),
    }
}

fn two_depth_triangles() -> Vec<ModelVertex> {
    model_vertices([
        (0.0, 0.0, 4.0),
        (1.0, 0.0, 4.0),
        (0.0, 1.0, 4.0),
        (0.0, 0.0, 2.0),
        (1.0, 0.0, 2.0),
        (0.0, 1.0, 2.0),
    ])
}

fn model_vertices(points: [(f32, f32, f32); 6]) -> Vec<ModelVertex> {
    points
        .into_iter()
        .map(|(x, y, z)| ModelVertex {
            position: igix_core::RenderPosition { x, y, z },
            normal: SceneNormal {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            uv: TextureCoordinate { u: 0.0, v: 0.0 },
            secondary_uv: None,
            colour: Rgba8 {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 255,
            },
        })
        .collect()
}
