//! Loaded CarDoor and HeliDoor attachment kinematics.

use igix_core::RenderPosition;
use igix_mission::MagicObjectParameters;

use crate::geometry::{RawAxis, SceneRotation, SceneTransform};

use super::vehicle_runtime::SIMULATION_HZ;

/// Family of an animated vehicle door attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleDoorKind {
    /// Car door rotating around a raw model axis.
    Car,

    /// Helicopter door translating along a raw model axis.
    Heli,
}

/// Live state for one loaded vehicle door attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleDoorState {
    /// Attachment placement index.
    pub placement_index: usize,

    /// Placement index of the owning vehicle root.
    pub parent_placement_index: usize,

    /// Raw mission task index owning the vehicle and door.
    pub raw_task_index: usize,

    /// Door family selecting angular or linear travel.
    pub kind: VehicleDoorKind,

    /// Authored raw axis selector (`0` X, `1` Y, `2` Z).
    pub axis: i32,

    /// Whether the owning vehicle's `Open door` expression is active.
    pub open: bool,

    /// Current angle in radians for cars or travel in metres for helicopters.
    pub current: f32,

    /// Open target angle in radians or travel in metres.
    pub target: f32,

    /// Per-30-Hz-tick travel magnitude in radians or metres.
    pub speed_per_tick: f32,
}

/// Immutable authored kinematics for one vehicle door attachment.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum VehicleDoorConfig {
    /// Car door rotating around its hinge axis.
    Car {
        /// Raw model axis selector.
        axis: RawAxis,

        /// Angular step in radians per 30 Hz tick.
        step_radians_per_tick: f32,

        /// Open target angle in radians.
        open_angle_radians: f32,
    },

    /// Helicopter door sliding along one raw model axis.
    Heli {
        /// Raw model axis selector.
        axis: RawAxis,

        /// Linear step in metres per 30 Hz tick.
        step_metres_per_tick: f32,

        /// Open target travel in metres.
        distance_metres: f32,
    },
}

impl VehicleDoorConfig {
    /// Converts one validated magic-object behavior into door kinematics.
    ///
    /// Returns `None` for other magic-object families.
    pub(super) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        match behavior {
            MagicObjectParameters::CarDoor {
                axis,
                speed,
                open_angle_degrees,
            } if *speed > 0.0 && speed.is_finite() => Some(Self::Car {
                axis: RawAxis::from_selector(*axis)?,
                step_radians_per_tick: speed.to_radians() / SIMULATION_HZ,
                open_angle_radians: open_angle_degrees.to_radians(),
            }),
            MagicObjectParameters::HeliDoor {
                mode,
                speed,
                distance_metres,
            } if *speed > 0.0 && speed.is_finite() => Some(Self::Heli {
                axis: RawAxis::from_selector(*mode)?,
                step_metres_per_tick: speed / SIMULATION_HZ,
                distance_metres: *distance_metres,
            }),
            _ => None,
        }
    }

    /// Returns the door family for state snapshots.
    pub(super) fn kind(&self) -> VehicleDoorKind {
        match self {
            Self::Car { .. } => VehicleDoorKind::Car,
            Self::Heli { .. } => VehicleDoorKind::Heli,
        }
    }

    /// Returns the authored raw axis selector.
    pub(super) fn axis(&self) -> i32 {
        match self {
            Self::Car { axis, .. } | Self::Heli { axis, .. } => axis.selector(),
        }
    }

    /// Returns the per-tick travel magnitude.
    pub(super) fn speed_per_tick(&self) -> f32 {
        match self {
            Self::Car {
                step_radians_per_tick,
                ..
            } => *step_radians_per_tick,
            Self::Heli {
                step_metres_per_tick,
                ..
            } => *step_metres_per_tick,
        }
    }

    /// Returns the fully open target value.
    pub(super) fn target(&self) -> f32 {
        match self {
            Self::Car {
                open_angle_radians, ..
            } => *open_angle_radians,
            Self::Heli {
                distance_metres, ..
            } => *distance_metres,
        }
    }

    /// Applies the current scalar travel to one parent-local attachment pose.
    pub(super) fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        value: f32,
    ) -> SceneTransform {
        match self {
            Self::Car { axis, .. } => SceneTransform {
                translation,
                rotation: axis.rotation(value).combined(rotation),
            },
            Self::Heli { axis, .. } => {
                let offset = axis.translation(value);

                SceneTransform {
                    translation: RenderPosition::new(
                        translation.x + offset.x,
                        translation.y + offset.y,
                        translation.z + offset.z,
                    ),
                    rotation,
                }
            }
        }
    }
}

/// Mutable per-attachment door travel state advanced at 30 Hz.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DoorState {
    /// Authored door kinematics.
    config: VehicleDoorConfig,

    /// Current scalar travel in radians or metres.
    current: f32,

    /// Previous fixed-tick scalar travel for render interpolation.
    previous: f32,

    /// Whether the vehicle `Open door` gate is currently active.
    open: bool,
}

impl DoorState {
    /// Builds closed door state from one loaded configuration.
    pub(super) fn new(config: VehicleDoorConfig) -> Self {
        Self {
            config,
            current: 0.0,
            previous: 0.0,
            open: false,
        }
    }

    /// Restores the authored closed pose and clears the live gate.
    pub(super) fn reset(&mut self) {
        self.current = 0.0;
        self.previous = 0.0;
        self.open = false;
    }

    /// Applies one live vehicle `Open door` gate.
    pub(super) fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// Advances one 30 Hz door callback tick toward open or closed.
    pub(super) fn advance_tick(&mut self) {
        self.previous = self.current;

        let step = self.config.speed_per_tick();
        let target = if self.open { self.config.target() } else { 0.0 };

        if self.current < target {
            self.current = (self.current + step).min(target);
        } else if self.current > target {
            self.current = (self.current - step).max(target);
        }
    }

    /// Returns the render-interpolated scalar travel.
    pub(super) fn interpolated(&self, alpha: f32) -> f32 {
        let alpha = alpha.clamp(0.0, 1.0);

        self.previous + (self.current - self.previous) * alpha
    }

    /// Applies render-interpolated travel to one parent-local attachment pose.
    pub(super) fn local_pose(
        &self,
        translation: RenderPosition,
        rotation: SceneRotation,
        alpha: f32,
    ) -> SceneTransform {
        self.config
            .local_pose(translation, rotation, self.interpolated(alpha))
    }

    /// Builds one public state snapshot for this door attachment.
    pub(super) fn snapshot(
        &self,
        placement_index: usize,
        parent_placement_index: usize,
        raw_task_index: usize,
    ) -> VehicleDoorState {
        VehicleDoorState {
            placement_index,
            parent_placement_index,
            raw_task_index,
            kind: self.config.kind(),
            axis: self.config.axis(),
            open: self.open,
            current: self.current,
            target: self.config.target(),
            speed_per_tick: self.config.speed_per_tick(),
        }
    }
}
