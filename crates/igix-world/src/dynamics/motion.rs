//! Vehicle, rotating-object, turret and train runtime descriptors.

use igix_mission::{StaticModelKind, StaticModelMotion, TurretMotion, VehicleMotion};

use crate::geometry::SceneTransform;
use crate::model::{ModelLoad, ModelPlacement, PlacementKind};

use super::{
    DynamicPlacement, PlacementBehavior, RotatingBehavior, TrainBinding, TurretBehavior,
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
    let Some((forward_x, forward_z)) = super::forward_axes(initial) else {
        return;
    };

    dynamic.push(DynamicPlacement {
        placement_index,
        raw_task_index,
        kind: placement_kind,
        initial,
        behavior: PlacementBehavior::Vehicle {
            behavior: VehicleBehavior {
                forward_x,
                forward_z,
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
    let Some((forward_x, forward_z)) = super::forward_axes(initial) else {
        return;
    };
    let initial_yaw = (-forward_z).atan2(forward_x);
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

/// Binds train consist plans to final sorted car placement indices.
pub(super) fn append_trains(
    dynamic: &mut Vec<DynamicPlacement>,
    models: &ModelLoad,
    placements: &[ModelPlacement],
) -> Vec<TrainBinding> {
    let mut bindings = Vec::new();

    for plan in &models.train_plans {
        let Some(indices) = train_indices(plan.raw_task_indices(), placements) else {
            continue;
        };

        for &placement_index in &indices {
            dynamic.push(DynamicPlacement {
                placement_index,
                raw_task_index: placements[placement_index].raw_task_index,
                kind: PlacementKind::Train,
                initial: placements[placement_index].transform,
                behavior: PlacementBehavior::Train,
            });
        }

        bindings.push(TrainBinding {
            plan: plan.clone(),
            placement_indices: indices,
        });
    }

    bindings
}

/// Resolves every raw task index in one consist to a train placement index.
fn train_indices(raw_indices: &[usize], placements: &[ModelPlacement]) -> Option<Vec<usize>> {
    let mut indices = Vec::with_capacity(raw_indices.len());

    for &raw_task_index in raw_indices {
        let index = placements.iter().position(|placement| {
            placement.raw_task_index == raw_task_index && placement.kind == PlacementKind::Train
        })?;

        indices.push(index);
    }

    Some(indices)
}

/// Reports whether any component of one motion vector is non-zero.
fn has_axes(axes: igix_mission::MotionAxes) -> bool {
    axes.x != 0.0 || axes.y != 0.0 || axes.z != 0.0
}
