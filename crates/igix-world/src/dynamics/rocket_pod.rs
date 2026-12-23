//! Loaded `TASKTYPE_ROCKETPOD` launch cooldown and missile runtime.

use igix_core::RenderPosition;
use igix_gameplay::player::{CollisionWorld, WorldVector};
use igix_gameplay::random::PseudoRandomState;
use igix_mission::MagicObjectParameters;

use crate::geometry::{SceneDirection, SceneRotation, SceneTransform};

use super::vehicle_runtime::SIMULATION_HZ;

/// Engine-selected model stem passed to the recovered rocket launch call.
const ROCKET_MISSILE_MODEL: &str = "700_10_1";

/// Recovered forward offset from the pod origin to the missile launch point.
const ROCKET_LAUNCH_OFFSET_METRES: f32 = 2048.0 / 4096.0;

/// Recovered half-angle acceptance limit before the pod launches a missile.
const ROCKET_HEADING_LIMIT_RADIANS: f64 = 1.3;

/// Recovered per-tick steering matrix increment from `UpdateMissileFlightPhysics`.
const ROCKET_STEERING_STEP_RADIANS: f32 = 0.026_367_187_5;

/// Recovered speed bias added to the owner speed for a launched missile.
const ROCKET_MISSILE_SPEED_BIAS_METRES_PER_SECOND: f32 = 5.0;

/// Live state for one loaded rocket pod attachment.
#[derive(Debug, Clone, PartialEq)]
pub struct RocketPodState {
    /// Placement index of the pod model.
    pub placement_index: usize,

    /// Raw mission task index owning the pod attachment.
    pub raw_task_index: usize,

    /// Remaining cooldown ticks before another launch attempt.
    pub cooldown_ticks: i32,

    /// Authored cooldown range in 30 Hz ticks.
    pub cooldown_limit_ticks: i32,

    /// Number of missiles launched by this pod since reset.
    pub launches: u32,

    /// Last target accepted by the pod, when present.
    pub last_target: Option<RenderPosition>,
}

/// One in-flight rocket-pod missile.
#[derive(Debug, Clone, PartialEq)]
pub struct RocketPodMissileState {
    /// Placement index of the launching pod.
    pub placement_index: usize,

    /// Raw mission task index owning the launching pod.
    pub raw_task_index: usize,

    /// Recovered missile model stem.
    pub model_name: String,

    /// Current missile position in render-local metres.
    pub position: RenderPosition,

    /// Current normalized missile direction.
    pub direction: RenderPosition,

    /// Target position the missile is steering toward.
    pub target: RenderPosition,

    /// Current missile speed in metres per second.
    pub speed_metres_per_second: f32,

    /// Elapsed flight ticks.
    pub age_ticks: u32,
}

/// One missile impact or target hit emitted by the rocket runtime.
#[derive(Debug, Clone, PartialEq)]
pub struct RocketPodImpact {
    /// Placement index of the launching pod.
    pub placement_index: usize,

    /// Raw mission task index owning the launching pod.
    pub raw_task_index: usize,

    /// Impact position in render-local metres.
    pub position: RenderPosition,

    /// Target that the missile was tracking.
    pub target: RenderPosition,
}

/// Validated authored configuration for one rocket pod.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RocketPodConfig {
    /// Authored cooldown range converted to 30 Hz ticks.
    cooldown_limit_ticks: i32,
}

impl RocketPodConfig {
    /// Converts one validated `TASKTYPE_ROCKETPOD` behavior.
    pub(crate) fn from_magic(behavior: &MagicObjectParameters) -> Option<Self> {
        let MagicObjectParameters::RocketPod { cooldown_seconds } = behavior else {
            return None;
        };

        if *cooldown_seconds <= 0 {
            return None;
        }

        let cooldown_limit_ticks = cooldown_seconds.checked_mul(SIMULATION_HZ as i32)?;

        Some(Self {
            cooldown_limit_ticks,
        })
    }
}

/// Owner vehicle speed supplied to one rocket-pod update tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RocketPodOwnerSpeed {
    /// Raw mission task index of the owning vehicle.
    pub(crate) raw_task_index: usize,

    /// Current owner speed magnitude in metres per second.
    pub(crate) speed_metres_per_second: f32,
}

/// Loaded rocket pod placement configuration collected at world assembly.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RocketPodDescriptor {
    /// Dynamic placement index of the pod model.
    pub(crate) placement_index: usize,

    /// Raw mission task index owning the pod and its parent vehicle.
    pub(crate) raw_task_index: usize,

    /// Authored initial placement transform.
    pub(crate) initial: SceneTransform,

    /// Validated cooldown configuration.
    pub(crate) config: RocketPodConfig,
}

/// One mutable rocket pod and its in-flight missiles.
#[derive(Debug, Clone, PartialEq)]
struct RocketPodInstance {
    /// Loaded placement configuration.
    descriptor: RocketPodDescriptor,

    /// Remaining cooldown ticks.
    cooldown_ticks: i32,

    /// Number of launches since reset.
    launches: u32,

    /// Last accepted target position.
    last_target: Option<RenderPosition>,
}

/// Runtime rocket pod collection and active missile flight states.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RocketPodRuntime {
    /// Loaded pod instances in placement order.
    pods: Vec<RocketPodInstance>,

    /// Descriptor copies retained for retry reset.
    descriptors: Vec<RocketPodDescriptor>,

    /// Active missiles flying toward their targets.
    missiles: Vec<RocketPodMissileState>,

    /// Impact events emitted since the previous drain.
    impacts: Vec<RocketPodImpact>,

    /// Seeded generator used for randomized cooldown values.
    random: PseudoRandomState,

    /// Render-local hostile target positions supplied by the host.
    targets: Vec<RenderPosition>,
}

impl Default for RocketPodRuntime {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl RocketPodRuntime {
    /// Builds runtime pod state from loaded descriptors.
    pub(crate) fn new(descriptors: &[RocketPodDescriptor]) -> Self {
        let mut random = PseudoRandomState::seeded(0);
        let pods = descriptors
            .iter()
            .cloned()
            .map(|descriptor| RocketPodInstance {
                cooldown_ticks: random.bounded(descriptor.config.cooldown_limit_ticks as u32)
                    as i32,
                descriptor,
                launches: 0,
                last_target: None,
            })
            .collect();

        Self {
            pods,
            descriptors: descriptors.to_vec(),
            missiles: Vec::new(),
            impacts: Vec::new(),
            random,
            targets: Vec::new(),
        }
    }

    /// Restores initial cooldown, clears missiles and drops pending impacts.
    pub(crate) fn reset(&mut self) {
        *self = Self::new(&self.descriptors);
    }

    /// Replaces the hostile target positions scanned by loaded rocket pods.
    pub(crate) fn set_targets(&mut self, targets: &[RenderPosition]) {
        self.targets = targets
            .iter()
            .copied()
            .filter(|target| target.x.is_finite() && target.y.is_finite() && target.z.is_finite())
            .collect();
    }

    /// Advances every pod cooldown and active missile by one 30 Hz tick.
    pub(crate) fn step(
        &mut self,
        collision: &CollisionWorld,
        owner_speeds: &[RocketPodOwnerSpeed],
    ) {
        let mut launches = Vec::new();

        for pod in &mut self.pods {
            pod.step_tick(
                &mut self.random,
                &self.targets,
                collision,
                owner_speeds,
                &mut launches,
            );
        }

        for launch in launches {
            self.missiles.push(launch);
        }

        self.step_missiles(collision);
    }

    /// Advances active missiles, steering them toward their stored target points.
    fn step_missiles(&mut self, collision: &CollisionWorld) {
        let mut remaining = Vec::with_capacity(self.missiles.len());

        for mut missile in self.missiles.drain(..) {
            missile.age_ticks = missile.age_ticks.saturating_add(1);
            steer_missile(&mut missile);

            let travel = missile.speed_metres_per_second.max(0.0) / SIMULATION_HZ;
            let start = to_world(missile.position);
            let next = offset_position(missile.position, missile.direction, travel);
            let target_distance = distance(missile.position, missile.target);

            if let Some(hit) = collision.segment_hit(start, to_world(next)) {
                let position = from_world(hit.point);

                self.impacts.push(RocketPodImpact {
                    placement_index: missile.placement_index,
                    raw_task_index: missile.raw_task_index,
                    position,
                    target: missile.target,
                });
                continue;
            }

            missile.position = next;

            if target_distance <= travel || distance(missile.position, missile.target) <= 1.0 {
                self.impacts.push(RocketPodImpact {
                    placement_index: missile.placement_index,
                    raw_task_index: missile.raw_task_index,
                    position: missile.position,
                    target: missile.target,
                });
                continue;
            }

            remaining.push(missile);
        }

        self.missiles = remaining;
    }

    /// Returns live states for every loaded rocket pod.
    #[must_use]
    pub(crate) fn states(&self) -> Vec<RocketPodState> {
        self.pods
            .iter()
            .map(|pod| RocketPodState {
                placement_index: pod.descriptor.placement_index,
                raw_task_index: pod.descriptor.raw_task_index,
                cooldown_ticks: pod.cooldown_ticks,
                cooldown_limit_ticks: pod.descriptor.config.cooldown_limit_ticks,
                launches: pod.launches,
                last_target: pod.last_target,
            })
            .collect()
    }

    /// Returns in-flight missile states.
    #[must_use]
    pub(crate) fn missile_states(&self) -> Vec<RocketPodMissileState> {
        self.missiles.clone()
    }

    /// Drains impact events emitted since the previous call.
    #[must_use]
    pub(crate) fn drain_impacts(&mut self) -> Vec<RocketPodImpact> {
        std::mem::take(&mut self.impacts)
    }
}

impl RocketPodInstance {
    /// Advances one fixed 30 Hz pod update callback tick.
    fn step_tick(
        &mut self,
        random: &mut PseudoRandomState,
        targets: &[RenderPosition],
        collision: &CollisionWorld,
        owner_speeds: &[RocketPodOwnerSpeed],
        launches: &mut Vec<RocketPodMissileState>,
    ) {
        if self.cooldown_ticks >= 0 {
            self.cooldown_ticks -= 1;

            return;
        }

        let initial = self.descriptor.initial;
        let position = initial.translation;
        let forward = forward_direction(initial.rotation);
        let right = right_direction(initial.rotation);

        for &target in targets {
            if !target_visible(position, forward, right, target, collision) {
                continue;
            }

            let launch_position = offset_position(
                position,
                direction_as_position(forward),
                ROCKET_LAUNCH_OFFSET_METRES,
            );
            let owner_speed = owner_speeds
                .iter()
                .find(|owner| owner.raw_task_index == self.descriptor.raw_task_index)
                .map_or(0.0, |owner| owner.speed_metres_per_second.abs());
            let speed = owner_speed + ROCKET_MISSILE_SPEED_BIAS_METRES_PER_SECOND;

            launches.push(RocketPodMissileState {
                placement_index: self.descriptor.placement_index,
                raw_task_index: self.descriptor.raw_task_index,
                model_name: ROCKET_MISSILE_MODEL.to_owned(),
                position: launch_position,
                direction: direction_as_position(forward),
                target,
                speed_metres_per_second: speed,
                age_ticks: 0,
            });
            self.launches = self.launches.saturating_add(1);
            self.last_target = Some(target);

            let limit = self.descriptor.config.cooldown_limit_ticks;
            self.cooldown_ticks = random.bounded(limit as u32) as i32 + limit;
            break;
        }

        self.cooldown_ticks -= 1;
    }
}

/// Reports whether one target is in the pod's forward arc and unobstructed.
fn target_visible(
    position: RenderPosition,
    forward: SceneDirection,
    right: SceneDirection,
    target: RenderPosition,
    collision: &CollisionWorld,
) -> bool {
    let delta = subtract(target, position);
    let forward_distance = delta.x * forward.x + delta.y * forward.y + delta.z * forward.z;
    let right_distance = delta.x * right.x + delta.y * right.y + delta.z * right.z;

    if forward_distance < 0.0 {
        return false;
    }

    let heading = f64::from(right_distance)
        .atan2(f64::from(forward_distance))
        .abs();

    if heading >= ROCKET_HEADING_LIMIT_RADIANS {
        return false;
    }

    !collision.segment_blocked(to_world(position), to_world(target))
}

/// Rotates one missile direction toward its target by one recovered steering step.
fn steer_missile(missile: &mut RocketPodMissileState) {
    let current = normalize(missile.direction);
    let desired = normalize(subtract(missile.target, missile.position));
    let dot =
        (current.x * desired.x + current.y * desired.y + current.z * desired.z).clamp(-1.0, 1.0);
    let angle = dot.acos();
    let step = (angle.clamp(-1.0, 1.0) * ROCKET_STEERING_STEP_RADIANS).min(angle);
    let blend = if angle > 0.0 {
        (step / angle).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let blended = normalize(RenderPosition {
        x: current.x + (desired.x - current.x) * blend,
        y: current.y + (desired.y - current.y) * blend,
        z: current.z + (desired.z - current.z) * blend,
    });

    missile.direction = blended;
}

/// Returns the horizontal forward direction for one scene rotation.
fn forward_direction(rotation: SceneRotation) -> SceneDirection {
    rotation.rotate_direction(SceneDirection::horizontal(0.0, -1.0))
}

/// Returns the horizontal right direction for one scene rotation.
fn right_direction(rotation: SceneRotation) -> SceneDirection {
    rotation.rotate_direction(SceneDirection::horizontal(1.0, 0.0))
}

/// Converts one scene direction into a render-position direction vector.
fn direction_as_position(direction: SceneDirection) -> RenderPosition {
    RenderPosition {
        x: direction.x,
        y: direction.y,
        z: direction.z,
    }
}

/// Subtracts two render-local positions.
fn subtract(left: RenderPosition, right: RenderPosition) -> RenderPosition {
    RenderPosition {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

/// Scales and offsets one position along a normalized direction.
fn offset_position(
    position: RenderPosition,
    direction: RenderPosition,
    distance: f32,
) -> RenderPosition {
    RenderPosition {
        x: position.x + direction.x * distance,
        y: position.y + direction.y * distance,
        z: position.z + direction.z * distance,
    }
}

/// Normalizes a render-local direction while returning the input for zero vectors.
fn normalize(direction: RenderPosition) -> RenderPosition {
    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();

    if length <= f32::EPSILON {
        return direction;
    }

    let inverse = length.recip();

    RenderPosition {
        x: direction.x * inverse,
        y: direction.y * inverse,
        z: direction.z * inverse,
    }
}

/// Returns the Euclidean distance between two render-local positions.
fn distance(left: RenderPosition, right: RenderPosition) -> f32 {
    let delta = subtract(left, right);

    (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt()
}

/// Converts one render-local position into the gameplay collision vector.
fn to_world(position: RenderPosition) -> WorldVector {
    let RenderPosition { x, y, z } = position;

    WorldVector::new(x.into(), y.into(), z.into())
}

/// Converts one gameplay collision point back into render-local coordinates.
fn from_world(position: WorldVector) -> RenderPosition {
    RenderPosition {
        x: position.x as f32,
        y: position.y as f32,
        z: position.z as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds one pod descriptor with an authored cooldown range.
    fn descriptor(cooldown_seconds: i32) -> RocketPodDescriptor {
        RocketPodDescriptor {
            placement_index: 4,
            raw_task_index: 12,
            initial: SceneTransform {
                translation: RenderPosition {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                rotation: SceneRotation::identity(),
            },
            config: RocketPodConfig::from_magic(&MagicObjectParameters::RocketPod {
                cooldown_seconds,
            })
            .expect("valid rocket pod config"),
        }
    }

    #[test]
    fn rocket_pod_config_rejects_non_positive_or_overflowing_cooldowns() {
        assert!(
            RocketPodConfig::from_magic(&MagicObjectParameters::RocketPod {
                cooldown_seconds: 0
            })
            .is_none()
        );
        assert!(
            RocketPodConfig::from_magic(&MagicObjectParameters::RocketPod {
                cooldown_seconds: -1
            })
            .is_none()
        );
        assert!(
            RocketPodConfig::from_magic(&MagicObjectParameters::RocketPod {
                cooldown_seconds: i32::MAX
            })
            .is_none()
        );
    }

    #[test]
    fn loaded_cooldown_and_target_arc_gate_rocket_launches() {
        let mut runtime = RocketPodRuntime::new(&[descriptor(1)]);
        let collision = CollisionWorld::default();
        let forward_target = RenderPosition {
            x: 0.0,
            y: 0.0,
            z: -20.0,
        };
        let behind_target = RenderPosition {
            x: 0.0,
            y: 0.0,
            z: 20.0,
        };

        runtime.set_targets(&[behind_target]);

        for _ in 0..40 {
            runtime.step(&collision, &[]);
        }

        assert_eq!(runtime.states()[0].launches, 0);

        runtime.set_targets(&[forward_target]);

        for _ in 0..40 {
            runtime.step(&collision, &[]);
        }

        let state = runtime.states()[0].clone();
        let missiles = runtime.missile_states();

        assert_eq!(state.cooldown_limit_ticks, 30);
        assert!(state.launches >= 1);
        assert_eq!(state.last_target, Some(forward_target));
        assert!(
            missiles
                .iter()
                .all(|missile| missile.model_name == "700_10_1")
        );
    }

    #[test]
    fn rocket_missile_steers_to_target_and_emits_impact() {
        let mut runtime = RocketPodRuntime::new(&[descriptor(1)]);
        let collision = CollisionWorld::default();
        let target = RenderPosition {
            x: 0.0,
            y: 0.0,
            z: -100.0,
        };

        runtime.set_targets(&[target]);

        for _ in 0..100 {
            runtime.step(
                &collision,
                &[RocketPodOwnerSpeed {
                    raw_task_index: 12,
                    speed_metres_per_second: 10.0,
                }],
            );

            if runtime.states()[0].launches > 0 {
                break;
            }
        }

        let missile = runtime
            .missile_states()
            .into_iter()
            .next()
            .expect("launched missile");
        assert!((missile.speed_metres_per_second - 15.0).abs() < 1.0e-3);

        let owner_speed = [RocketPodOwnerSpeed {
            raw_task_index: 12,
            speed_metres_per_second: 10.0,
        }];

        for _ in 0..400 {
            runtime.step(&collision, &owner_speed);
        }

        assert!(!runtime.drain_impacts().is_empty());
    }
}
