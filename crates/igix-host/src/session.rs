//! Prepared viewer session that owns loading outputs until host launch.

use bevy::app::{App, AppExit, PluginGroup};
use bevy::audio::AddAudioSource;
use bevy::prelude::DefaultPlugins;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::window::WindowPlugin;
use std::collections::BTreeMap;
use std::sync::Arc;

use igix_core::{DiagnosticStage, MissionPath, RenderPosition};
use igix_gameplay::definitions::{GameplayDefinitions, WeaponFireClipDurations};
use igix_gameplay::player::{
    CollisionTriangle, CollisionWorld, FenceHazard, SurfaceHit, TerrainCollisionSource, WorldVector,
};
use igix_gameplay::systems::{
    BreakableKind as GameplayBreakableKind, BreakableObject as GameplayBreakableObject,
    ModelEffectBasis,
};
use igix_gameplay::{GameplayAudioSettings, GameplaySession};
use igix_render::{RenderSceneData, StaticRenderPlugin};
use igix_settings::Settings;
use igix_world::{
    BreakableKind as WorldBreakableKind, SceneDirection, TerrainCollider, WorldScene,
};

use crate::camera::FreeFlyCamera;
use crate::error::HostError;
use crate::gameplay::ViewerGameplay;
use crate::hud::HudModel;
use crate::input_map::PlayerInputBindings;
use crate::runtime::{ViewerPlugin, ViewerState};
use crate::window::{WindowConfig, captured_cursor_options};

/// Validated settings, loaded scene and runtime state ready to open a window.
///
/// Preparing a session performs all validation and CPU setup before any Bevy
/// window exists. Calling [`ViewerSession::launch`] then opens the configured
/// resizable window and displays the already-loaded world and HUD.
#[derive(Debug)]
pub struct ViewerSession {
    /// Mutable camera, input, timing and HUD runtime state.
    state: ViewerState,

    /// Prebuilt renderer resource consumed by `StaticRenderPlugin` startup.
    render_scene: RenderSceneData,

    /// Window title, size and VSync defaults from settings.
    window_config: WindowConfig,

    /// Optional integrated gameplay session resource.
    gameplay: Option<ViewerGameplay>,
}

#[bon::bon]
impl ViewerSession {
    /// Validates settings and builds all runtime state before window startup.
    ///
    /// Settings and mission validation run before any camera, HUD or window
    /// object is constructed. Render scene planning has already completed in
    /// the caller, so the returned session is ready for [`Self::launch`].
    /// Omit `gameplay` for a static viewer session.
    #[builder(start_fn = builder, finish_fn = build)]
    pub fn prepare(
        settings: Settings,
        world: &WorldScene,
        render_scene: RenderSceneData,
        gameplay: Option<GameplaySession>,
    ) -> Result<Self, HostError> {
        validate_settings(&settings)?;

        let mission = MissionPath::parse(&settings.viewer.mission)
            .map_err(|error| HostError::settings("viewer.mission", error.to_string()))?;
        let window_config = WindowConfig::from_settings(&settings, mission.as_str());
        let camera = FreeFlyCamera::new(
            world.geometry.spawn.render_position,
            world.geometry.spawn.camera_yaw,
            world.geometry.spawn.camera_pitch,
            &settings.controls,
        );
        let hud = HudModel::new(
            mission.as_str(),
            &world.presentation.stats,
            &render_scene.stats(),
        );
        let input_bindings = PlayerInputBindings::from_config_and_profile(
            &settings.inputs,
            &settings.actions,
            gameplay.as_ref().map(GameplaySession::active_profile),
        )?;
        let state = ViewerState::new(
            camera,
            settings.hud.visible,
            hud,
            input_bindings,
            settings.display.gamma,
        );

        let glass_material = gameplay.as_ref().and_then(|session| {
            session
                .definitions()
                .material_by_name("Glass")
                .and_then(|material| i16::try_from(material.index).ok())
        });
        let mut collision = world_collision(world, glass_material)?;

        if let Some(session) = gameplay.as_ref() {
            session.configure_camera_collision(&mut collision);
        }

        let fence_hazards = fence_hazards(world)?;
        let vehicles = world.presentation.dynamics.vehicle_runtime();
        let look_sensitivity_degrees = f64::from(settings.controls.mouse_sensitivity).to_degrees();
        let audio = GameplayAudioSettings {
            speech_enabled: settings.audio.speech_enabled,
            speech_volume: settings.audio.speech_volume,
            music_enabled: settings.audio.music_enabled,
            music_volume: settings.audio.music_volume,
            fx_enabled: settings.audio.fx_enabled,
            fx_volume: settings.audio.fx_volume,
        };
        let mut weapon_model_points = std::collections::BTreeMap::new();
        let mut weapon_launch_points = std::collections::BTreeMap::new();
        let model_magic_vertices = world_model_magic_vertices(world);

        for variant in &world.presentation.view_model.variants {
            let world_point = |point: &RenderPosition| {
                WorldVector::new(f64::from(point.x), f64::from(point.y), f64::from(point.z))
            };

            if let Some(point) = variant.weapon.magic_vertices.get(3) {
                weapon_model_points.insert(variant.weapon_id, world_point(point));
            }

            if let Some(point) = variant.weapon.magic_vertices.get(2) {
                weapon_launch_points.insert(variant.weapon_id, world_point(point));
            }
        }

        let actor_collision_bounds = if gameplay.is_some() {
            actor_collision_bounds(world)?
        } else {
            std::collections::BTreeMap::new()
        };
        let breakable_objects = gameplay
            .as_ref()
            .map(|_| gameplay_breakable_objects(world))
            .unwrap_or_default();
        let reload_clip_durations = gameplay
            .as_ref()
            .map(|session| weapon_reload_clip_durations(world, session.definitions()))
            .unwrap_or_default();
        let action_clip_durations = gameplay
            .as_ref()
            .map(|session| weapon_action_clip_durations(world, session.definitions()))
            .unwrap_or_default();
        let gameplay = gameplay
            .map(|mut session| {
                session.set_fence_hazards(fence_hazards);
                session.set_breakable_objects(breakable_objects);
                session.set_weapon_model_points(weapon_model_points);
                session.set_weapon_launch_points(weapon_launch_points);
                session.set_model_magic_vertices(model_magic_vertices);
                session.set_actor_collision_bounds(actor_collision_bounds);
                session.set_weapon_reload_clip_durations(reload_clip_durations);
                session.set_weapon_action_clip_durations(action_clip_durations);
                session.set_audio_settings(audio)?;
                seed_initial_task_rotations(&mut session, world);

                Ok(ViewerGameplay::new(
                    session,
                    collision,
                    vehicles,
                    look_sensitivity_degrees,
                    settings.controls.mouse_invert,
                ))
            })
            .transpose()
            .map_err(|error: igix_gameplay::GameplayError| {
                HostError::settings("audio", error.reason().to_owned())
            })?;

        Ok(Self {
            state,
            render_scene,
            window_config,
            gameplay,
        })
    }

    /// Returns the initial HUD text with spawn camera pose and zero timing.
    #[must_use]
    pub fn initial_hud_text(&self) -> String {
        self.state.hud_text()
    }

    /// Launches the Bevy window and runs the viewer until clean exit.
    pub fn launch(self) -> Result<(), HostError> {
        self.launch_with_audio(true)
    }

    /// Launches the Bevy window with audio output explicitly enabled or muted.
    pub fn launch_with_audio(self, audio_enabled: bool) -> Result<(), HostError> {
        let window = self.window_config.to_bevy_window();
        let mut app = App::new();
        let mut plugins = DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                primary_cursor_options: Some(captured_cursor_options()),
                ..WindowPlugin::default()
            })
            .disable::<bevy::log::LogPlugin>();

        if !audio_enabled {
            plugins = plugins.disable::<bevy::audio::AudioPlugin>();
        }

        app.add_plugins(plugins);
        app.insert_resource(crate::audio::HostAudio::new(audio_enabled));

        if audio_enabled {
            app.add_audio_source::<crate::audio::IgixPcmStream>();
        }

        // Run rendering on its own thread even without Bevy's `multi_threaded`
        // feature, overlapping the render schedule with the next main update
        // without starting task-pool worker threads.
        app.add_plugins(PipelinedRenderingPlugin);
        app.insert_resource(self.render_scene);
        app.insert_resource(self.state);

        if let Some(gameplay) = self.gameplay {
            app.insert_resource(gameplay);
        }

        app.add_plugins((StaticRenderPlugin, ViewerPlugin));

        let exit = app.run();

        match exit {
            AppExit::Success => Ok(()),
            AppExit::Error(code) => Err(HostError::new(
                DiagnosticStage::Viewer,
                "window",
                format!("viewer exited with error code {}", code.get()),
            )),
        }
    }

    /// Returns the window defaults used by this prepared session.
    #[cfg(test)]
    pub(crate) fn window_config(&self) -> &WindowConfig {
        &self.window_config
    }

    /// Returns the mutable host runtime state for mode and HUD checks.
    #[cfg(test)]
    pub(crate) fn state(&self) -> &ViewerState {
        &self.state
    }
}

/// Converts loaded world breakable placements into gameplay destruction descriptors.
fn gameplay_breakable_objects(world: &WorldScene) -> Vec<GameplayBreakableObject> {
    world
        .presentation
        .effect_models
        .breakable_objects
        .iter()
        .filter_map(|object| {
            if world
                .presentation
                .dynamics
                .is_dynamic_placement(object.placement_index)
            {
                return None;
            }

            let placement_tag = u32::try_from(object.placement_index).ok()?;
            let placement = world.geometry.placements.get(object.placement_index)?;
            let transform = placement.transform;
            let basis = ModelEffectBasis {
                right: direction_vector(
                    transform
                        .rotation
                        .rotate_direction(SceneDirection::horizontal(1.0, 0.0)),
                ),
                up: direction_vector(transform.rotation.rotate_direction(SceneDirection::up())),
                back: direction_vector(
                    transform
                        .rotation
                        .rotate_direction(SceneDirection::horizontal(0.0, 1.0)),
                ),
            };
            let kind = match object.kind {
                WorldBreakableKind::Glass => GameplayBreakableKind::Glass,
                WorldBreakableKind::Fence => GameplayBreakableKind::Fence,
            };

            Some(GameplayBreakableObject {
                placement_tag,
                kind,
                source: object.source.clone(),
                position: world_vector(transform.translation),
                basis,
            })
        })
        .collect()
}

/// Converts loaded world actor model bounds into gameplay collision spheres.
pub(crate) fn actor_collision_bounds(
    world: &WorldScene,
) -> Result<
    std::collections::BTreeMap<usize, igix_gameplay::systems::ActorCollisionBounds>,
    HostError,
> {
    let bounds = world.actor_collision_bounds().map_err(|error| {
        HostError::new(
            DiagnosticStage::Scene,
            "actor collision bounds",
            error.to_string(),
        )
    })?;

    Ok(bounds
        .into_iter()
        .map(|bounds| {
            let center_offset = bounds.center_offset;

            (
                bounds.raw_task_index,
                igix_gameplay::systems::ActorCollisionBounds {
                    center_offset: WorldVector::new(
                        f64::from(center_offset.x),
                        f64::from(center_offset.y),
                        f64::from(center_offset.z),
                    ),
                    radius: f64::from(bounds.radius),
                },
            )
        })
        .collect())
}

/// Loaded view-model variant paired with its canonical weapon definition.
struct ViewModelWeapon<'a> {
    /// Active gameplay weapon id.
    weapon_id: i32,

    /// Loaded HumanView variant.
    variant: &'a igix_world::ViewModelVariant,

    /// Loaded weapon definition.
    weapon: &'a igix_gameplay::definitions::WeaponDefinition,
}

/// Pairs loaded view-model variants with their canonical weapon definitions.
fn view_model_weapons<'a>(
    world: &'a WorldScene,
    definitions: &'a GameplayDefinitions,
) -> impl Iterator<Item = ViewModelWeapon<'a>> + 'a {
    world
        .presentation
        .view_model
        .variants
        .iter()
        .filter_map(move |variant| {
            let weapon = definitions
                .weapons
                .iter()
                .find(|weapon| weapon.identity.weapon_id == variant.weapon_id)?;

            Some(ViewModelWeapon {
                weapon_id: variant.weapon_id,
                variant,
                weapon,
            })
        })
}

/// Reads one positive finite HumanView clip duration.
fn positive_clip_duration(variant: &igix_world::ViewModelVariant, clip_id: i32) -> Option<f32> {
    variant
        .clip_duration(clip_id)
        .filter(|duration| duration.is_finite() && *duration > 0.0)
}

/// Resolves loaded HumanView reload-clip durations keyed by weapon id.
pub(crate) fn weapon_reload_clip_durations(
    world: &WorldScene,
    definitions: &GameplayDefinitions,
) -> BTreeMap<i32, f32> {
    view_model_weapons(world, definitions)
        .filter_map(|entry| {
            let duration =
                positive_clip_duration(entry.variant, entry.weapon.animations.core.reload)?;

            Some((entry.weapon_id, duration))
        })
        .collect()
}

/// Resolves loaded HumanView `FireAnim1..3` clip durations keyed by weapon id.
pub(crate) fn weapon_action_clip_durations(
    world: &WorldScene,
    definitions: &GameplayDefinitions,
) -> BTreeMap<i32, WeaponFireClipDurations> {
    view_model_weapons(world, definitions)
        .filter_map(|entry| {
            let fire = &entry.weapon.animations.fire;
            let durations = WeaponFireClipDurations {
                primary: positive_clip_duration(entry.variant, fire.fire_primary).unwrap_or(0.0),
                secondary: positive_clip_duration(entry.variant, fire.fire_secondary)
                    .unwrap_or(0.0),
                tertiary: positive_clip_duration(entry.variant, fire.fire_tertiary).unwrap_or(0.0),
            };
            let loaded =
                durations.primary > 0.0 || durations.secondary > 0.0 || durations.tertiary > 0.0;

            loaded.then_some((entry.weapon_id, durations))
        })
        .collect()
}

/// Collects loaded model magic vertices keyed by model stem.
///
/// Geometry models provide base model `MVTX` points when present. First-person
/// view-model variants supply the unattached base weapon magic vertices for
/// weapon models that are only loaded by the HumanView cycle.
pub fn world_model_magic_vertices(
    world: &WorldScene,
) -> std::collections::BTreeMap<String, Vec<WorldVector>> {
    world
        .model_magic_vertices()
        .into_iter()
        .map(|(model, points)| (model, points.into_iter().map(WorldVector::from).collect()))
        .collect()
}

/// Builds stage collision geometry from model collision meshes and terrain cells.
///
/// When the gameplay material table provides a Glass index, solid glass
/// attachment geometry joins default world collision for bullet and camera
/// queries without joining the player movement layer.
pub(crate) fn world_collision(
    world: &WorldScene,
    glass_material: Option<i16>,
) -> Result<CollisionWorld, HostError> {
    let mut collision = CollisionWorld::new();

    collision.enable_player_layer();
    add_placement_collision(&mut collision, world, glass_material);

    let collider = world
        .geometry
        .terrain_source
        .collision_collider()
        .map_err(|error| {
            HostError::new(
                DiagnosticStage::Scene,
                "terrain collision",
                error.to_string(),
            )
        })?;

    collision.set_terrain(Arc::new(StageTerrainCollision { collider }));

    Ok(collision)
}

/// Resolves placed `Fence` tasks with authored MVTX anchors into shock volumes.
///
/// `OnFenceLevelEventB` reads the first two model bones for the fence length
/// endpoints and checks the player against a 0.6 m thick, 3 m tall slab
/// aligned with the fence model axes. Fences whose model lacks both anchors
/// yield no volume; gameplay fails closed if an active fence has no volume.
pub(crate) fn fence_hazards(world: &WorldScene) -> Result<Vec<FenceHazard>, HostError> {
    let mut hazards = Vec::new();

    for placement in world
        .geometry
        .placements
        .iter()
        .filter(|placement| placement.kind == igix_world::PlacementKind::Fence)
    {
        if let Some(hazard) = fence_hazard(world, placement)? {
            hazards.push(hazard);
        }
    }

    Ok(hazards)
}

/// Resolves one placed fence model into its recovered shock volume.
fn fence_hazard(
    world: &WorldScene,
    placement: &igix_world::ModelPlacement,
) -> Result<Option<FenceHazard>, HostError> {
    let Some(anchors) = fence_anchor_extents(world, placement)? else {
        return Ok(None);
    };

    let rotation = placement.transform.rotation;
    let length = rotation.rotate_direction(SceneDirection::horizontal(1.0, 0.0));
    let lateral = rotation.rotate_direction(SceneDirection {
        x: 0.0,
        y: 0.0,
        z: -1.0,
    });
    let up = rotation.rotate_direction(SceneDirection::up());
    let origin = placement.transform.translation;

    Ok(Some(FenceHazard {
        raw_task_index: placement.raw_task_index,
        origin: WorldVector::new(
            f64::from(origin.x),
            f64::from(origin.y),
            f64::from(origin.z),
        ),
        length_min_metres: anchors.first_x.min(anchors.second_x),
        length_max_metres: anchors.first_x.max(anchors.second_x),
        length_axis: WorldVector::new(
            f64::from(length.x),
            f64::from(length.y),
            f64::from(length.z),
        ),
        lateral_axis: WorldVector::new(
            f64::from(lateral.x),
            f64::from(lateral.y),
            f64::from(lateral.z),
        ),
        up_axis: WorldVector::new(f64::from(up.x), f64::from(up.y), f64::from(up.z)),
    }))
}

/// Reads the two model-local MVTX fence endpoint X positions in metres.
fn fence_anchor_extents(
    world: &WorldScene,
    placement: &igix_world::ModelPlacement,
) -> Result<Option<FenceAnchorExtents>, HostError> {
    let mesh = world
        .geometry
        .models
        .get(placement.mesh_index)
        .ok_or_else(|| {
            HostError::new(
                DiagnosticStage::Scene,
                "fence geometry",
                format!(
                    "fence placement {} references missing model mesh {}",
                    placement.raw_task_index, placement.mesh_index
                ),
            )
        })?;
    let (Some(first), Some(second)) = (mesh.magic_vertices.first(), mesh.magic_vertices.get(1))
    else {
        return Ok(None);
    };

    Ok(Some(FenceAnchorExtents {
        first_x: f64::from(first.x),
        second_x: f64::from(second.x),
    }))
}

/// Model-local X positions of the two MVTX fence endpoint anchors.
struct FenceAnchorExtents {
    /// First anchor X position in metres.
    first_x: f64,

    /// Second anchor X position in metres.
    second_x: f64,
}

/// Reports whether one placement kind is excluded from world collision assembly.
fn placement_excluded_from_collision(kind: igix_world::PlacementKind) -> bool {
    matches!(
        kind,
        igix_world::PlacementKind::EnemyWeapon
            | igix_world::PlacementKind::GunPickup
            | igix_world::PlacementKind::AmmoPickup
            | igix_world::PlacementKind::Car
            | igix_world::PlacementKind::Heli
            | igix_world::PlacementKind::Plane
            | igix_world::PlacementKind::Train
    )
}

/// Resolves one non-dynamic placement's breakable family.
fn placement_breakable_kind(
    world: &WorldScene,
    placement_index: usize,
    dynamic: bool,
) -> Option<WorldBreakableKind> {
    if dynamic {
        return None;
    }

    world
        .presentation
        .effect_models
        .breakable_objects
        .iter()
        .find(|object| object.placement_index == placement_index)
        .map(|object| object.kind)
}

/// Resolves whether one placement contributes collidable glass geometry.
fn placement_glass_collision(
    world: &WorldScene,
    placement: &igix_world::ModelPlacement,
    dynamic: bool,
    breakable: Option<WorldBreakableKind>,
    glass_material: Option<i16>,
) -> bool {
    if breakable == Some(WorldBreakableKind::Glass) {
        return true;
    }

    !dynamic
        && !placement.attachment_path.is_empty()
        && glass_material
            .is_some_and(|material| placement_has_collision_material(world, placement, material))
}

/// Appends transformed model collision triangles for every placement.
fn add_placement_collision(
    collision: &mut CollisionWorld,
    world: &WorldScene,
    glass_material: Option<i16>,
) {
    for (placement_index, placement) in world.geometry.placements.iter().enumerate() {
        if placement_excluded_from_collision(placement.kind) {
            continue;
        }

        let dynamic = world
            .presentation
            .dynamics
            .is_dynamic_placement(placement_index);
        let breakable = placement_breakable_kind(world, placement_index, dynamic);
        let glass_attachment =
            placement_glass_collision(world, placement, dynamic, breakable, glass_material);

        if !placement.attachment_path.is_empty() && !glass_attachment {
            continue;
        }

        let tag = breakable.and_then(|_| u32::try_from(placement_index).ok());

        let Some(mesh) = world.geometry.models.get(placement.mesh_index) else {
            continue;
        };
        let character = matches!(
            placement.kind,
            igix_world::PlacementKind::HumanSoldier
                | igix_world::PlacementKind::HumanSoldierFemale
                | igix_world::PlacementKind::HumanSoldierRpg
        );

        for part in &mesh.collision_parts {
            add_part_collision(collision, part, placement.transform, character, tag);
        }
    }
}

/// Reports whether one placement's solid collision triangles reference a material.
fn placement_has_collision_material(
    world: &WorldScene,
    placement: &igix_world::ModelPlacement,
    material_id: i16,
) -> bool {
    let Some(mesh) = world.geometry.models.get(placement.mesh_index) else {
        return false;
    };

    mesh.uses_collision_material(material_id)
}

/// Adds one transformed collision part to the layer selected by its CMSH level.
fn add_part_collision(
    collision: &mut CollisionWorld,
    part: &igix_world::ModelCollisionPart,
    transform: igix_world::SceneTransform,
    character: bool,
    tag: Option<u32>,
) {
    let triangles = placement_part_triangles(part, transform);

    match (part.layer, tag) {
        (igix_world::ModelCollisionLayer::DefaultWorld, Some(tag)) if !character => {
            collision.add_triangles_tagged(triangles, tag);
        }
        (igix_world::ModelCollisionLayer::DefaultWorld, Some(_)) => {}
        (igix_world::ModelCollisionLayer::DefaultWorld, None) if !character => {
            collision.add_triangles(triangles);
        }
        (igix_world::ModelCollisionLayer::DefaultWorld, None) => {}
        (igix_world::ModelCollisionLayer::Player, Some(tag)) => {
            collision.add_player_triangles_tagged(triangles, tag);
        }
        (igix_world::ModelCollisionLayer::Player, None) => {
            collision.add_player_triangles(triangles);
        }
    }
}

/// Recovered default game-material row used when a collision material row
/// names no global material (`0xFFFF` in the MEF `TMAT` record), which the
/// recovered face trace resolves to `Ground`.
const DEFAULT_COLLISION_GAME_MATERIAL: i16 = 1;

/// Resolves one model collision material row to its game-material index.
fn collision_game_material(material_id: i16) -> i16 {
    if material_id == -1 {
        DEFAULT_COLLISION_GAME_MATERIAL
    } else {
        material_id
    }
}

/// Converts one model collision part under its placement transform.
fn placement_part_triangles(
    part: &igix_world::ModelCollisionPart,
    transform: igix_world::SceneTransform,
) -> Vec<CollisionTriangle> {
    let vertices: Vec<WorldVector> = part
        .vertices
        .iter()
        .map(|vertex| {
            let point = transform.transform_point(*vertex);

            WorldVector::new(f64::from(point.x), f64::from(point.y), f64::from(point.z))
        })
        .collect();
    let mut triangles = Vec::with_capacity(part.triangles.len());

    for triangle in &part.triangles {
        let Some(material) = part.materials.get(usize::from(triangle.material)) else {
            continue;
        };

        if material.portal != 0xffff {
            continue;
        }

        let Some(first) = vertices.get(triangle.first as usize) else {
            continue;
        };
        let Some(second) = vertices.get(triangle.second as usize) else {
            continue;
        };
        let Some(third) = vertices.get(triangle.third as usize) else {
            continue;
        };

        triangles.push(CollisionTriangle {
            first: *first,
            second: *second,
            third: *third,
            material: collision_game_material(material.material_id),
        });
    }

    triangles
}

/// Host adapter implementing gameplay terrain collision queries.
#[derive(Debug)]
struct StageTerrainCollision {
    /// Owned terrain control-tree collider.
    collider: TerrainCollider,
}

impl TerrainCollisionSource for StageTerrainCollision {
    /// Reports whether terrain blocks one gameplay segment without finding the nearest hit.
    fn segment_blocked(&self, start: WorldVector, end: WorldVector, wall_only: bool) -> bool {
        self.collider
            .segment_blocked(render_position(start), render_position(end), wall_only)
    }

    /// Converts one gameplay segment query into a terrain collider hit.
    fn segment_hit(
        &self,
        start: WorldVector,
        end: WorldVector,
        wall_only: bool,
    ) -> Option<SurfaceHit> {
        let hit =
            self.collider
                .segment_hit(render_position(start), render_position(end), wall_only)?;

        Some(SurfaceHit {
            point: world_vector(hit.point),
            normal: direction_vector(hit.normal),
            distance: f64::from(hit.distance),
            material: hit.material,
            object_tag: None,
        })
    }

    /// Reports whether the terrain collider holds no queryable geometry.
    fn is_empty(&self) -> bool {
        self.collider.is_empty()
    }
}

/// Converts one gameplay vector into a render-local position.
fn render_position(position: WorldVector) -> RenderPosition {
    RenderPosition {
        x: position.x as f32,
        y: position.y as f32,
        z: position.z as f32,
    }
}

/// Converts one render-local position into a gameplay vector.
pub(crate) fn world_vector(position: RenderPosition) -> WorldVector {
    WorldVector::new(
        f64::from(position.x),
        f64::from(position.y),
        f64::from(position.z),
    )
}

/// Converts one render-local direction into a gameplay vector.
fn direction_vector(direction: SceneDirection) -> WorldVector {
    WorldVector::new(
        f64::from(direction.x),
        f64::from(direction.y),
        f64::from(direction.z),
    )
}

/// Validates viewer-owned numeric setting bounds before building state.
fn validate_settings(settings: &Settings) -> Result<(), HostError> {
    settings
        .validate_viewer_values()
        .map_err(|error| HostError::settings(error.field(), error.reason()))?;

    Ok(())
}

#[cfg(test)]
mod collision_tests {
    use igix_core::RenderPosition;
    use igix_world::{
        ModelCollisionMaterial, ModelCollisionPart, ModelCollisionTriangle, SceneRotation,
        SceneTransform,
    };

    use super::placement_part_triangles;

    fn solid_portal_part() -> ModelCollisionPart {
        let vertex = |x: f32, y: f32| RenderPosition { x, y, z: 0.0 };
        let triangle = |material: u16| ModelCollisionTriangle {
            first: 0,
            second: 1,
            third: 2,
            material,
        };
        let material = |portal: u16, material_id: i16| ModelCollisionMaterial {
            opacity: 0.0,
            portal,
            diffuse: 0,
            material_id,
        };

        ModelCollisionPart {
            layer: igix_world::ModelCollisionLayer::DefaultWorld,
            vertices: vec![vertex(0.0, 0.0), vertex(1.0, 0.0), vertex(0.0, 1.0)],
            triangles: vec![triangle(0), triangle(1)],
            materials: vec![material(0xffff, 5), material(1, 9)],
        }
    }

    #[test]
    fn placement_collision_resolves_default_global_material_to_ground() {
        let transform = SceneTransform {
            translation: RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: SceneRotation::identity(),
        };
        let mut part = solid_portal_part();
        part.triangles.truncate(1);
        part.materials[0].material_id = -1;

        let triangles = placement_part_triangles(&part, transform);

        assert_eq!(triangles.len(), 1);
        assert_eq!(triangles[0].material, 1);
    }

    #[test]
    fn placement_collision_transforms_solid_triangles_and_skips_portals() {
        let transform = SceneTransform {
            translation: RenderPosition {
                x: 10.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: SceneRotation::identity(),
        };
        let triangles = placement_part_triangles(&solid_portal_part(), transform);

        assert_eq!(triangles.len(), 1);
        assert_eq!(triangles[0].first.x, 10.0);
        assert_eq!(triangles[0].second.x, 11.0);
        assert_eq!(triangles[0].material, 5);
    }
}

/// Seeds initial mission task poses from loaded placement transforms.
///
/// Cutscene link cameras subtract a task's initial position from its authored
/// camera offset, so every linked task must use the same initial pose as the
/// assembled world placement. Train consist cars without their own track
/// position previously fell back to rail distance zero in mission flow.
fn seed_initial_task_rotations(session: &mut GameplaySession, world: &WorldScene) {
    for placement in &world.geometry.placements {
        if !placement.attachment_path.is_empty() {
            continue;
        }

        let rotation = placement.transform.rotation;
        session.seed_task_rotation_by_raw_index(
            placement.raw_task_index,
            igix_gameplay::flow::TaskRotation::from_components(
                rotation.x, rotation.y, rotation.z, rotation.w,
            ),
        );

        if matches!(
            placement.kind,
            igix_world::PlacementKind::Car
                | igix_world::PlacementKind::Heli
                | igix_world::PlacementKind::Plane
                | igix_world::PlacementKind::Train
        ) {
            let translation = placement.transform.translation;
            session.seed_task_position_by_raw_index(
                placement.raw_task_index,
                igix_gameplay::player::WorldVector::new(
                    f64::from(translation.x),
                    f64::from(translation.y),
                    f64::from(translation.z),
                ),
            );
        }
    }
}
