//! Vehicle, rotating-object, turret and train runtime descriptors.

use igix_mission::{StaticModelKind, StaticModelMotion, TurretMotion, VehicleMotion};

use crate::geometry::SceneTransform;

use super::{
    DynamicPlacement, ForwardAxes, PlacementBehavior, RotatingBehavior, TurretBehavior,
    VehicleBehavior,
};

/// Metres per second of forward travel per unit of authored vehicle thrust.
pub(super) const VEHICLE_SPEED_PER_THRUST: f32 = 2.0;

/// Appends motion for one non-character static model record.
pub(super) fn append_static_motion(
    dynamic: &mut Vec<DynamicPlacement>,
    placement_index: usize,
    raw_task_index: usize,
    placement_kind: crate::model::PlacementKind,
    initial: SceneTransform,
    kind: StaticModelKind,
    motion: &StaticModelMotion,
) {
    match motion {
        StaticModelMotion::Vehicle { motion } => {
            append_vehicle(
                dynamic,
                placement_index,
                raw_task_index,
                placement_kind,
                initial,
                *motion,
            );
        }
        StaticModelMotion::Rotating { motion } => {
            append_rotating(
                dynamic,
                placement_index,
                raw_task_index,
                placement_kind,
                initial,
                motion,
            );
        }
        StaticModelMotion::Turret { motion } if is_turret(kind) => {
            append_turret(
                dynamic,
                placement_index,
                raw_task_index,
                placement_kind,
                initial,
                motion,
            );
        }
        _ => {}
    }
}

/// Reports whether a static model family displays a tracking turret.
fn is_turret(kind: StaticModelKind) -> bool {
    matches!(
        kind,
        StaticModelKind::StationaryGun | StaticModelKind::AiStationaryGunHolder
    )
}

/// Appends rotating-object motion when angular velocity or acceleration is nonzero.
fn append_rotating(
    dynamic: &mut Vec<DynamicPlacement>,
    placement_index: usize,
    raw_task_index: usize,
    placement_kind: crate::model::PlacementKind,
    initial: SceneTransform,
    motion: &igix_mission::RotatingObjectMotion,
) {
    if !has_axes(motion.velocity) && !has_axes(motion.acceleration) {
        return;
    }

    let behavior = RotatingBehavior {
        velocity: motion.velocity,
        acceleration: motion.acceleration,
    };

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index,
        kind: placement_kind,
        initial,
        behavior: PlacementBehavior::Rotating { behavior },
    });
}

/// Appends forward-driven vehicle motion for nonzero thrust.
fn append_vehicle(
    dynamic: &mut Vec<DynamicPlacement>,
    placement_index: usize,
    raw_task_index: usize,
    placement_kind: crate::model::PlacementKind,
    initial: SceneTransform,
    vehicle: VehicleMotion,
) {
    let speed = vehicle.original_thrust * VEHICLE_SPEED_PER_THRUST;
    let Some(axes) = ForwardAxes::from_transform(initial) else {
        return;
    };

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index,
        kind: placement_kind,
        initial,
        behavior: PlacementBehavior::Vehicle {
            behavior: VehicleBehavior {
                forward_x: axes.x,
                forward_z: axes.z,
                speed,
            },
        },
    });
}

/// Appends turret look tracking for a gun or gun-holder placement.
fn append_turret(
    dynamic: &mut Vec<DynamicPlacement>,
    placement_index: usize,
    raw_task_index: usize,
    placement_kind: crate::model::PlacementKind,
    initial: SceneTransform,
    turret: &TurretMotion,
) {
    let Some(axes) = ForwardAxes::from_transform(initial) else {
        return;
    };
    let initial_yaw = (-axes.z).atan2(axes.x);
    let yaw_limit = turret
        .max_sideways_degrees
        .abs()
        .to_radians()
        .min(std::f32::consts::PI);

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index,
        kind: placement_kind,
        initial,
        behavior: PlacementBehavior::Turret {
            behavior: TurretBehavior {
                initial_yaw,
                yaw_limit,
            },
        },
    });
}

/// Reports whether any component of one motion vector is non-zero.
fn has_axes(axes: igix_mission::MotionAxes) -> bool {
    axes.x != 0.0 || axes.y != 0.0 || axes.z != 0.0
}
