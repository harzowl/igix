//! Closed-form sampling of runtime poses, transforms and train travel.

use std::collections::HashMap;

use igix_core::{RawPosition, RenderPosition};

use crate::geometry::SceneTransform;
use crate::model::{AnimationClip, RawVector, clip_local_time, collect_clip_events};

use super::sample_motion::{
    append_train_updates, character_transform, placement_update, sample_rotating, sample_turret,
    sample_vehicle,
};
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

    /// Render-local viewer position used for look aiming.
    viewer: RenderPosition,

    /// Optional gameplay override for the character.
    character_override: Option<&'a CharacterOverride>,

    /// Pose-visibility predicate supplied by the renderer.
    keep: &'a mut F,

    /// Whether clip events are collected for this sample.
    include_events: bool,
}

impl SceneDynamics {
    /// Samples every dynamic placement transform and character pose at one time.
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
            previous_time_seconds,
            time_seconds,
            viewer,
            clip_overrides,
            |_, _| true,
            true,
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
        self.sample_filtered(
            previous_time_seconds,
            time_seconds,
            viewer,
            clip_overrides,
            keep,
            false,
        )
    }

    /// Shared placement sampling with a pose predicate and event switch.
    fn sample_filtered<F>(
        &self,
        previous_time_seconds: f32,
        time_seconds: f32,
        viewer: RenderPosition,
        clip_overrides: &HashMap<usize, CharacterOverride>,
        mut keep: F,
        include_events: bool,
    ) -> Vec<DynamicPlacementUpdate>
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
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
                        viewer,
                        character_override,
                        keep: &mut keep,
                        include_events,
                    };

                    Some(self.sample_character(placement, behavior, &mut sample))
                }
                PlacementBehavior::Vehicle { behavior } => {
                    Some(sample_vehicle(placement, behavior, time))
                }
                PlacementBehavior::Rotating { behavior } => {
                    Some(sample_rotating(placement, behavior, time))
                }
                PlacementBehavior::Turret { behavior } => {
                    Some(sample_turret(placement, behavior, viewer))
                }
                PlacementBehavior::Scripted => Some(placement_update(
                    placement.placement_index,
                    placement.initial,
                )),
                PlacementBehavior::Train
                | PlacementBehavior::Attachment { .. }
                | PlacementBehavior::CharacterWeapon { .. } => None,
            };

            if let Some(update) = update {
                updates.push(update);
            }
        }

        append_train_updates(self, time, &mut updates);
        super::attachment::append_attachment_updates(self, time, clip_overrides, &mut updates);
        updates.sort_by_key(|update| update.placement_index);

        updates
    }

    /// Samples one skinned character's transform and posed section vertices.
    fn sample_character<F>(
        &self,
        placement: &DynamicPlacement,
        character: &CharacterBehavior,
        sample: &mut CharacterSample<'_, F>,
    ) -> DynamicPlacementUpdate
    where
        F: FnMut(usize, SceneTransform) -> bool,
    {
        let mut transform = character_transform(placement, character, sample.time, sample.viewer);

        if let Some(character_override) = sample.character_override {
            super::attachment::apply_character_override(&mut transform, character_override);
        }

        if !(sample.keep)(placement.placement_index, transform) {
            return placement_update(placement.placement_index, transform);
        }

        let set = self.animation_sets.get(character.skeleton_index);
        let clip_id = sample
            .character_override
            .and_then(|override_state| override_state.clip_id)
            .filter(|clip_id| set.is_some_and(|set| set.clip(*clip_id).is_some()))
            .unwrap_or(character.clip_id);
        let posed = self
            .skins
            .get(character.mesh_index)
            .and_then(Option::as_ref)
            .and_then(|skin| {
                set.map(|set| {
                    skin.pose_sections_and_normals_anchored(
                        set,
                        clip_id,
                        sample.time + character.phase,
                    )
                })
            })
            .unwrap_or_default();
        let animation_events = if sample.include_events {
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
                })
        } else {
            Vec::new()
        };

        DynamicPlacementUpdate {
            placement_index: placement.placement_index,
            transform,
            sections: posed.positions,
            section_normals: posed.normals,
            animation_events,
        }
    }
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

    let previous_local = clip_local_time(clip, previous + character.phase);
    let current_local = clip_local_time(clip, time + character.phase);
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
    for event in collect_clip_events(clip, start, end) {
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
