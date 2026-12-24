//! Per-frame camera tracking and sky, cloud and terrain uniform updates.

use std::collections::HashMap;

use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::mesh::Mesh;
use bevy::prelude::{
    Assets, Camera3d, Component, GlobalTransform, Handle, Local, Mesh3d, Projection, Quat, Query,
    Res, ResMut, Resource, Time, Transform, Vec3, Visibility, With, Without,
};

use crate::camera::CameraSnapshot;
use crate::dynamic::DynamicSectionLink;
use crate::material::CloudMaterial;
use crate::object_override::DynamicObjectOverrides;
use crate::scene::RenderSceneData;
use crate::scene::data::{ViewModelBatchPart, projected_view_model_position};
use igix_world::ViewModelVariant;

/// Tracks the active perspective camera snapshot for material and sky updates.
#[derive(Resource, Debug, Clone)]
pub(crate) struct CameraTracking {
    /// Most recent camera position, basis, aspect and vertical field.
    pub snapshot: CameraSnapshot,

    /// Whether the snapshot changed since the previous update pass.
    pub changed: bool,
}

impl Default for CameraTracking {
    fn default() -> Self {
        Self {
            snapshot: CameraSnapshot {
                position: Vec3::ZERO,
                forward: Vec3::NEG_Z,
                right: Vec3::X,
                up: Vec3::Y,
                aspect: 1.0,
                tan_half_fov_y: 0.75,
            },
            changed: false,
        }
    }
}

/// Handles to all spawned cloud layer materials for scroll updates.
#[derive(Resource, Debug, Default)]
pub(crate) struct CloudMaterialHandles {
    /// Cloud material handles in layer task order.
    pub handles: Vec<Handle<CloudMaterial>>,
}

/// Marker for the single sky dome entity following camera translation.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct SkyDomeTarget;

/// Marker for camera-relative first-person hand and weapon mesh batches.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct ViewModelTarget;

/// Marker for the dedicated overlay camera rendering first-person view-model batches.
#[derive(Component, Debug, Clone, Copy)]
pub struct ViewModelCamera;

/// Rendering layer reserved for the view-model overlay camera and its batches.
pub const VIEW_MODEL_RENDER_LAYER: usize = 1;

/// Selectable first-person hand and weapon variant entity toggled by gameplay.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ViewModelWeapon {
    /// Authored weapon id displayed by this variant.
    pub weapon_id: i32,

    /// Whether gameplay currently selects this weapon variant.
    pub active: bool,

    /// Loaded gameplay action clip requested for this variant.
    pub clip_id: Option<i32>,

    /// Whether the requested action clip repeats instead of holding at its end.
    pub clip_loops: bool,

    /// Fire animation restart counter; increments once per shot.
    pub clip_serial: u64,

    /// Additional world-vertical view-model offset in metres from gameplay.
    ///
    /// The recovered landing reaction dips the camera and adds `0.075` share
    /// of that dip again to the first-person rig position.
    pub vertical_offset_metres: f32,

    /// Forward view-model shift along the camera look axis in metres.
    ///
    /// Recovered `UpdateHumanTaskAimAndCollision` retracts the rig toward the
    /// eye when a wall lies inside its forward probe; negative values move the
    /// rig opposite the camera look direction.
    pub forward_offset_metres: f32,

    /// Recovered view-model lowering X rotation offset in radians.
    pub aim_x_radians: f32,

    /// Recovered view-model lowering Z rotation offset in radians.
    pub aim_z_radians: f32,
}

/// Pending animation-trigger ids emitted by view-model clip playback.
#[derive(Resource, Debug, Clone, Default)]
pub struct ViewModelAnimationEvents {
    /// Trigger ids emitted since the host last drained the queue.
    triggers: Vec<i32>,
}

impl ViewModelAnimationEvents {
    /// Appends one emitted animation trigger id for host audio dispatch.
    pub(crate) fn push_trigger(&mut self, trigger_id: i32) {
        self.triggers.push(trigger_id);
    }

    /// Drains all queued animation trigger ids.
    pub fn drain_triggers(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.triggers)
    }
}

/// Marker linking one spawned view-model mesh batch to its source section.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewModelBatchLink {
    /// Authored weapon id owning this batch.
    pub(crate) weapon_id: i32,

    /// Hand or weapon mesh part owning this section.
    pub(crate) part: ViewModelBatchPart,

    /// Source section index within the part.
    pub(crate) section_index: usize,

    /// Whether this batch is an additive gun-flame overlay hidden unless firing.
    pub muzzle_flash: bool,
}

/// Query data for one spawned view-model batch entity.
#[derive(QueryData)]
pub(crate) struct ViewModelBatchQuery {
    /// Batch link identifying the weapon part and source section.
    pub link: &'static ViewModelBatchLink,

    /// Weapon variant state carrying active and requested clip values.
    pub weapon: &'static ViewModelWeapon,

    /// Spawned mesh handle updated with sampled geometry.
    pub mesh: &'static Mesh3d,
}

/// Requested animation state for one spawned view-model weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ViewModelRequest {
    /// Authored weapon id owning the variant.
    pub weapon_id: i32,

    /// Whether the variant is currently visible.
    pub active: bool,

    /// Loaded gameplay clip requested for the variant.
    pub clip_id: Option<i32>,

    /// Whether the requested action clip repeats instead of holding at its end.
    pub clip_loops: bool,

    /// Fire animation restart counter; increments once per shot.
    pub clip_serial: u64,
}

/// Recovered player action-state crossfade duration (`PrepareBoneRigTrack` blend 0.2).
///
/// The engine bone blend descriptor advances by one 30 Hz tick per update, so a
/// 0.2 s blend spans six updates from the outgoing clip to the incoming clip.
const VIEW_MODEL_TRANSITION_BLEND_SECONDS: f32 = 0.2;

/// Outgoing clip layer fading out during one view-model clip transition.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ViewModelFadeLayer {
    /// Outgoing authored clip id.
    clip_id: i32,

    /// Outgoing clip-local time in seconds advanced during the fade.
    time_seconds: f32,

    /// Whether the outgoing clip repeats instead of holding at its end.
    loops: bool,
}

/// Active clip and elapsed local playback time for one view-model weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ViewModelPlayback {
    /// Currently sampled authored clip id.
    clip_id: i32,

    /// Elapsed clip-local time in seconds before wrapping or clamping.
    time_seconds: f32,

    /// Whether the active clip repeats instead of holding at its end.
    loops: bool,

    /// Fire animation restart counter last applied to this playback.
    clip_serial: u64,

    /// Outgoing locomotion clip blended out after a transition.
    previous: Option<ViewModelFadeLayer>,

    /// Elapsed time in seconds since the outgoing clip blend began.
    fade_elapsed_seconds: f32,
}

/// Destructible placement entity hidden by gameplay destruction state.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakableVisual {
    /// Collision placement tag shared with gameplay destruction state.
    pub placement_index: u32,

    /// Whether gameplay currently leaves this destructible placement intact.
    pub active: bool,
}

/// Selectable model variant entity toggled by gameplay object state.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct PresentationVariant {
    /// Raw task index owning the presentation object.
    pub raw_task_index: usize,

    /// Model instance index within the owning raw task.
    pub model_instance_index: usize,

    /// Authored attachment record path from the root model.
    pub attachment_path: Vec<usize>,

    /// Authored model stem displayed by this variant.
    pub model_name: String,

    /// Whether gameplay currently selects this model variant.
    pub active: bool,
}

/// Render-local bounding sphere used to cull one model placement root.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ObjectCullBound {
    /// Bounding-sphere centre in render-local metres.
    pub(crate) center: Vec3,

    /// Bounding-sphere radius in metres.
    pub(crate) radius: f32,
}

/// Minimum projected bounding-sphere radius as a fraction of half the view height.
const MIN_OBJECT_SCREEN_RADIUS_FRACTION: f32 = 0.025;

/// ECS query data for model placement roots and their culling components.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct ModelCullQuery {
    /// Render-local bounding sphere tested against the active camera.
    bound: &'static ObjectCullBound,

    /// Optional presentation variant selecting model visibility.
    variant: Option<&'static PresentationVariant>,

    /// Optional destructible placement state selecting model visibility.
    breakable: Option<&'static BreakableVisual>,

    /// Optional dynamic section link carrying raw task visibility state.
    section: Option<&'static DynamicSectionLink>,

    /// Entity visibility updated from culling and hidden task overrides.
    visibility: &'static mut Visibility,
}

/// Culls model placement roots outside the frustum or below the minimum screen size.
pub(crate) fn cull_model_objects(
    tracking: Res<CameraTracking>,
    hidden: Res<DynamicObjectOverrides>,
    mut objects: Query<ModelCullQuery>,
) {
    let _span = tracing::trace_span!("render_cull_objects").entered();
    let camera = &tracking.snapshot;

    for mut object in &mut objects {
        let selected = object.variant.is_none_or(|variant| {
            variant.active && !hidden.hidden_tasks().contains(&variant.raw_task_index)
        }) && object.breakable.is_none_or(|breakable| breakable.active)
            && object.section.is_none_or(|section| {
                !hidden
                    .hidden_tasks()
                    .contains(&section.position.raw_task_index)
            });
        let target = if selected && object.bound.is_visible(camera) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        if *object.visibility != target {
            *object.visibility = target;
        }
    }
}

impl ObjectCullBound {
    /// Reports whether this placement bounding sphere survives object culling.
    pub(crate) fn is_visible(&self, camera: &CameraSnapshot) -> bool {
        let offset = self.center - camera.position;
        let depth = offset.dot(camera.forward);

        if depth + self.radius <= 0.0 {
            return false;
        }

        let tan_half_fov_y = camera.tan_half_fov_y.max(0.001);
        let tan_half_fov_x = tan_half_fov_y * camera.aspect.max(0.01);
        let depth = depth.max(0.0);

        if offset.dot(camera.right).abs() - self.radius > depth * tan_half_fov_x {
            return false;
        }

        if offset.dot(camera.up).abs() - self.radius > depth * tan_half_fov_y {
            return false;
        }

        let distance = offset.length();

        if distance <= self.radius {
            return true;
        }

        self.radius / (distance * tan_half_fov_y) >= MIN_OBJECT_SCREEN_RADIUS_FRACTION
    }
}

/// ECS query data for the active camera transform and projection pair.
#[derive(QueryData)]
pub(crate) struct CameraProjectionQuery {
    /// Camera transform providing world position and rotation basis.
    transform: &'static GlobalTransform,

    /// Camera projection checked for perspective parameters.
    projection: &'static Projection,
}

/// Query data for the main camera values copied to the view-model overlay camera.
#[derive(QueryData)]
pub(crate) struct ViewModelCameraSourceQuery {
    /// Main camera local transform.
    transform: &'static Transform,

    /// Main camera perspective projection.
    projection: &'static Projection,
}

/// Query data for the mutable view-model overlay camera values.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct ViewModelCameraQuery {
    /// Overlay camera local transform.
    transform: &'static mut Transform,

    /// Overlay camera perspective projection.
    projection: &'static mut Projection,
}

/// Refreshes camera snapshot values from the active perspective camera.
pub(crate) fn update_camera_tracking(
    mut tracking: ResMut<CameraTracking>,
    cameras: Query<CameraProjectionQuery, RenderCameraFilter>,
) {
    let _span = tracing::trace_span!("render_camera_tracking").entered();
    let snapshot = cameras
        .iter()
        .find_map(|camera| CameraSnapshot::from_camera(camera.transform, camera.projection));

    let Some(snapshot) = snapshot else {
        tracking.changed = false;

        return;
    };

    if tracking.snapshot == snapshot {
        tracking.changed = false;

        return;
    }

    tracking.snapshot = snapshot;
    tracking.changed = true;
}

/// Selects main render cameras while excluding view-model entities and overlay cameras.
#[derive(QueryFilter)]
pub(crate) struct RenderCameraFilter {
    /// Requires the active Bevy 3D camera marker.
    camera: With<Camera3d>,

    /// Excludes camera-relative view-model entities.
    view_model: Without<ViewModelTarget>,

    /// Excludes the dedicated view-model overlay camera.
    view_model_camera: Without<ViewModelCamera>,
}

/// Copies the main camera transform and projection onto the view-model overlay camera.
pub(crate) fn update_view_model_camera(
    cameras: Query<ViewModelCameraSourceQuery, RenderCameraFilter>,
    mut view_model_cameras: Query<ViewModelCameraQuery, With<ViewModelCamera>>,
) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };

    for mut target in &mut view_model_cameras {
        *target.transform = *camera.transform;
        *target.projection = camera.projection.clone();
    }
}

/// Selects view-model entities while excluding active render cameras.
#[derive(QueryFilter)]
pub(crate) struct ViewModelFilter {
    /// Requires the view-model marker component.
    view_model: With<ViewModelTarget>,

    /// Excludes active Bevy 3D cameras.
    camera: Without<Camera3d>,
}

/// Mutable view-model transform plus optional gameplay weapon state.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct ViewModelTransformQuery {
    /// Local transform copied from the camera and offset by gameplay shifts.
    transform: &'static mut Transform,

    /// Optional selected-weapon state carrying vertical and forward offsets.
    weapon: Option<&'static ViewModelWeapon>,
}

/// Copies the active root camera transform onto camera-relative view-model batches
/// before transform propagation so the view model moves in the same frame.
pub(crate) fn update_view_model_transform(
    cameras: Query<&Transform, RenderCameraFilter>,
    mut models: Query<ViewModelTransformQuery, ViewModelFilter>,
) {
    let _span = tracing::trace_span!("render_view_model_transform").entered();
    let Some(camera) = cameras.iter().next() else {
        return;
    };

    let camera_forward = camera.rotation * Vec3::NEG_Z;

    for mut model in &mut models {
        let (vertical_offset, forward_offset) = model.weapon.map_or((0.0, 0.0), |weapon| {
            (weapon.vertical_offset_metres, weapon.forward_offset_metres)
        });
        let translation = camera.translation
            + Vec3::new(0.0, vertical_offset, 0.0)
            + camera_forward * forward_offset;

        model.transform.translation = translation;
        model.transform.rotation = camera.rotation;
        model.transform.scale = camera.scale;
    }
}

/// Samples loaded view-model action clips and updates posed hand/weapon meshes.
pub(crate) fn update_view_model_animation(
    scene: Option<Res<RenderSceneData>>,
    time: Res<Time>,
    mut playback: Local<HashMap<i32, ViewModelPlayback>>,
    mut animation_events: ResMut<ViewModelAnimationEvents>,
    batches: Query<ViewModelBatchQuery>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let _span = tracing::trace_span!("render_view_model_animation").entered();
    let Some(scene) = scene else {
        return;
    };

    let delta = finite_delta(time.delta_secs());
    let requested = requested_view_model_clips(&batches);
    let plan = &scene.plan.view_model;

    for request in requested {
        if !request.active {
            continue;
        }

        let Some(variant) = plan
            .variants
            .iter()
            .find(|variant| variant.weapon_id == request.weapon_id)
        else {
            continue;
        };
        let source = variant.source.clone();
        let previous = playback.get(&request.weapon_id).copied();
        let next = resolve_view_model_playback(&source, &request, previous, delta);

        for trigger_id in view_model_clip_event_triggers(&source, previous, next) {
            animation_events.push_trigger(trigger_id);
        }

        playback.insert(request.weapon_id, next);

        apply_view_model_pose(&source, next, &batches, &mut meshes);
    }
}

/// Collects authored view-model clip events crossed between two playback states.
fn view_model_clip_event_triggers(
    source: &ViewModelVariant,
    previous: Option<ViewModelPlayback>,
    next: ViewModelPlayback,
) -> Vec<i32> {
    if next.clip_id < 0 {
        return Vec::new();
    }

    let Some(previous) = previous else {
        return source.clip_event_triggers_between(next.clip_id, -1.0, next.time_seconds);
    };
    let restarted = previous.clip_id != next.clip_id || previous.clip_serial != next.clip_serial;

    if restarted {
        return source.clip_event_triggers_between(next.clip_id, -1.0, next.time_seconds);
    }

    if (next.time_seconds - previous.time_seconds).abs() <= f32::EPSILON {
        return Vec::new();
    }

    if next.loops && next.time_seconds < previous.time_seconds {
        let Some(duration) = source
            .clip_duration(next.clip_id)
            .filter(|duration| duration.is_finite() && *duration > 0.0)
        else {
            return Vec::new();
        };
        let mut triggers =
            source.clip_event_triggers_between(next.clip_id, previous.time_seconds, duration);
        triggers.extend(source.clip_event_triggers_between(next.clip_id, -1.0, next.time_seconds));

        return triggers;
    }

    source.clip_event_triggers_between(next.clip_id, previous.time_seconds, next.time_seconds)
}

/// Clamps a frame delta into a finite non-negative duration.
fn finite_delta(delta: f32) -> f32 {
    if delta.is_finite() && delta > 0.0 {
        delta
    } else {
        0.0
    }
}

/// Collects one active flag and requested clip per spawned view-model weapon.
fn requested_view_model_clips(batches: &Query<ViewModelBatchQuery>) -> Vec<ViewModelRequest> {
    let mut seen: HashMap<i32, ViewModelRequest> = HashMap::new();

    for batch in batches {
        seen.entry(batch.weapon.weapon_id)
            .or_insert(ViewModelRequest {
                weapon_id: batch.weapon.weapon_id,
                active: batch.weapon.active,
                clip_id: batch.weapon.clip_id,
                clip_loops: batch.weapon.clip_loops,
                clip_serial: batch.weapon.clip_serial,
            });
    }

    seen.into_values().collect()
}

/// Builds a fresh playback state starting at keyframe zero.
fn fresh_view_model_playback(
    requested: &RequestedClip,
    clip_serial: u64,
    previous: Option<ViewModelFadeLayer>,
) -> ViewModelPlayback {
    ViewModelPlayback {
        clip_id: requested.clip_id,
        time_seconds: 0.0,
        loops: requested.loops,
        clip_serial,
        previous,
        fade_elapsed_seconds: 0.0,
    }
}

/// Builds a transition playback state, crossfading when both clips loop.
fn transition_view_model_playback(
    current: &ViewModelPlayback,
    requested: &RequestedClip,
) -> ViewModelPlayback {
    let blend = current.loops && requested.loops;
    let previous = blend.then_some(ViewModelFadeLayer {
        clip_id: current.clip_id,
        time_seconds: current.time_seconds,
        loops: current.loops,
    });

    fresh_view_model_playback(requested, current.clip_serial, previous)
}

/// Advances any outgoing clip layer and clears it when the blend completes.
fn advance_view_model_fade(source: &ViewModelVariant, state: &mut ViewModelPlayback, delta: f32) {
    let Some(mut previous) = state.previous else {
        return;
    };

    previous.time_seconds = advance_clip_time(
        source,
        previous.clip_id,
        previous.loops,
        previous.time_seconds,
        delta,
    );
    state.fade_elapsed_seconds += delta;
    state.previous =
        (state.fade_elapsed_seconds < VIEW_MODEL_TRANSITION_BLEND_SECONDS).then_some(previous);
}

/// Resolves one clip transition, holding looping changes until one-shots finish.
fn resolve_view_model_playback(
    source: &ViewModelVariant,
    request: &ViewModelRequest,
    current: Option<ViewModelPlayback>,
    delta: f32,
) -> ViewModelPlayback {
    let requested = resolve_requested_clip(source, request, current);
    let Some(mut state) = current else {
        return fresh_view_model_playback(&requested, request.clip_serial, None);
    };

    if state.clip_serial != request.clip_serial {
        // Restarting the same clip and advancing to a different one-shot action
        // clip both take effect immediately; looping requests still wait for the
        // unfinished one-shot action to finish.
        if state.clip_id == requested.clip_id
            || !requested.loops
            || transition_allowed(source, &state)
        {
            state = fresh_view_model_playback(&requested, request.clip_serial, None);
        }
    } else if state.clip_id != requested.clip_id && transition_allowed(source, &state) {
        state = transition_view_model_playback(&state, &requested);
    }

    advance_view_model_fade(source, &mut state, delta);
    state.time_seconds = advance_view_model_time(source, &state, delta);

    state
}

/// Desired view-model clip id and loop mode for one request.
struct RequestedClip {
    /// Requested or fallback clip id.
    clip_id: i32,

    /// Whether the desired clip repeats.
    loops: bool,
}

/// Resolves the desired clip id and loop mode for one view-model request.
fn resolve_requested_clip(
    source: &ViewModelVariant,
    request: &ViewModelRequest,
    current: Option<ViewModelPlayback>,
) -> RequestedClip {
    let requested = request.clip_id.filter(|clip| source.has_clip(*clip));
    let requested_loops = requested.is_some() && request.clip_loops;
    let desired = requested
        .or_else(|| {
            source
                .has_clip(source.stand_clip())
                .then_some(source.stand_clip())
        })
        .or(current.map(|state| state.clip_id))
        .unwrap_or(-1);
    let loops = requested.map_or_else(
        || source.clip_cyclic(desired) || desired == source.stand_clip(),
        |_| requested_loops,
    );

    RequestedClip {
        clip_id: desired,
        loops,
    }
}

/// Advances one view-model clip clock, wrapping loops and clamping one-shots.
fn advance_view_model_time(
    source: &ViewModelVariant,
    state: &ViewModelPlayback,
    delta: f32,
) -> f32 {
    advance_clip_time(
        source,
        state.clip_id,
        state.loops,
        state.time_seconds,
        delta,
    )
}

/// Advances one authored clip clock for a clip id and loop mode.
fn advance_clip_time(
    source: &ViewModelVariant,
    clip_id: i32,
    loops: bool,
    time_seconds: f32,
    delta: f32,
) -> f32 {
    let next_time = (time_seconds + delta).max(0.0);

    match source.clip_duration(clip_id) {
        Some(duration) if duration.is_finite() && duration > 0.0 => {
            if loops {
                next_time.rem_euclid(duration)
            } else {
                next_time.min(duration)
            }
        }
        _ => next_time,
    }
}

/// Reports whether a requested clip may interrupt the current action.
fn transition_allowed(source: &ViewModelVariant, current: &ViewModelPlayback) -> bool {
    if !source.has_clip(current.clip_id) || current.loops {
        return true;
    }

    source
        .clip_duration(current.clip_id)
        .is_none_or(|duration| current.time_seconds >= duration)
}

/// Selects the posed sections matching one spawned view-model batch part.
fn view_model_pose_sections<'a>(
    pose: &'a igix_world::viewmodel::ViewModelPose,
    part: ViewModelBatchPart,
) -> Option<&'a [igix_world::viewmodel::ViewModelSectionPose]> {
    let sections = match part {
        ViewModelBatchPart::Hand => &pose.hand,
        ViewModelBatchPart::Weapon => &pose.weapon,
        ViewModelBatchPart::WeaponPart { index } => &pose.parts.get(index)?.sections,
    };

    Some(sections)
}

/// Writes one sampled view-model pose into every matching spawned batch mesh.
fn apply_view_model_pose(
    source: &ViewModelVariant,
    state: ViewModelPlayback,
    batches: &Query<ViewModelBatchQuery>,
    meshes: &mut Assets<Mesh>,
) {
    let pose = state.previous.map_or_else(
        || source.pose(state.clip_id, state.time_seconds),
        |previous| {
            let from_weight = (1.0
                - state.fade_elapsed_seconds / VIEW_MODEL_TRANSITION_BLEND_SECONDS)
                .clamp(0.0, 1.0);

            source.pose_blended(
                previous.clip_id,
                previous.time_seconds,
                state.clip_id,
                state.time_seconds,
                from_weight,
            )
        },
    );
    let Some(pose) = pose else {
        return;
    };

    for batch in batches {
        if batch.link.weapon_id != source.weapon_id || !batch.weapon.active {
            continue;
        }

        let Some(sections) = view_model_pose_sections(&pose, batch.link.part) else {
            continue;
        };
        let Some(section) = sections.get(batch.link.section_index) else {
            continue;
        };
        let Some(mut mesh) = meshes.get_mut(&batch.mesh.0) else {
            continue;
        };
        let rotation = Quat::from_rotation_x(batch.weapon.aim_x_radians)
            * Quat::from_rotation_z(batch.weapon.aim_z_radians);

        write_view_model_section(&mut mesh, section, rotation);
    }
}

/// Replaces one batch mesh's posed positions and surface normals.
fn write_view_model_section(
    mesh: &mut Mesh,
    section: &igix_world::viewmodel::ViewModelSectionPose,
    rotation: Quat,
) {
    if mesh.count_vertices() != section.positions.len()
        || section.normals.len() != section.positions.len()
    {
        return;
    }

    let positions: Vec<[f32; 3]> = section
        .positions
        .iter()
        .map(|position| {
            let rotated = rotation * Vec3::new(position.x, position.y, position.z);
            let projected = projected_view_model_position(igix_core::RenderPosition {
                x: rotated.x,
                y: rotated.y,
                z: rotated.z,
            });

            [projected.x, projected.y, projected.z]
        })
        .collect();
    let tangents: Vec<[f32; 4]> = section
        .normals
        .iter()
        .map(|normal| {
            let rotated = rotation * Vec3::new(normal.x, normal.y, normal.z);

            [rotated.x, rotated.y, rotated.z, 0.0]
        })
        .collect();

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
}

/// Moves the sky dome to the camera translation each time the camera moves.
pub(crate) fn update_sky_dome(
    tracking: Res<CameraTracking>,
    mut domes: Query<&mut Transform, With<SkyDomeTarget>>,
) {
    let _span = tracing::trace_span!("render_sky_dome").entered();

    if !tracking.changed {
        return;
    }

    for mut transform in &mut domes {
        transform.translation = tracking.snapshot.position;
        transform.rotation = Quat::IDENTITY;
    }
}

/// Advances cloud scroll offsets and refreshes cloud camera uniforms.
pub(crate) fn update_clouds(
    tracking: Res<CameraTracking>,
    time: Res<Time>,
    handles: Res<CloudMaterialHandles>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let _span = tracing::trace_span!("render_clouds").entered();
    let delta_secs = time.delta_secs();

    for handle in &handles.handles {
        let Some(material) = materials.get(handle) else {
            continue;
        };
        let update_camera = tracking.changed;
        let update_scroll = delta_secs.is_finite() && delta_secs > 0.0 && material.scrolls();

        if !update_camera && !update_scroll {
            continue;
        }

        if let Some(mut material) = materials.get_mut(handle) {
            if update_camera {
                let camera = tracking.snapshot;

                material.set_camera(
                    camera.forward,
                    camera.right,
                    camera.up,
                    camera.aspect,
                    camera.tan_half_fov_y,
                );
            }

            if update_scroll {
                material.advance_scroll(delta_secs);
            }
        }
    }
}
