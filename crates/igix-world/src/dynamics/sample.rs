//! Closed-form sampling of runtime poses, transforms and train travel.

use igix_core::RenderPosition;
use igix_mission::OrientationAngles;

use crate::geometry::{SceneRotation, SceneTransform};

use super::{
    CharacterBehavior, DynamicPlacement, DynamicPlacementUpdate, PatrolBehavior, PlacementBehavior,
    RotatingBehavior, SceneDynamics, TurretBehavior, VehicleBehavior,
};

/// Maximum distance in metres at which stationary characters aim toward the viewer.
const LOOK_AIM_RANGE: f32 = 12.0;

impl SceneDynamics {
    /// Samples every dynamic placement transform and character pose at one time.
    #[must_use]
    pub fn sample(&self, time_seconds: f32, viewer: RenderPosition) -> Vec<DynamicPlacementUpdate> {
        let time = if time_seconds.is_finite() {
            time_seconds.max(0.0)
        } else {
            0.0
        };
        let mut updates = Vec::with_capacity(self.placements.len());

        for placement in &self.placements {
            if let Some(update) = self.sample_placement(placement, time, viewer) {
                updates.push(update);
            }
        }

        append_train_updates(self, time, &mut updates);
        updates.sort_by_key(|update| update.placement_index);

        updates
    }

    /// Samples one non-train dynamic placement.
    fn sample_placement(
        &self,
        placement: &DynamicPlacement,
        time: f32,
        viewer: RenderPosition,
    ) -> Option<DynamicPlacementUpdate> {
        match &placement.behavior {
            PlacementBehavior::Character {
                behavior: character,
            } => Some(self.sample_character(placement, character, time, viewer)),
            PlacementBehavior::Vehicle { behavior: vehicle } => {
                Some(sample_vehicle(placement, vehicle, time))
            }
            PlacementBehavior::Rotating { behavior: rotating } => {
                Some(sample_rotating(placement, rotating, time))
            }
            PlacementBehavior::Turret { behavior: turret } => {
                Some(sample_turret(placement, turret, viewer))
            }
            PlacementBehavior::Train => None,
        }
    }

    /// Samples one skinned character's transform and posed section vertices.
    fn sample_character(
        &self,
        placement: &DynamicPlacement,
        character: &CharacterBehavior,
        time: f32,
        viewer: RenderPosition,
    ) -> DynamicPlacementUpdate {
        let transform = character_transform(placement, character, time, viewer);
        let (sections, section_normals) = self
            .skins
            .get(character.mesh_index)
            .and_then(Option::as_ref)
            .and_then(|skin| {
                self.animation_sets
                    .get(character.skeleton_index)
                    .map(|set| {
                        skin.pose_sections_and_normals(
                            set,
                            character.clip_id,
                            time + character.phase,
                        )
                    })
            })
            .unwrap_or_default();

        DynamicPlacementUpdate {
            placement_index: placement.placement_index,
            transform,
            sections,
            section_normals,
        }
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

/// Computes ping-pong forward translation and facing for one patrol.
fn patrol_transform(initial: SceneTransform, patrol: &PatrolBehavior, time: f32) -> SceneTransform {
    let half = patrol.half_length.max(1.0e-4);
    let cycle = 4.0 * half;
    let distance = (time * patrol.speed).rem_euclid(cycle);
    let (offset, direction) = if distance < half {
        (distance, 1.0)
    } else if distance < 3.0 * half {
        (2.0 * half - distance, -1.0)
    } else {
        (distance - cycle, 1.0)
    };
    let mut translation = initial.translation;

    translation.x += patrol.forward_x * offset;
    translation.z += patrol.forward_z * offset;

    SceneTransform {
        translation,
        rotation: SceneDynamics::yaw_for_direction(
            patrol.forward_x * direction,
            patrol.forward_z * direction,
        ),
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
