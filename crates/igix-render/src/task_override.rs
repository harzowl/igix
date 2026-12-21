//! Script-driven dynamic task inputs overriding closed-form placement motion.

use std::collections::HashMap;

use bevy::prelude::Resource;
use igix_core::RenderPosition;
use igix_world::{
    DynamicPlacementUpdate, PlacementKind, SceneDirection, SceneDynamics, SceneRotation,
    SceneTransform,
};

/// One animated task parameter block targeting a mission task.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimTaskOverrideInput {
    /// Raw mission task index of the linked target task.
    pub raw_task_index: usize,

    /// Whether the owning `AnimTask` currently runs.
    pub running: bool,

    /// Current parameter block indexed by authored `AnimData` parameter code.
    pub parameters: Vec<f32>,
}

/// Per-frame animated task inputs published by gameplay to the renderer.
#[derive(Resource, Debug, Clone, Default)]
pub struct DynamicTaskOverrides {
    /// Active target inputs in publication order.
    inputs: Vec<AnimTaskOverrideInput>,
}

impl DynamicTaskOverrides {
    /// Replaces all published animated task inputs.
    pub fn replace(&mut self, inputs: Vec<AnimTaskOverrideInput>) {
        self.inputs = inputs;
    }

    /// Returns the latest published animated task inputs.
    #[must_use]
    pub fn inputs(&self) -> &[AnimTaskOverrideInput] {
        &self.inputs
    }
}

/// Integrating transform delta for one animated mission task target.
#[derive(Debug, Clone, PartialEq)]
struct AnimTaskDriverState {
    /// Translation delta relative to the placement initial transform.
    translation: RenderPosition,

    /// Rotation delta relative to the placement initial transform.
    rotation: SceneRotation,
}

impl Default for AnimTaskDriverState {
    fn default() -> Self {
        Self {
            translation: RenderPosition {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: SceneRotation::identity(),
        }
    }
}

/// Integrated scripted pose state keyed by raw target task index.
#[derive(Debug, Clone, Default)]
pub(crate) struct AnimTaskDriverSet {
    /// Per-target integrated translation and rotation deltas.
    drivers: HashMap<usize, AnimTaskDriverState>,
}

/// Parameter slot group driving one vehicle family.
struct VehicleParameterSlots {
    /// Steering or pitch rotation slot.
    first_rotation: usize,

    /// Second rotation slot.
    second_rotation: usize,

    /// Third rotation slot.
    third_rotation: usize,

    /// Thrust magnitude slot.
    thrust: usize,

    /// Brake toggle slot.
    brake: usize,
}

/// Car steering, thrust and brake parameter slots.
const CAR_SLOTS: VehicleParameterSlots = VehicleParameterSlots {
    first_rotation: 0,
    second_rotation: 0,
    third_rotation: 0,
    thrust: 1,
    brake: 3,
};

/// Helicopter yaw, pitch, roll, thrust and brake parameter slots.
const HELI_SLOTS: VehicleParameterSlots = VehicleParameterSlots {
    first_rotation: 0,
    second_rotation: 1,
    third_rotation: 2,
    thrust: 3,
    brake: 3,
};

/// Plane yaw, pitch, roll, thrust and brake parameter slots.
const PLANE_SLOTS: VehicleParameterSlots = VehicleParameterSlots {
    first_rotation: 0,
    second_rotation: 1,
    third_rotation: 2,
    thrust: 3,
    brake: 7,
};

/// Train thrust parameter slot.
const TRAIN_THRUST_SLOT: usize = 0;

/// Brake values above this threshold stop vehicle thrust.
const BRAKE_THRESHOLD: f32 = 0.5;

/// Clamp for finite per-frame animation integration deltas.
const MAX_ANIM_TASK_DELTA_SECONDS: f32 = 0.25;

impl AnimTaskDriverSet {
    /// Applies scripted animated-task transforms over sampled closed-form poses.
    pub(crate) fn apply(
        &mut self,
        updates: &mut Vec<DynamicPlacementUpdate>,
        dynamics: &SceneDynamics,
        inputs: &[AnimTaskOverrideInput],
        delta_seconds: f32,
    ) {
        for input in inputs {
            self.apply_target(updates, dynamics, input, delta_seconds);
        }

        if !inputs.is_empty() {
            updates.sort_by_key(|update| update.placement_index);
        }
    }

    /// Applies one target input to every coupled placement it owns.
    fn apply_target(
        &mut self,
        updates: &mut Vec<DynamicPlacementUpdate>,
        dynamics: &SceneDynamics,
        input: &AnimTaskOverrideInput,
        delta_seconds: f32,
    ) {
        let placement_indices = dynamics.coupled_placement_indices(input.raw_task_index);
        let Some(&first_index) = placement_indices.first() else {
            return;
        };
        let Some(kind) = dynamics.placement_kind(first_index) else {
            return;
        };
        let Some(initial) = dynamics.initial_transform(first_index) else {
            return;
        };
        let driver = self.drivers.entry(input.raw_task_index).or_default();

        integrate_anim_driver(driver, initial, kind, input, delta_seconds);

        for &placement_index in &placement_indices {
            let Some(base) = dynamics.initial_transform(placement_index) else {
                continue;
            };
            let transform = SceneTransform {
                translation: RenderPosition {
                    x: base.translation.x + driver.translation.x,
                    y: base.translation.y + driver.translation.y,
                    z: base.translation.z + driver.translation.z,
                },
                rotation: driver.rotation.combined(base.rotation),
            };

            set_update_transform(updates, placement_index, transform);
        }
    }
}

/// Replaces or appends one placement transform in a sorted update list.
pub(crate) fn set_update_transform(
    updates: &mut Vec<DynamicPlacementUpdate>,
    placement_index: usize,
    transform: SceneTransform,
) {
    if let Some(update) = updates
        .iter_mut()
        .find(|update| update.placement_index == placement_index)
    {
        update.transform = transform;

        return;
    }

    updates.push(
        DynamicPlacementUpdate::builder()
            .placement_index(placement_index)
            .transform(transform)
            .build(),
    );
}

/// Integrates one animated target transform delta from its current parameters.
fn integrate_anim_driver(
    driver: &mut AnimTaskDriverState,
    initial: SceneTransform,
    kind: PlacementKind,
    input: &AnimTaskOverrideInput,
    delta_seconds: f32,
) {
    if !input.running || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
        return;
    }

    let delta = delta_seconds.min(MAX_ANIM_TASK_DELTA_SECONDS);
    let parameter = |slot: usize| input.parameters.get(slot).copied().unwrap_or(0.0);

    match kind {
        PlacementKind::Car => integrate_car(driver, initial, parameter, delta),
        PlacementKind::Heli => integrate_aircraft(driver, initial, input, &HELI_SLOTS, delta),
        PlacementKind::Plane => integrate_aircraft(driver, initial, input, &PLANE_SLOTS, delta),
        PlacementKind::Train => integrate_train(driver, initial, parameter, delta),
        _ => {}
    }
}

/// Integrates one car steering and forward thrust step.
fn integrate_car(
    driver: &mut AnimTaskDriverState,
    initial: SceneTransform,
    parameter: impl Fn(usize) -> f32,
    delta: f32,
) {
    let steer = parameter(CAR_SLOTS.first_rotation);
    let thrust = thrust_with_brake(parameter, &CAR_SLOTS);

    driver.rotation = SceneRotation::around_up(steer * delta).combined(driver.rotation);
    move_driver_forward(
        driver,
        initial,
        thrust * SceneDynamics::thrust_speed_per_unit() * delta,
        false,
    );
}

/// Integrates one helicopter or plane rotation and forward thrust step.
fn integrate_aircraft(
    driver: &mut AnimTaskDriverState,
    initial: SceneTransform,
    input: &AnimTaskOverrideInput,
    slots: &VehicleParameterSlots,
    delta: f32,
) {
    let parameter = |slot: usize| input.parameters.get(slot).copied().unwrap_or(0.0);
    let thrust = thrust_with_brake(parameter, slots);
    let step = SceneRotation::from_raw_euler_degrees(
        parameter(slots.first_rotation) * delta,
        parameter(slots.second_rotation) * delta,
        parameter(slots.third_rotation) * delta,
    );

    driver.rotation = step.combined(driver.rotation);
    move_driver_forward(
        driver,
        initial,
        thrust * SceneDynamics::thrust_speed_per_unit() * delta,
        true,
    );
}

/// Integrates one train forward thrust step.
fn integrate_train(
    driver: &mut AnimTaskDriverState,
    initial: SceneTransform,
    parameter: impl Fn(usize) -> f32,
    delta: f32,
) {
    let thrust = parameter(TRAIN_THRUST_SLOT).clamp(0.0, 1.0);

    move_driver_forward(
        driver,
        initial,
        thrust * SceneDynamics::thrust_speed_per_unit() * delta,
        false,
    );
}

/// Reads clamped thrust, stopping it while the vehicle brake is applied.
fn thrust_with_brake(parameter: impl Fn(usize) -> f32, slots: &VehicleParameterSlots) -> f32 {
    if parameter(slots.brake) > BRAKE_THRESHOLD {
        0.0
    } else {
        parameter(slots.thrust).clamp(0.0, 1.0)
    }
}

/// Advances one target delta along its rotated initial forward axis.
fn move_driver_forward(
    driver: &mut AnimTaskDriverState,
    initial: SceneTransform,
    distance: f32,
    allow_vertical: bool,
) {
    if distance == 0.0 {
        return;
    }

    let base_forward = initial
        .rotation
        .rotate_direction(SceneDirection::horizontal(1.0, 0.0));
    let forward = driver.rotation.rotate_direction(base_forward);
    let length = if allow_vertical {
        (forward.x * forward.x + forward.y * forward.y + forward.z * forward.z).sqrt()
    } else {
        forward.x.hypot(forward.z)
    };

    if length <= 1.0e-5 {
        return;
    }

    let scale = distance / length;
    let y = if allow_vertical { forward.y } else { 0.0 };

    driver.translation.x += forward.x * scale;
    driver.translation.y += y * scale;
    driver.translation.z += forward.z * scale;
}
