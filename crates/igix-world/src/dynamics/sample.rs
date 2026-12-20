//! Closed-form sampling of runtime poses, transforms and train travel.

use std::collections::HashMap;

use igix_core::{RawPosition, RenderPosition};
use igix_mission::OrientationAngles;

use crate::geometry::{SceneRotation, SceneTransform};
use crate::model::{AnimationClip, RawVector, clip_local_time, collect_clip_events};

use super::{
    AnimationEventDescriptor, CharacterBehavior, CharacterOverride, DynamicPlacement,
    DynamicPlacementUpdate, PatrolBehavior, PlacementBehavior, RotatingBehavior, SceneDynamics,
    TurretBehavior, VehicleBehavior,
};

/// Maximum distance in metres at which stationary characters aim toward the viewer.
const LOOK_AIM_RANGE: f32 = 12.0;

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
        let previous = super::attachment::finite_time(previous_time_seconds);
        let time = super::attachment::finite_time(time_seconds);
        let mut updates = Vec::with_capacity(self.placements.len());

        for placement in &self.placements {
            let character_override = clip_overrides.get(&placement.placement_index);
            let update = match &placement.behavior {
                PlacementBehavior::Character { behavior } => Some(self.sample_character(
                    placement,
                    behavior,
                    previous,
                    time,
                    viewer,
                    character_override,
                )),
                PlacementBehavior::Vehicle { behavior } => {
                    Some(sample_vehicle(placement, behavior, time))
                }
                PlacementBehavior::Rotating { behavior } => {
                    Some(sample_rotating(placement, behavior, time))
                }
                PlacementBehavior::Turret { behavior } => {
                    Some(sample_turret(placement, behavior, viewer))
                }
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
    fn sample_character(
        &self,
        placement: &DynamicPlacement,
        character: &CharacterBehavior,
        previous: f32,
        time: f32,
        viewer: RenderPosition,
        character_override: Option<&CharacterOverride>,
    ) -> DynamicPlacementUpdate {
        let mut transform = character_transform(placement, character, time, viewer);

        if let Some(character_override) = character_override {
            super::attachment::apply_character_override(&mut transform, character_override);
        }

        let set = self.animation_sets.get(character.skeleton_index);
        let clip_id = character_override
            .and_then(|override_state| override_state.clip_id)
            .filter(|clip_id| set.is_some_and(|set| set.clip(*clip_id).is_some()))
            .unwrap_or(character.clip_id);
        let (sections, section_normals) = self
            .skins
            .get(character.mesh_index)
            .and_then(Option::as_ref)
            .and_then(|skin| {
                set.map(|set| {
                    skin.pose_sections_and_normals_anchored(set, clip_id, time + character.phase)
                })
            })
            .unwrap_or_default();
        let animation_events = set
            .and_then(|set| set.clip(clip_id))
            .map_or_else(Vec::new, |clip| {
                collect_character_events(placement, character, clip, previous, time, transform)
            });

        DynamicPlacementUpdate {
            placement_index: placement.placement_index,
            transform,
            sections,
            section_normals,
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

/// Computes a character's patrol or look-aim transform.
fn character_transform(
    placement: &DynamicPlacement,
    character: &CharacterBehavior,
    time: f32,
    viewer: RenderPosition,
) -> SceneTransform {
    if let Some(patrol) = &character.patrol {
        return patrol_transform(placement.initial, patrol, time);
    }

    if character.look_aim
        && let Some(rotation) = look_aim_rotation(placement.initial.translation, viewer)
    {
        return SceneTransform {
            translation: placement.initial.translation,
            rotation,
        };
    }

    placement.initial
}

/// Computes cyclic authored-waypoint translation and facing for one patrol.
fn patrol_transform(initial: SceneTransform, patrol: &PatrolBehavior, time: f32) -> SceneTransform {
    if patrol.legs.is_empty() {
        return initial;
    }

    let mut cycle_time = 0.0_f32;

    for leg in &patrol.legs {
        cycle_time += leg_duration(leg);
    }

    if cycle_time <= f32::EPSILON {
        return SceneTransform {
            translation: patrol.legs[0].start,
            rotation: initial.rotation,
        };
    }

    let mut phase = time.max(0.0).rem_euclid(cycle_time);

    for leg in &patrol.legs {
        let duration = leg_duration(leg);

        if phase <= duration || duration <= f32::EPSILON {
            let fraction = if duration > f32::EPSILON {
                (phase / duration).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let translation = lerp_position(leg.start, leg.end, fraction);
            let dx = leg.end.x - leg.start.x;
            let dz = leg.end.z - leg.start.z;
            let rotation = if dx.hypot(dz) > 1.0e-4 {
                SceneDynamics::yaw_for_direction(dx, dz)
            } else {
                initial.rotation
            };

            return SceneTransform {
                translation,
                rotation,
            };
        }

        phase -= duration;
    }

    SceneTransform {
        translation: patrol.legs[0].start,
        rotation: initial.rotation,
    }
}

/// Returns one leg's travel duration in seconds, guarding zero speed.
fn leg_duration(leg: &crate::dynamics::PatrolLeg) -> f32 {
    let dx = leg.end.x - leg.start.x;
    let dy = leg.end.y - leg.start.y;
    let dz = leg.end.z - leg.start.z;
    let length = (dx * dx + dy * dy + dz * dz).sqrt();
    let speed = leg.speed.max(1.0e-4);

    length / speed
}

/// Linearly interpolates two render-local positions.
fn lerp_position(start: RenderPosition, end: RenderPosition, fraction: f32) -> RenderPosition {
    RenderPosition {
        x: start.x + (end.x - start.x) * fraction,
        y: start.y + (end.y - start.y) * fraction,
        z: start.z + (end.z - start.z) * fraction,
    }
}

/// Computes a yaw rotation aiming at the viewer when inside the look range.
fn look_aim_rotation(position: RenderPosition, viewer: RenderPosition) -> Option<SceneRotation> {
    let delta_x = viewer.x - position.x;
    let delta_z = viewer.z - position.z;
    let distance = delta_x.hypot(delta_z);

    if distance <= 1.0e-4 || distance > LOOK_AIM_RANGE {
        return None;
    }

    Some(SceneDynamics::yaw_for_direction(delta_x, delta_z))
}

/// Computes linear vehicle motion along the initial forward axis.
fn sample_vehicle(
    placement: &DynamicPlacement,
    vehicle: &VehicleBehavior,
    time: f32,
) -> DynamicPlacementUpdate {
    let mut transform = placement.initial;
    let distance = vehicle.speed * time;

    transform.translation.x += vehicle.forward_x * distance;
    transform.translation.z += vehicle.forward_z * distance;

    placement_update(placement.placement_index, transform)
}

/// Builds one transform-only dynamic placement update.
fn placement_update(placement_index: usize, transform: SceneTransform) -> DynamicPlacementUpdate {
    DynamicPlacementUpdate {
        placement_index,
        transform,
        sections: Vec::new(),
        section_normals: Vec::new(),
        animation_events: Vec::new(),
    }
}

/// Computes rotating-object orientation from angular velocity and acceleration.
fn sample_rotating(
    placement: &DynamicPlacement,
    rotating: &RotatingBehavior,
    time: f32,
) -> DynamicPlacementUpdate {
    let (ax, ay, az) = angular_displacement(rotating, time);
    let delta = SceneRotation::from_raw_angles(OrientationAngles {
        first: ax.to_radians(),
        second: ay.to_radians(),
        third: az.to_radians(),
    });
    let rotation = placement.initial.rotation.combined(delta);

    placement_update(
        placement.placement_index,
        SceneTransform {
            translation: placement.initial.translation,
            rotation,
        },
    )
}

/// Integrates one rotating object's three angular displacement components.
fn angular_displacement(rotating: &RotatingBehavior, time: f32) -> (f32, f32, f32) {
    let half = 0.5 * time * time;

    (
        rotating.velocity.x * time + rotating.acceleration.x * half,
        rotating.velocity.y * time + rotating.acceleration.y * half,
        rotating.velocity.z * time + rotating.acceleration.z * half,
    )
}

/// Computes clamped turret yaw toward the viewer.
fn sample_turret(
    placement: &DynamicPlacement,
    turret: &TurretBehavior,
    viewer: RenderPosition,
) -> DynamicPlacementUpdate {
    let mut rotation = placement.initial.rotation;
    let delta_x = viewer.x - placement.initial.translation.x;
    let delta_z = viewer.z - placement.initial.translation.z;

    if delta_x.hypot(delta_z) > 1.0e-4 && turret.yaw_limit > 0.0 {
        let target_yaw = (-delta_z).atan2(delta_x);
        let delta =
            wrap_angle(target_yaw - turret.initial_yaw).clamp(-turret.yaw_limit, turret.yaw_limit);
        let turn = SceneRotation::from_raw_angles(OrientationAngles {
            first: 0.0,
            second: 0.0,
            third: delta,
        });

        rotation = turn.combined(placement.initial.rotation);
    }

    placement_update(
        placement.placement_index,
        SceneTransform {
            translation: placement.initial.translation,
            rotation,
        },
    )
}

/// Wraps one angle into the `-pi..=pi` interval.
fn wrap_angle(angle: f32) -> f32 {
    let wrapped = angle.rem_euclid(std::f32::consts::TAU);

    if wrapped > std::f32::consts::PI {
        wrapped - std::f32::consts::TAU
    } else {
        wrapped
    }
}

/// Appends sampled train car transforms to one frame update list.
fn append_train_updates(
    dynamics: &SceneDynamics,
    time: f32,
    updates: &mut Vec<DynamicPlacementUpdate>,
) {
    for binding in &dynamics.trains {
        for (sample, &placement_index) in binding
            .plan
            .sample(time)
            .into_iter()
            .zip(&binding.placement_indices)
        {
            let _ = sample.raw_task_index;

            updates.push(placement_update(placement_index, sample.transform));
        }
    }
}
