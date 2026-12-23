//! Sampling of authored character, rotating, turret and scripted placement poses.

use std::collections::HashMap;

use igix_core::{RawPosition, RenderPosition};

use crate::geometry::SceneTransform;
use crate::model::{AnimationClip, RawVector};

use super::{
    AnimationEventDescriptor, CharacterBehavior, CharacterOverride, DynamicPlacement,
    DynamicPlacementUpdate, PlacementBehavior, SceneDynamics,
};

/// Character sampling context forwarded through filtered render sampling.
struct CharacterSample<'a, F> {
    /// Previous sample time for event intervals.
    previous: f32,

    /// Current sample time in seconds.
    time: f32,

    /// Optional gameplay override for the character.
    character_override: Option<&'a CharacterOverride>,

    /// Pose-visibility predicate supplied by the renderer.
    keep: &'a mut F,
}

/// Inputs shared by all dynamic placement sampling entry points.
struct SampleFilteredInput<'a> {
    /// Previous sampled time in seconds.
    previous_time_seconds: f32,

    /// Current sampled time in seconds.
    time_seconds: f32,

    /// Render-local viewer position.
    viewer: RenderPosition,

    /// Character override map keyed by placement index.
    clip_overrides: &'a HashMap<usize, CharacterOverride>,

    /// Carried placement base transforms keyed by placement index.
    base_transforms: &'a HashMap<usize, SceneTransform>,

    /// Active rotating-object clocks keyed by raw task index.
    rotating_times: &'a HashMap<usize, f32>,
}

impl SceneDynamics {
    /// Samples authored character, rotating, turret and scripted poses at one time.
    ///
    /// Vehicle and train transforms are owned by [`super::VehicleRuntime`] and
    /// are not integrated on this sampling path.
    #[must_use]
    pub fn sample(&self, time_seconds: f32, viewer: RenderPosition) -> Vec<DynamicPlacementUpdate> {
        self.sample_interval(time_seconds, time_seconds, viewer)
    }

    /// Samples placements and character clip events over one frame interval.
    #[must_use]
    pub fn sample_interval(
        &self,
        previous_time_seconds: f32,
        time_seconds: f32,
        viewer: RenderPosition,
    ) -> Vec<DynamicPlacementUpdate> {
        self.sample_with_overrides(previous_time_seconds, time_seconds, viewer, &HashMap::new())
    }

    /// Samples placements using optional runtime character overrides.
    #[must_use]
    pub fn sample_with_overrides(
        &self,
        previous_time_seconds: f32,
        time_seconds: f32,
        viewer: RenderPosition,
        clip_overrides: &HashMap<usize, CharacterOverride>,
    ) -> Vec<DynamicPlacementUpdate> {
        self.sample_filtered(
            SampleFilteredInput {
                previous_time_seconds,
                time_seconds,
                viewer,
                clip_overrides,
                base_transforms: &HashMap::new(),
                rotating_times: &HashMap::new(),
            },
            |_, _| true,
        )
    }

    /// Samples render updates, skipping skinned poses rejected by `keep`.
    ///
    /// Rejected characters still return their sampled transform with empty
    /// pose and event vectors so culling can skip expensive skinning and mesh
    /// uploads for off-screen or tiny placements.
    #[must_use]
    pub fn sample_for_render<F>(
        &self,
        previous_time_seconds: f32,
        time_seconds: f32,
        viewer: RenderPosition,
        clip_overrides: &HashMap<usize, CharacterOverride>,
        keep: F,
    ) -> Vec<DynamicPlacementUpdate>
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
        self.sample_for_render_with_runtime_times(
            previous_time_seconds,
            time_seconds,
            viewer,
            clip_overrides,
            &HashMap::new(),
            &HashMap::new(),
            keep,
        )
    }

    /// Samples render updates with runtime base transforms and rotating clocks.
    pub fn sample_for_render_with_runtime_times<F>(
        &self,
        previous_time_seconds: f32,
        time_seconds: f32,
        viewer: RenderPosition,
        clip_overrides: &HashMap<usize, CharacterOverride>,
        base_transforms: &HashMap<usize, SceneTransform>,
        rotating_times: &HashMap<usize, f32>,
        keep: F,
    ) -> Vec<DynamicPlacementUpdate>
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
        self.sample_filtered(
            SampleFilteredInput {
                previous_time_seconds,
                time_seconds,
                viewer,
                clip_overrides,
                base_transforms,
                rotating_times,
            },
            keep,
        )
    }

    /// Shared placement sampling with a render visibility predicate.
    fn sample_filtered<F>(
        &self,
        inputs: SampleFilteredInput<'_>,
        mut keep: F,
    ) -> Vec<DynamicPlacementUpdate>
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
        let SampleFilteredInput {
            previous_time_seconds,
            time_seconds,
            viewer,
            clip_overrides,
            base_transforms,
            rotating_times,
        } = inputs;
        let previous = super::attachment::finite_time(previous_time_seconds);
        let time = super::attachment::finite_time(time_seconds);
        let mut updates = Vec::with_capacity(self.placements.len());

        for placement in &self.placements {
            let character_override = clip_overrides.get(&placement.placement_index);
            let update = match &placement.behavior {
                PlacementBehavior::Character { behavior } => {
                    let mut sample = CharacterSample {
                        previous,
                        time,
                        character_override,
                        keep: &mut keep,
                    };

                    Some(self.sample_character(placement, behavior, base_transforms, &mut sample))
                }
                PlacementBehavior::Rotating { behavior } => {
                    let rotation_time = rotating_times
                        .get(&placement.raw_task_index)
                        .copied()
                        .map(super::attachment::finite_time)
                        .unwrap_or(time);

                    Some(placement.sample_rotating(behavior, rotation_time))
                }
                PlacementBehavior::Turret { behavior } => {
                    Some(placement.sample_turret(behavior, viewer))
                }
                PlacementBehavior::Scripted => Some(
                    DynamicPlacementUpdate::new(placement.placement_index, placement.initial)
                        .build(),
                ),
                PlacementBehavior::Vehicle
                | PlacementBehavior::Train
                | PlacementBehavior::Attachment { .. }
                | PlacementBehavior::AiGun { .. }
                | PlacementBehavior::RadarDish { .. }
                | PlacementBehavior::CharacterWeapon { .. } => None,
            };

            if let Some(update) = update {
                updates.push(update);
            }
        }

        self.append_attachment_updates(time, clip_overrides, base_transforms, &mut updates);
        updates.sort_by_key(|update| update.placement_index);

        updates
    }

    /// Samples one skinned character's transform and posed section vertices.
    fn sample_character<F>(
        &self,
        placement: &DynamicPlacement,
        character: &CharacterBehavior,
        base_transforms: &HashMap<usize, SceneTransform>,
        sample: &mut CharacterSample<'_, F>,
    ) -> DynamicPlacementUpdate
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
        let carried_base = base_transforms.get(&placement.placement_index).copied();
        let base = carried_base.unwrap_or(placement.initial);
        let lock_transform = sample
            .character_override
            .is_some_and(|override_state| override_state.lock_transform);
        let mut transform = if carried_base.is_some() || lock_transform {
            base
        } else {
            placement.character_transform(character, base, sample.time)
        };

        if carried_base.is_none()
            && !lock_transform
            && let Some(character_override) = sample.character_override
        {
            transform.apply_character_override(character_override);
        }

        let set = self.animation_sets.get(character.skeleton_index);
        let clip_id = sample
            .character_override
            .and_then(|override_state| override_state.clip_id)
            .filter(|clip_id| set.is_some_and(|set| set.clip(*clip_id).is_some()))
            .unwrap_or(character.clip_id);
        let clip_time = sample
            .character_override
            .and_then(|override_state| override_state.clip_time)
            .unwrap_or(sample.time + character.phase);

        if sample
            .character_override
            .is_some_and(|override_state| override_state.apply_root_motion)
            && let Some(set) = set
            && let Some(offset) = set.root_motion_delta(clip_id, clip_time)
        {
            let rotated = transform.rotation.rotate_position(offset);
            transform.translation.x += rotated.x;
            transform.translation.y += rotated.y;
            transform.translation.z += rotated.z;
        }

        if !(sample.keep)(placement.placement_index, transform) {
            return DynamicPlacementUpdate::for_placement(placement.placement_index, transform);
        }

        let posed = self
            .skins
            .get(character.mesh_index)
            .and_then(Option::as_ref)
            .and_then(|skin| set.map(|set| skin.pose_sections_and_normals(set, clip_id, clip_time)))
            .unwrap_or_default();
        let lod_poses = collect_character_lod_poses(
            self.skins.as_slice(),
            &character.lod_mesh_indices,
            set.map(|value| value.as_ref()),
            clip_id,
            clip_time,
        );
        let animation_events =
            set.and_then(|set| set.clip(clip_id))
                .map_or_else(Vec::new, |clip| {
                    collect_character_events(
                        placement,
                        character,
                        clip,
                        sample.previous,
                        sample.time,
                        transform,
                    )
                });

        DynamicPlacementUpdate::new(placement.placement_index, transform)
            .sections(posed.positions)
            .section_normals(posed.normals)
            .lod_poses(lod_poses)
            .animation_events(animation_events)
            .build()
    }
}

/// Poses every higher character LOD mesh with the active skeleton clip.
fn collect_character_lod_poses(
    skins: &[Option<std::sync::Arc<crate::model::ModelSkin>>],
    lod_mesh_indices: &[usize],
    set: Option<&crate::model::AnimationSet>,
    clip_id: i32,
    clip_time: f32,
) -> Vec<super::CharacterLodPose> {
    let Some(set) = set else {
        return Vec::new();
    };
    let mut poses = Vec::with_capacity(lod_mesh_indices.len());

    for (offset, mesh_index) in lod_mesh_indices.iter().enumerate() {
        let Some(pose) = skins
            .get(*mesh_index)
            .and_then(Option::as_ref)
            .map(|skin| skin.pose_sections_and_normals(set, clip_id, clip_time))
        else {
            continue;
        };

        poses.push(super::CharacterLodPose {
            level_index: offset + 1,
            sections: pose.positions,
            section_normals: pose.normals,
        });
    }

    poses
}

/// Collects clip events emitted between two interval endpoints for one character.
fn collect_character_events(
    placement: &DynamicPlacement,
    character: &CharacterBehavior,
    clip: &AnimationClip,
    previous: f32,
    time: f32,
    transform: SceneTransform,
) -> Vec<AnimationEventDescriptor> {
    if (time - previous).abs() <= f32::EPSILON {
        return Vec::new();
    }

    let previous_local = clip.local_time(previous + character.phase);
    let current_local = clip.local_time(time + character.phase);
    let mut events = Vec::new();

    if clip.cyclic && current_local < previous_local {
        append_event_descriptors(
            &mut events,
            placement.placement_index,
            transform,
            clip,
            previous_local,
            clip.duration,
        );
        append_event_descriptors(
            &mut events,
            placement.placement_index,
            transform,
            clip,
            -1.0,
            current_local,
        );
    } else {
        append_event_descriptors(
            &mut events,
            placement.placement_index,
            transform,
            clip,
            previous_local,
            current_local,
        );
    }

    events
}

/// Appends transformed event descriptors for one clip-local time interval.
fn append_event_descriptors(
    target: &mut Vec<AnimationEventDescriptor>,
    placement_index: usize,
    transform: SceneTransform,
    clip: &AnimationClip,
    start: f32,
    end: f32,
) {
    for event in clip.events_between(start, end) {
        let local = event_local_position(event.offset);
        let position = transform.transform_point(local);

        target.push(AnimationEventDescriptor {
            placement_index,
            trigger_id: event.trigger_id,
            clip_time: event.time,
            position,
        });
    }
}

/// Converts one raw-space event offset payload into render-local metres.
fn event_local_position(offset: RawVector) -> RenderPosition {
    let engine = RawPosition {
        x: f64::from(offset.x),
        y: f64::from(offset.y),
        z: f64::from(offset.z),
    }
    .to_engine();

    RenderPosition {
        x: engine.x as f32,
        y: engine.y as f32,
        z: engine.z as f32,
    }
}
