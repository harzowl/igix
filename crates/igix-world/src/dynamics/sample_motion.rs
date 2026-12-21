//! Motion helpers for runtime sampling: patrol, look-aim, vehicles, turrets and trains.

use igix_core::RenderPosition;
use igix_mission::OrientationAngles;

use crate::geometry::{SceneRotation, SceneTransform};

use super::{
    CharacterBehavior, DynamicPlacement, DynamicPlacementUpdate, PatrolBehavior, RotatingBehavior,
    SceneDynamics, TurretBehavior, VehicleBehavior,
};

/// Maximum distance in metres at which stationary characters aim toward the viewer.
const LOOK_AIM_RANGE: f32 = 12.0;

impl DynamicPlacement {
    /// Computes a character's patrol or look-aim transform.
    pub(super) fn character_transform(
        &self,
        character: &CharacterBehavior,
        time: f32,
        viewer: RenderPosition,
    ) -> SceneTransform {
        if let Some(patrol) = &character.patrol {
            return patrol_transform(self.initial, patrol, time);
        }

        if character.look_aim
            && let Some(rotation) = look_aim_rotation(self.initial.translation, viewer)
        {
            return SceneTransform {
                translation: self.initial.translation,
                rotation,
            };
        }

        self.initial
    }
}

/// Computes cyclic authored-waypoint translation and facing for one patrol.
fn patrol_transform(initial: SceneTransform, patrol: &PatrolBehavior, time: f32) -> SceneTransform {
    if patrol.legs.is_empty() {
        return initial;
    }

    let cycle_time = patrol_cycle_time(&patrol.legs);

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
            return patrol_leg_transform(initial, leg, phase);
        }

        phase -= duration;
    }

    SceneTransform {
        translation: patrol.legs[0].start,
        rotation: initial.rotation,
    }
}

/// Sums the cyclic travel duration of all authored patrol legs.
fn patrol_cycle_time(legs: &[crate::dynamics::PatrolLeg]) -> f32 {
    let mut cycle_time = 0.0_f32;

    for leg in legs {
        cycle_time += leg_duration(leg);
    }

    cycle_time
}

/// Computes one patrol leg's interpolated translation and facing at a phase.
fn patrol_leg_transform(
    initial: SceneTransform,
    leg: &crate::dynamics::PatrolLeg,
    phase: f32,
) -> SceneTransform {
    let duration = leg_duration(leg);
    let fraction = if duration > f32::EPSILON {
        (phase / duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let translation = lerp_position(leg.start, leg.end, fraction);
    let dx = leg.end.x - leg.start.x;
    let dz = leg.end.z - leg.start.z;
    let rotation = if dx.hypot(dz) > 1.0e-4 {
        SceneRotation::yaw_for_direction(dx, dz)
    } else {
        initial.rotation
    };

    SceneTransform {
        translation,
        rotation,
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

    Some(SceneRotation::yaw_for_direction(delta_x, delta_z))
}

impl DynamicPlacement {
    /// Computes linear vehicle motion along the initial forward axis.
    pub(super) fn sample_vehicle(
        &self,
        vehicle: &VehicleBehavior,
        time: f32,
    ) -> DynamicPlacementUpdate {
        let mut transform = self.initial;
        let distance = vehicle.speed * time;

        transform.translation.x += vehicle.forward_x * distance;
        transform.translation.z += vehicle.forward_z * distance;

        DynamicPlacementUpdate::builder()
            .placement_index(self.placement_index)
            .transform(transform)
            .build()
    }

    /// Computes rotating-object orientation from angular velocity and acceleration.
    pub(super) fn sample_rotating(
        &self,
        rotating: &RotatingBehavior,
        time: f32,
    ) -> DynamicPlacementUpdate {
        let angular = angular_displacement(rotating, time);
        let delta = SceneRotation::from_raw_angles(OrientationAngles {
            first: angular.x.to_radians(),
            second: angular.y.to_radians(),
            third: angular.z.to_radians(),
        });
        let rotation = self.initial.rotation.combined(delta);

        self.update_for_rotation(rotation)
    }

    /// Builds one placement update keeping the initial translation and facing.
    fn update_for_rotation(&self, rotation: SceneRotation) -> DynamicPlacementUpdate {
        DynamicPlacementUpdate::builder()
            .placement_index(self.placement_index)
            .transform(SceneTransform {
                translation: self.initial.translation,
                rotation,
            })
            .build()
    }
}

/// Three raw-axis angular displacement components in degrees.
#[derive(Debug, Clone, Copy)]
struct AngularDisplacement {
    /// Displacement about raw X in degrees.
    x: f32,

    /// Displacement about raw Y in degrees.
    y: f32,

    /// Displacement about raw Z in degrees.
    z: f32,
}

/// Integrates one rotating object's three angular displacement components.
fn angular_displacement(rotating: &RotatingBehavior, time: f32) -> AngularDisplacement {
    let half = 0.5 * time * time;

    AngularDisplacement {
        x: rotating.velocity.x * time + rotating.acceleration.x * half,
        y: rotating.velocity.y * time + rotating.acceleration.y * half,
        z: rotating.velocity.z * time + rotating.acceleration.z * half,
    }
}

impl DynamicPlacement {
    /// Computes clamped turret yaw toward the viewer.
    pub(super) fn sample_turret(
        &self,
        turret: &TurretBehavior,
        viewer: RenderPosition,
    ) -> DynamicPlacementUpdate {
        let mut rotation = self.initial.rotation;
        let delta_x = viewer.x - self.initial.translation.x;
        let delta_z = viewer.z - self.initial.translation.z;

        if delta_x.hypot(delta_z) > 1.0e-4 && turret.yaw_limit > 0.0 {
            let target_yaw = (-delta_z).atan2(delta_x);
            let delta = wrap_angle(target_yaw - turret.initial_yaw)
                .clamp(-turret.yaw_limit, turret.yaw_limit);
            let turn = SceneRotation::from_raw_angles(OrientationAngles::yaw(delta));

            rotation = turn.combined(self.initial.rotation);
        }

        self.update_for_rotation(rotation)
    }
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

impl SceneDynamics {
    /// Appends sampled train car transforms to one frame update list.
    pub(super) fn append_train_updates(
        &self,
        time: f32,
        updates: &mut Vec<DynamicPlacementUpdate>,
    ) {
        for binding in &self.trains {
            for (sample, &placement_index) in binding
                .plan
                .sample(time)
                .into_iter()
                .zip(&binding.placement_indices)
            {
                let _ = sample.raw_task_index;

                updates.push(
                    DynamicPlacementUpdate::builder()
                        .placement_index(placement_index)
                        .transform(sample.transform)
                        .build(),
                );
            }
        }
    }
}
