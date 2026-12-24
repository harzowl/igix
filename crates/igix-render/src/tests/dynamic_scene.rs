//! Opt-in runtime update checks for dynamic render entities.

use std::time::Duration;

use bevy::mesh::{MeshVertexAttribute, VertexAttributeValues};
use bevy::prelude::{App, Assets, Entity, Mesh3d, Time, Transform, Update, Visibility, With};
use igix_assets::DataRoot;
use igix_core::MissionPath;
use igix_test_support::corpus_root;

use super::spawn::headless_app;
use crate::camera::CameraSnapshot;
use crate::dynamic::{
    CharacterAnimationSelection, DynamicSectionLink, MuzzleFlashBatch, bevy_transform,
    update_dynamic_scene,
};
use crate::scene::RenderSceneData;
use crate::systems::{ObjectCullBound, ViewModelBatchLink, ViewModelWeapon};
use crate::task_override::DynamicTaskOverrides;

fn mesh_for(app: &App, entity: Entity) -> Option<&bevy::mesh::Mesh> {
    let mesh_handle = app.world().get::<Mesh3d>(entity)?;

    app.world()
        .resource::<Assets<bevy::mesh::Mesh>>()
        .get(&mesh_handle.0)
}

fn mesh_vectors(app: &App, entity: Entity, attribute: MeshVertexAttribute) -> Vec<[f32; 3]> {
    match mesh_for(app, entity).and_then(|mesh| mesh.attribute(attribute)) {
        Some(VertexAttributeValues::Float32x3(points)) => points.clone(),
        _ => Vec::new(),
    }
}

fn mesh_positions(app: &App, entity: Entity) -> Vec<[f32; 3]> {
    mesh_vectors(app, entity, bevy::mesh::Mesh::ATTRIBUTE_POSITION)
}

fn mesh_normals(app: &App, entity: Entity) -> Vec<[f32; 4]> {
    match mesh_for(app, entity).and_then(|mesh| mesh.attribute(bevy::mesh::Mesh::ATTRIBUTE_TANGENT))
    {
        Some(VertexAttributeValues::Float32x4(normals)) => normals.clone(),
        _ => Vec::new(),
    }
}

fn dynamic_links(app: &mut App) -> Vec<(Entity, usize)> {
    let mut query = app.world_mut().query::<(Entity, &DynamicSectionLink)>();

    query
        .iter(app.world())
        .map(|(entity, link)| (entity, link.position.placement_index))
        .collect()
}

/// Collects initial transform snapshots for all train batch entities.
fn train_transforms(
    app: &App,
    links: &[(Entity, usize)],
    world: &igix_world::WorldScene,
) -> Vec<(Entity, Transform)> {
    links
        .iter()
        .filter(|(_, index)| {
            world.geometry.placements[*index].kind == igix_world::PlacementKind::Train
        })
        .filter_map(|(entity, _)| {
            app.world()
                .get::<Transform>(*entity)
                .map(|transform| (*entity, *transform))
        })
        .collect()
}

/// Asserts one dynamic character carries its mission task selection link.
fn assert_character_selection(
    app: &App,
    world: &igix_world::WorldScene,
    links: &[(Entity, usize)],
    character: Entity,
) {
    let placement_index = links
        .iter()
        .find(|(entity, _)| *entity == character)
        .expect("character link")
        .1;
    let selection = app
        .world()
        .get::<CharacterAnimationSelection>(character)
        .expect("dynamic character animation selection");

    assert_eq!(
        selection.raw_task_index,
        world.geometry.placements[placement_index].raw_task_index
    );
}

fn scene_transform(x: f32, y: f32, z: f32) -> igix_world::SceneTransform {
    igix_world::SceneTransform {
        translation: igix_core::RenderPosition { x, y, z },
        rotation: igix_world::SceneRotation::identity(),
    }
}

fn culling_camera() -> CameraSnapshot {
    CameraSnapshot {
        position: bevy::prelude::Vec3::ZERO,
        forward: bevy::prelude::Vec3::NEG_Z,
        right: bevy::prelude::Vec3::X,
        up: bevy::prelude::Vec3::Y,
        aspect: 16.0 / 9.0,
        tan_half_fov_y: 0.75,
    }
}

#[test]
fn runtime_task_override_transform_drives_culling_bound() {
    let bound = ObjectCullBound {
        center: bevy::prelude::Vec3::new(0.0, 0.0, -10.0),
        radius: 1.0,
    };
    let camera = culling_camera();
    let authored = scene_transform(0.0, 0.0, 0.0);
    let mut overrides = DynamicTaskOverrides::default();

    assert!(
        bound
            .using_runtime_transform(7, authored, &overrides)
            .is_visible(&camera)
    );

    overrides.replace(vec![
        igix_world::DynamicPlacementUpdate::new(7, scene_transform(100.0, 0.0, 0.0)).build(),
    ]);

    assert!(
        !bound
            .using_runtime_transform(7, authored, &overrides)
            .is_visible(&camera)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_updates_character_vertices_and_applies_published_train_pose() {
    let (world, mut app) = level1_dynamic_app();
    let links = dynamic_links(&mut app);
    let (character, placement_index) = links
        .iter()
        .find(|(_, index)| {
            matches!(
                world.geometry.placements[*index].kind,
                igix_world::PlacementKind::HumanSoldier
            )
        })
        .map(|(entity, index)| (*entity, *index))
        .expect("dynamic character entity");
    let trains = train_transforms(&app, &links, &world);
    assert_character_selection(&app, &world, &links, character);

    pin_camera_to_placement(&mut app, &world, placement_index);

    let before_positions = mesh_positions(&app, character);
    let before_normals = mesh_normals(&app, character);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(2.0));
    app.update();

    assert_dynamic_scene_advanced(
        &app,
        character,
        before_positions,
        before_normals,
        &trains,
        links.len(),
    );
    assert_published_train_pose_applied(&mut app, &world, &links);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_scene_applies_rotor_replica_transforms() {
    let (world, mut app) = level1_dynamic_app();
    let rotor_index = world
        .geometry
        .placements
        .iter()
        .position(|placement| placement.raw_task_index == 829 && placement.model_name == "711_02_1")
        .expect("main blade placement");
    let primary = igix_world::SceneTransform {
        translation: igix_core::RenderPosition {
            x: 10.0,
            y: 2.0,
            z: -3.0,
        },
        rotation: igix_world::SceneRotation::around_up(15.0),
    };
    let replica = igix_world::SceneTransform {
        translation: primary.translation,
        rotation: igix_world::SceneRotation::around_up(45.0),
    };
    let published = igix_world::DynamicPlacementUpdate::new(rotor_index, primary)
        .replicas(vec![replica])
        .build();

    publish_runtime_updates(&mut app, vec![published]);

    let primary_entity = rotor_entity(&mut app, rotor_index, 0);
    let replica_entity = rotor_entity(&mut app, rotor_index, 1);

    assert_eq!(
        *app.world()
            .get::<Transform>(primary_entity)
            .expect("primary transform"),
        bevy_transform(primary)
    );
    assert_eq!(
        *app.world()
            .get::<Transform>(replica_entity)
            .expect("replica transform"),
        bevy_transform(replica)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn dynamic_enemy_weapon_muzzle_flash_follows_character_selection() {
    let (world, mut app) = level1_dynamic_app();
    let (flash_entity, placement_index, raw_task_index) = {
        let mut query = app.world_mut().query_filtered::<(
            Entity,
            &DynamicSectionLink,
            &CharacterAnimationSelection,
            &Visibility,
        ), With<MuzzleFlashBatch>>();
        let (entity, link, selection, visibility) = query
            .iter(app.world())
            .next()
            .expect("loaded enemy weapon muzzle flash batch");

        assert_eq!(*visibility, Visibility::Hidden);

        (
            entity,
            link.position.placement_index,
            selection.raw_task_index,
        )
    };

    pin_camera_to_placement(&mut app, &world, placement_index);

    {
        let world_mut = app.world_mut();
        let mut selections = world_mut.query::<&mut CharacterAnimationSelection>();

        for mut selection in selections.iter_mut(world_mut) {
            if selection.raw_task_index == raw_task_index {
                selection.muzzle_flash_visible = true;
            }
        }
    }

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(1.0 / 30.0));
    app.update();

    assert_eq!(
        *app.world()
            .get::<Visibility>(flash_entity)
            .expect("flash visibility"),
        Visibility::Visible
    );
}

/// Publishes runtime updates and advances one render frame.
fn publish_runtime_updates(app: &mut App, updates: Vec<igix_world::DynamicPlacementUpdate>) {
    app.world_mut()
        .resource_mut::<DynamicTaskOverrides>()
        .replace(updates);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(1.0 / 30.0));
    app.update();
}

/// Finds one spawned dynamic entity for a placement and copy index.
fn rotor_entity(app: &mut App, placement_index: usize, copy_index: usize) -> Entity {
    let mut query = app.world_mut().query::<(Entity, &DynamicSectionLink)>();

    query
        .iter(app.world())
        .find_map(|(entity, link)| {
            (link.position.placement_index == placement_index && link.copy_index == copy_index)
                .then_some(entity)
        })
        .expect("dynamic copy entity")
}

/// Loads one retail level 1 static world for render runtime tests.
fn level1_world() -> igix_world::WorldScene {
    let root = DataRoot::open(corpus_root()).expect("retail data root opens");
    let mission = MissionPath::parse("location0/level1").expect("mission path parses");

    igix_world::WorldScene::builder()
        .root(&root)
        .mission(&mission)
        .build()
        .expect("level1 world loads")
}

/// Builds a headless render app with a mutable time resource for one world.
fn render_app_for_world(world: &igix_world::WorldScene) -> App {
    let scene = RenderSceneData::from_world(world);
    let mut app = headless_app(scene);

    app.init_resource::<Time>();

    app
}

/// Loads the level 1 render scene with the dynamic update system installed.
fn level1_dynamic_app() -> (igix_world::WorldScene, App) {
    let world = level1_world();
    let mut app = render_app_for_world(&world);

    app.add_systems(Update, update_dynamic_scene);
    app.update();

    (world, app)
}

/// Loads the level 1 render scene with a mutable time resource.
fn level1_render_app() -> App {
    let world = level1_world();

    render_app_for_world(&world)
}

/// Publishes one runtime train pose and asserts the renderer applies it unchanged.
fn assert_published_train_pose_applied(
    app: &mut App,
    world: &igix_world::WorldScene,
    links: &[(Entity, usize)],
) {
    let (entity, placement_index) = links
        .iter()
        .find(|(_, index)| {
            world.geometry.placements[*index].kind == igix_world::PlacementKind::Train
        })
        .map(|(entity, index)| (*entity, *index))
        .expect("train placement");
    let mut transform = world.geometry.placements[placement_index].transform;
    transform.translation.x += 17.0;

    let published = igix_world::DynamicPlacementUpdate::new(placement_index, transform).build();

    publish_runtime_updates(app, vec![published]);

    let actual = app
        .world()
        .get::<Transform>(entity)
        .expect("train entity transform");

    assert_eq!(*actual, bevy_transform(transform));
}

/// Asserts skinned vertices advanced while train transforms await runtime poses.
fn assert_dynamic_scene_advanced(
    app: &App,
    character: Entity,
    before_positions: Vec<[f32; 3]>,
    before_normals: Vec<[f32; 4]>,
    trains: &[(Entity, Transform)],
    links_len: usize,
) {
    let after_positions = mesh_positions(app, character);
    let after_normals = mesh_normals(app, character);
    let moved_trains = trains
        .iter()
        .filter(|(entity, before)| {
            app.world()
                .get::<Transform>(*entity)
                .is_some_and(|after| after.translation != before.translation)
        })
        .count();

    assert!(links_len > 50);
    assert!(!before_positions.is_empty());
    assert!(!before_normals.is_empty());
    assert_ne!(before_positions, after_positions);
    assert_ne!(before_normals, after_normals);
    assert_eq!(before_normals.len(), after_normals.len());
    assert_eq!(
        moved_trains, 0,
        "renderer must not integrate train motion without published runtime poses"
    );
}

/// Places the test camera at one dynamic placement so culling keeps it posed.
fn pin_camera_to_placement(app: &mut App, world: &igix_world::WorldScene, placement_index: usize) {
    let position = world.geometry.placements[placement_index]
        .transform
        .translation;

    app.world_mut()
        .resource_mut::<crate::systems::CameraTracking>()
        .snapshot
        .position = bevy::math::Vec3::new(position.x, position.y, position.z);
}

/// One loaded view-model clip selection used by the renderer runtime test.
struct ViewModelClipRequest {
    /// Active weapon variant id.
    weapon_id: i32,

    /// Non-cyclic loaded clip id switched by the test.
    clip_id: i32,
}

/// Returns the planned view-model variants from the render scene.
fn view_model_variants(app: &App) -> &[crate::scene::data::ViewModelVariantPlan] {
    &app.world()
        .resource::<RenderSceneData>()
        .plan
        .view_model
        .variants
}

/// Finds one loaded non-cyclic action clip for a view-model variant.
fn view_model_action_request(app: &App) -> ViewModelClipRequest {
    view_model_variants(app)
        .iter()
        .find_map(|variant| {
            let source = &variant.source;
            let stand = source.stand_clip();
            let clip_id = source
                .loaded_clip_ids()
                .into_iter()
                .find(|clip| *clip != stand && !source.clip_cyclic(*clip))?;

            Some(ViewModelClipRequest {
                weapon_id: variant.weapon_id,
                clip_id,
            })
        })
        .expect("view-model weapon with a non-cyclic action clip")
}

/// Finds one loaded non-cyclic clip carrying authored animation trigger events.
fn view_model_event_clip(app: &App) -> (i32, i32, f32, Vec<i32>) {
    view_model_variants(app)
        .iter()
        .find_map(|variant| {
            let source = &variant.source;

            source.loaded_clip_ids().into_iter().find_map(|clip| {
                if source.clip_cyclic(clip) {
                    return None;
                }

                let duration = source.clip_duration(clip)?;
                let triggers = source.clip_event_triggers_between(clip, -1.0, duration);

                (!triggers.is_empty()).then_some((variant.weapon_id, clip, duration, triggers))
            })
        })
        .expect("view-model clip with authored animation triggers")
}

/// Finds one spawned batch entity belonging to the supplied weapon id and predicate.
fn view_model_batch_entity(
    app: &mut App,
    weapon_id: i32,
    matches: impl Fn(&ViewModelBatchLink) -> bool,
) -> Entity {
    let mut batches = app.world_mut().query::<(Entity, &ViewModelBatchLink)>();

    batches
        .iter(app.world())
        .find_map(|(entity, link)| (link.weapon_id == weapon_id && matches(link)).then_some(entity))
        .expect("view-model batch entity")
}

/// Advances the mutable time resource and runs one view-model animation frame.
fn advance_view_model(app: &mut App, duration: Duration) {
    app.world_mut().resource_mut::<Time>().advance_by(duration);
    app.update();
}

/// Finds a weapon variant with a cyclic moving clip and optional non-cyclic stand.
fn view_model_movement_request(app: &App, require_non_cyclic_stand: bool) -> (i32, i32, i32) {
    view_model_variants(app)
        .iter()
        .find_map(|variant| {
            let source = &variant.source;
            let stand = source.stand_clip();

            if require_non_cyclic_stand && source.clip_cyclic(stand) {
                return None;
            }

            let moving = source
                .loaded_clip_ids()
                .into_iter()
                .find(|clip| *clip != stand && source.clip_cyclic(*clip))?;

            Some((variant.weapon_id, stand, moving))
        })
        .expect("variant with cyclic movement clip")
}

/// Finds one variant dynamic clip that changes a weapon-part pose over time.
fn view_model_part_action_request(app: &App) -> (i32, i32, f32) {
    view_model_variants(app)
        .iter()
        .find_map(|variant| {
            let source = &variant.source;

            if source.parts.is_empty() {
                return None;
            }

            let stand = source.stand_clip();

            source.loaded_clip_ids().into_iter().find_map(|clip| {
                if clip == stand || source.clip_cyclic(clip) {
                    return None;
                }

                let duration = source.clip_duration(clip)?;
                let start = source.pose(clip, 0.0)?;
                let later = source.pose(clip, duration * 0.33)?;

                (start.parts != later.parts).then_some((variant.weapon_id, clip, duration))
            })
        })
        .expect("view-model action clip changing dynamic weapon parts")
}

/// Applies one mutation to every spawned view-model entity of a weapon id.
fn update_view_model_weapon(
    app: &mut App,
    weapon_id: i32,
    mut update: impl FnMut(&mut ViewModelWeapon),
) {
    let world = app.world_mut();
    let mut weapons = world.query::<&mut ViewModelWeapon>();

    for mut weapon in weapons.iter_mut(world) {
        if weapon.weapon_id == weapon_id {
            update(&mut weapon);
        }
    }
}

/// Requests one clip id on every spawned batch of the supplied weapon.
fn request_view_model_clip_with_loop(
    app: &mut App,
    weapon_id: i32,
    clip_id: i32,
    clip_loops: bool,
    clip_serial: u64,
) {
    update_view_model_weapon(app, weapon_id, |weapon| {
        weapon.clip_id = Some(clip_id);
        weapon.clip_loops = clip_loops;
        weapon.clip_serial = clip_serial;
    });
}

/// Builds a level1 render app with the runtime view-model animation system.
fn view_model_test_app() -> App {
    let mut app = level1_render_app();

    app.add_systems(Update, crate::systems::update_view_model_animation);
    app.update();

    app
}

/// Activates the target weapon, requests one clip and advances one frame.
fn activate_view_model_clip(
    app: &mut App,
    weapon_id: i32,
    clip_id: i32,
    clip_loops: bool,
    advance: Option<Duration>,
) {
    update_view_model_weapon(app, weapon_id, |weapon| {
        weapon.active = true;
    });
    request_view_model_clip_with_loop(app, weapon_id, clip_id, clip_loops, 0);

    if let Some(duration) = advance {
        app.world_mut().resource_mut::<Time>().advance_by(duration);
    }

    app.update();
}

/// Asserts one spawned view-model batch mesh changed from its saved snapshot.
fn assert_view_model_mesh_changed(app: &App, entity: Entity, before: &[[f32; 3]]) {
    let after = mesh_positions(app, entity);

    assert!(!before.is_empty());
    assert_eq!(before.len(), after.len());
    assert_ne!(before, after);
}

/// Asserts requesting a clip changes the spawned variant's sampled mesh.
fn assert_view_model_clip_changes_pose(
    app: &mut App,
    weapon_id: i32,
    clip_id: i32,
    clip_loops: bool,
    advance: Option<Duration>,
) {
    let entity = view_model_batch_entity(app, weapon_id, |_| true);
    let before = mesh_positions(app, entity);

    activate_view_model_clip(app, weapon_id, clip_id, clip_loops, advance);
    assert_view_model_mesh_changed(app, entity, &before);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_animation_samples_loaded_clip_on_requested_weapon() {
    let mut app = view_model_test_app();
    let request = view_model_action_request(&app);

    assert_view_model_clip_changes_pose(
        &mut app,
        request.weapon_id,
        request.clip_id,
        false,
        Some(Duration::from_secs_f32(0.3)),
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_fire_serial_restarts_same_clip_at_keyframe_zero() {
    let mut app = view_model_test_app();
    let request = view_model_action_request(&app);
    let entity = view_model_batch_entity(&mut app, request.weapon_id, |_| true);

    request_view_model_clip_with_loop(&mut app, request.weapon_id, request.clip_id, false, 1);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::ZERO);
    app.update();

    let start = mesh_positions(&app, entity);

    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_secs_f32(0.15));
    app.update();

    let later = mesh_positions(&app, entity);

    assert_ne!(start, later);

    request_view_model_clip_with_loop(&mut app, request.weapon_id, request.clip_id, false, 2);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::ZERO);
    app.update();

    let restarted = mesh_positions(&app, entity);

    assert_eq!(start, restarted);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_movement_clip_crossfades_from_non_cyclic_stand() {
    let mut app = view_model_test_app();
    let (weapon_id, _stand, moving_clip) = view_model_movement_request(&app, true);

    assert_view_model_clip_changes_pose(
        &mut app,
        weapon_id,
        moving_clip,
        true,
        Some(Duration::from_secs_f32(1.0 / 30.0)),
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_clip_playback_updates_dynamic_weapon_parts() {
    let mut app = view_model_test_app();
    let (weapon_id, clip_id, duration) = view_model_part_action_request(&app);
    let entity = view_model_batch_entity(&mut app, weapon_id, |link| {
        matches!(
            link.part,
            crate::scene::data::ViewModelBatchPart::WeaponPart { .. }
        )
    });
    let before = mesh_positions(&app, entity);

    activate_view_model_clip(
        &mut app,
        weapon_id,
        clip_id,
        false,
        Some(Duration::from_secs_f32(duration * 0.33)),
    );
    assert_view_model_mesh_changed(&app, entity, &before);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_clip_playback_emits_authored_animation_triggers() {
    let mut app = view_model_test_app();
    let _ = app
        .world_mut()
        .resource_mut::<crate::systems::ViewModelAnimationEvents>()
        .drain_triggers();
    let (weapon_id, clip_id, duration, expected) = view_model_event_clip(&app);

    activate_view_model_clip(
        &mut app,
        weapon_id,
        clip_id,
        false,
        Some(Duration::from_secs_f32(duration)),
    );

    let emitted = app
        .world_mut()
        .resource_mut::<crate::systems::ViewModelAnimationEvents>()
        .drain_triggers();

    assert_eq!(emitted, expected);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_movement_stop_crossfades_to_stand_over_six_ticks() {
    let mut app = view_model_test_app();
    let mut reference = view_model_test_app();
    let tick = Duration::from_secs_f32(1.0 / 30.0);
    let (weapon_id, stand_clip, moving_clip) = view_model_movement_request(&app, false);

    activate_view_model_clip(
        &mut app,
        weapon_id,
        moving_clip,
        true,
        Some(Duration::from_secs_f32(0.4)),
    );

    let entity = view_model_batch_entity(&mut app, weapon_id, |_| true);
    let moving_before = mesh_positions(&app, entity);

    request_view_model_clip_with_loop(&mut app, weapon_id, stand_clip, true, 0);
    advance_view_model(&mut app, Duration::ZERO);
    advance_view_model(&mut app, tick);

    let blended_once = mesh_positions(&app, entity);
    assert_ne!(blended_once, moving_before);

    activate_view_model_clip(&mut reference, weapon_id, stand_clip, true, Some(tick));

    let reference_entity = view_model_batch_entity(&mut reference, weapon_id, |_| true);
    let stand_once = mesh_positions(&reference, reference_entity);
    assert_ne!(blended_once, stand_once);

    for _ in 0..5 {
        advance_view_model(&mut app, tick);
        advance_view_model(&mut reference, tick);
    }

    let blended_done = mesh_positions(&app, entity);
    let stand_done = mesh_positions(&reference, reference_entity);
    assert_eq!(blended_done, stand_done);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_fire_serial_advances_to_next_one_shot_action_clip() {
    let mut app = view_model_test_app();
    let (weapon_id, first_clip, second_clip) = view_model_variants(&app)
        .iter()
        .find_map(|variant| {
            let source = &variant.source;
            let stand = source.stand_clip();
            let clips: Vec<i32> = source
                .loaded_clip_ids()
                .into_iter()
                .filter(|clip| *clip != stand && !source.clip_cyclic(*clip))
                .collect();

            (clips.len() >= 2).then_some((variant.weapon_id, clips[0], clips[1]))
        })
        .expect("view-model weapon with two non-cyclic action clips");

    activate_view_model_clip(
        &mut app,
        weapon_id,
        first_clip,
        false,
        Some(Duration::from_secs_f32(0.05)),
    );

    let entity = view_model_batch_entity(&mut app, weapon_id, |_| true);
    let first_pose = mesh_positions(&app, entity);

    request_view_model_clip_with_loop(&mut app, weapon_id, second_clip, false, 1);
    advance_view_model(&mut app, Duration::ZERO);

    let mut reference = view_model_test_app();

    activate_view_model_clip(&mut reference, weapon_id, second_clip, false, None);

    let reference_entity = view_model_batch_entity(&mut reference, weapon_id, |_| true);

    assert_ne!(mesh_positions(&app, entity), first_pose);
    assert_eq!(
        mesh_positions(&app, entity),
        mesh_positions(&reference, reference_entity)
    );
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_fire_serial_does_not_interrupt_unfinished_action_clip() {
    let mut app = view_model_test_app();
    let request = view_model_action_request(&app);
    let duration = view_model_variants(&app)
        .iter()
        .find(|variant| variant.weapon_id == request.weapon_id)
        .and_then(|variant| variant.source.clip_duration(request.clip_id))
        .expect("action clip duration");
    let stand_clip = view_model_variants(&app)
        .iter()
        .find(|variant| variant.weapon_id == request.weapon_id)
        .expect("variant")
        .source
        .stand_clip();

    activate_view_model_clip(
        &mut app,
        request.weapon_id,
        request.clip_id,
        false,
        Some(Duration::from_secs_f32(0.05)),
    );

    let entity = view_model_batch_entity(&mut app, request.weapon_id, |_| true);
    let action_pose = mesh_positions(&app, entity);

    request_view_model_clip_with_loop(&mut app, request.weapon_id, stand_clip, true, 1);
    advance_view_model(&mut app, Duration::ZERO);
    assert_eq!(mesh_positions(&app, entity), action_pose);

    advance_view_model(&mut app, Duration::from_secs_f32(duration));
    advance_view_model(&mut app, Duration::ZERO);
    assert_ne!(mesh_positions(&app, entity), action_pose);
}

#[test]
#[ignore = "requires IGIX_CORPUS_DIR"]
fn view_model_holster_rotation_rotates_active_weapon_mesh() {
    let mut app = view_model_test_app();
    let variant = view_model_variants(&app)
        .first()
        .expect("loaded view-model variant");
    let weapon_id = variant.weapon_id;
    let stand_clip = variant.source.stand_clip();

    activate_view_model_clip(&mut app, weapon_id, stand_clip, true, None);

    let entity = view_model_batch_entity(&mut app, weapon_id, |_| true);
    let before = mesh_positions(&app, entity);

    update_view_model_weapon(&mut app, weapon_id, |weapon| {
        weapon.aim_x_radians = -0.610_865_24;
        weapon.aim_z_radians = -0.349_065_87;
    });
    advance_view_model(&mut app, Duration::ZERO);

    assert_ne!(mesh_positions(&app, entity), before);
}
