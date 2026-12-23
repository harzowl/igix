//! Runtime character animation, patrol locomotion and vehicle/train motion.

mod ai_gun;
mod attachment;
mod build;
mod cockpit;
mod door;
mod explode_magic;
mod gear;
mod motion;
mod patrol;
mod radar;
mod raw_rigid_body;
mod rocket_pod;
mod rudder;
mod sample;
mod sample_motion;
mod vehicle_raw;
mod vehicle_runtime;

/// Returns raw task indices of characters carried by a vehicle or train placement.
pub(crate) fn carried_character_tasks(
    mission: &igix_mission::MissionData,
    placements: &[crate::model::ModelPlacement],
) -> std::collections::HashSet<usize> {
    CharacterRuntimeParents::collect(mission, placements).into_raw_tasks()
}

#[cfg(test)]
mod tests;

use std::sync::Arc;

use igix_core::RenderPosition;
use igix_mission::MotionAxes;

use crate::geometry::{SceneDirection, SceneNormal, SceneRotation, SceneTransform};
use crate::model::{AnimationSet, ModelSkin};
use crate::static_objects::TrainConsistPlan;
pub(crate) use ai_gun::AiGunConfig;
pub use ai_gun::AiGunState;
pub(crate) use cockpit::{VehicleCockpitConfig, VehicleHatchConfig};
pub use cockpit::{VehicleCockpitState, VehicleHatchState};
pub(crate) use door::VehicleDoorConfig;
pub use door::{VehicleDoorKind, VehicleDoorState};
pub(crate) use explode_magic::ExplodeMagicObjectConfig;
pub use explode_magic::{ExplodeMagicObjectEffect, ExplodeMagicObjectState};
pub(crate) use gear::VehicleGearConfig;
pub use gear::VehicleGearState;
pub(crate) use radar::RadarDishConfig;
pub use radar::RadarDishState;
pub(crate) use rocket_pod::RocketPodConfig;
pub use rocket_pod::{RocketPodImpact, RocketPodMissileState, RocketPodState};
pub(crate) use rudder::VehicleRudderConfig;
pub use rudder::VehicleRudderState;
pub use vehicle_runtime::{
    CarAiRouteCommand, VehicleCarAiStatus, VehicleControlInput, VehicleDescriptor, VehicleKind,
    VehicleOptionState, VehiclePhysics, VehicleRuntime, VehicleTaskPose, WorldSoundState,
};

/// One timestamped animation event transformed into render-local space.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationEventDescriptor {
    /// Index into `WorldScene::placements` that owns the clip.
    pub placement_index: usize,

    /// Numeric animation trigger identifier.
    pub trigger_id: i32,

    /// Event time inside the clip in seconds.
    pub clip_time: f32,

    /// Render-local world position of the event offset payload.
    pub position: RenderPosition,
}

/// One higher-LOD character pose matching a spawned LOD level.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterLodPose {
    /// Zero-based LOD level represented by this pose.
    pub level_index: usize,

    /// Posed section vertex positions at this LOD.
    pub sections: Vec<Vec<RenderPosition>>,

    /// Posed section vertex normals matching `sections`.
    pub section_normals: Vec<Vec<SceneNormal>>,
}

/// One dynamic placement transform and optional posed character sections.
#[derive(Debug, Clone, PartialEq, bon::Builder)]
#[builder(start_fn = new)]
pub struct DynamicPlacementUpdate {
    /// Index into `WorldScene::placements`.
    #[builder(start_fn)]
    pub placement_index: usize,

    /// Sampled render-local placement transform.
    #[builder(start_fn)]
    pub transform: SceneTransform,

    /// Posed section vertex positions when the placement is a skinned character.
    /// Defaults to empty.
    #[builder(default)]
    pub sections: Vec<Vec<RenderPosition>>,

    /// Posed section vertex normals matching `sections` for lit skinned meshes.
    /// Defaults to empty.
    #[builder(default)]
    pub section_normals: Vec<Vec<SceneNormal>>,

    /// Posed higher-LOD meshes matching spawned character LOD levels.
    /// Defaults to empty.
    #[builder(default)]
    pub lod_poses: Vec<CharacterLodPose>,

    /// Clip events emitted during the sampled interval for this placement.
    /// Defaults to empty.
    #[builder(default)]
    pub animation_events: Vec<AnimationEventDescriptor>,

    /// Additional transforms for multi-copy rotor display instances.
    /// Defaults to empty.
    #[builder(default)]
    pub replicas: Vec<SceneTransform>,
}

impl DynamicPlacementUpdate {
    /// Builds one update carrying only an identity and sampled transform.
    pub(super) fn for_placement(placement_index: usize, transform: SceneTransform) -> Self {
        Self::new(placement_index, transform).build()
    }
}

/// Runtime vehicle or train placement carrying one character animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CharacterRuntimeParent {
    /// Placement index of the carrying vehicle or train.
    pub(super) placement_index: usize,

    /// Whether the carried character trails its carrier by one fixed tick.
    pub(super) lags_parent_tick: bool,
}

/// Runtime vehicle and train carrier lookups keyed by character raw task index.
#[derive(Debug, Default)]
pub(super) struct CharacterRuntimeParents {
    /// Carrier record per carried character raw task index.
    by_character: std::collections::HashMap<usize, CharacterRuntimeParent>,
}

impl CharacterRuntimeParents {
    /// Stores the carrier record for one carried character raw task index.
    pub(super) fn insert(&mut self, raw_task_index: usize, parent: CharacterRuntimeParent) {
        self.by_character.insert(raw_task_index, parent);
    }

    /// Returns the carrier record for one character raw task index.
    pub(super) fn get(&self, raw_task_index: usize) -> Option<CharacterRuntimeParent> {
        self.by_character.get(&raw_task_index).copied()
    }

    /// Consumes the lookup into carried character raw task indices.
    pub(super) fn into_raw_tasks(self) -> std::collections::HashSet<usize> {
        self.by_character.into_keys().collect()
    }
}

/// Runtime character override supplied by gameplay for one placement.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CharacterOverride {
    /// Selected animation clip id validated against the placement skeleton.
    pub clip_id: Option<i32>,

    /// Render-local world translation overriding authored patrol travel.
    pub translation: Option<RenderPosition>,

    /// Horizontal forward direction overriding authored facing or patrol facing.
    pub facing: Option<SceneDirection>,

    /// Explicit clip-local playback time overriding the renderer clock.
    pub clip_time: Option<f32>,

    /// Whether to apply the active clip root-motion delta to the placement.
    pub apply_root_motion: bool,

    /// Whether to keep the authored/carried transform instead of gameplay overrides.
    pub lock_transform: bool,
}

/// One dynamic placement descriptor sorted by placement index.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DynamicPlacement {
    /// Index into `WorldScene::placements`.
    pub(super) placement_index: usize,

    /// Raw mission task index owning this dynamic placement.
    pub(super) raw_task_index: usize,

    /// Static placement category naming the task family.
    pub(super) kind: crate::model::PlacementKind,

    /// Static placement transform used as the motion origin.
    pub(super) initial: SceneTransform,

    /// Runtime behavior driving this placement.
    pub(super) behavior: PlacementBehavior,
}

/// Runtime behavior attached to one dynamic placement.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum PlacementBehavior {
    /// Skinned character with walk clip playback and optional patrol/look behavior.
    Character {
        /// Character rig, clip, patrol and look state.
        behavior: CharacterBehavior,
    },

    /// Vehicle simulated by the fixed 30 Hz vehicle runtime.
    Vehicle,

    /// Rotating object with angular velocity and acceleration.
    Rotating {
        /// Rotating-object angular state.
        behavior: RotatingBehavior,
    },

    /// Stationary gun or gun holder tracking the viewer inside its side limit.
    Turret {
        /// Turret tracking state and limit.
        behavior: TurretBehavior,
    },

    /// Loaded radar dish sweeping about its raw Z axis.
    RadarDish {
        /// Authored radar dish sweep configuration.
        behavior: RadarDishConfig,
    },

    /// Loaded AI stationary gun tracking the runtime viewer.
    AiGun {
        /// Authored gun aiming configuration.
        behavior: AiGunConfig,
    },

    /// Train car driven by a consist plan.
    Train,

    /// Script-driven object placement whose pose is overridden by gameplay.
    Scripted,

    /// Static attachment following one dynamic root placement.
    Attachment {
        /// Placement index of the dynamic root owning this attachment.
        parent_index: usize,

        /// Attachment translation relative to the root initial transform.
        local_translation: RenderPosition,

        /// Attachment rotation relative to the root initial transform.
        local_rotation: SceneRotation,

        /// Optional loaded vehicle-door kinematics for this attachment.
        door: Option<VehicleDoorConfig>,

        /// Optional loaded vehicle-rudder kinematics for this attachment.
        rudder: Option<VehicleRudderConfig>,

        /// Optional loaded vehicle landing-gear kinematics for this attachment.
        gear: Option<VehicleGearConfig>,

        /// Optional loaded cockpit-shield kinematics for this attachment.
        cockpit: Option<VehicleCockpitConfig>,

        /// Optional loaded hatch kinematics for this attachment.
        hatch: Option<VehicleHatchConfig>,
    },

    /// Enemy weapon attached to one animated character hand bone.
    CharacterWeapon {
        /// Placement index of the owning character placement.
        parent_index: usize,

        /// Skeleton animation set index shared with the owner.
        skeleton_index: usize,

        /// Hand bone index sampled from the parent animation pose.
        bone_index: usize,
    },
}

/// Character animation and movement state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CharacterBehavior {
    /// Shared model mesh index.
    pub(super) mesh_index: usize,

    /// Higher-LOD model mesh indices in ascending LOD level order.
    pub(super) lod_mesh_indices: Vec<usize>,

    /// Skeleton animation set index.
    pub(super) skeleton_index: usize,

    /// Resolved stand clip identifier.
    pub(super) clip_id: i32,

    /// Per-placement time offset in seconds.
    pub(super) phase: f32,

    /// Optional patrol movement along authored navigation-graph waypoints.
    pub(super) patrol: Option<PatrolBehavior>,

    /// Optional runtime vehicle/train placement carrying this character.
    pub(super) runtime_parent: Option<usize>,

    /// Whether this carried character trails its runtime parent by one fixed tick.
    pub(super) runtime_parent_lag: bool,
}

/// Patrol motion along an authored cyclic list of graph-node legs.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PatrolBehavior {
    /// Ordered cyclic legs sampled by path distance.
    pub(super) legs: Vec<PatrolLeg>,
}

/// One straight patrol leg between two graph-node waypoints.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PatrolLeg {
    /// Start position in render-local metres.
    pub(super) start: RenderPosition,

    /// End position in render-local metres.
    pub(super) end: RenderPosition,

    /// Travel speed in metres per second.
    pub(super) speed: f32,
}

/// One graph-node patrol waypoint with the authored arrival speed.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct PatrolWaypoint {
    /// Render-local node position.
    pub(super) position: RenderPosition,

    /// Authored arrival speed in metres per second.
    pub(super) speed: f32,
}

/// Rotating-object angular state.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RotatingBehavior {
    /// Initial angular velocity around raw model axes in degrees per second.
    pub(super) velocity: MotionAxes,

    /// Angular acceleration around raw model axes in degrees per second squared.
    pub(super) acceleration: MotionAxes,
}

/// Turret tracking state and authored yaw/pitch limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TurretBehavior {
    /// Initial world yaw in radians.
    pub(super) initial_yaw: f32,

    /// Maximum absolute yaw deviation in radians.
    pub(super) yaw_limit: f32,

    /// Signed minimum pitch deviation in radians.
    pub(super) pitch_min: f32,

    /// Signed maximum pitch deviation in radians.
    pub(super) pitch_max: f32,
}

/// Runtime train consist bound to final sorted placement indices.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TrainBinding {
    /// Train rail and coupling sampling plan.
    pub(super) plan: TrainConsistPlan,

    /// Final placement index for each car in consist order.
    pub(super) placement_indices: Vec<usize>,
}

/// Immutable dynamic scene data retained by `WorldScene`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneDynamics {
    /// Parsed skeleton animation sets in skeleton-id order.
    pub(super) animation_sets: Vec<Arc<AnimationSet>>,

    /// Raw skin data indexed by model mesh index.
    pub(super) skins: Vec<Option<Arc<ModelSkin>>>,

    /// Dynamic placements sorted by final placement index.
    pub(super) placements: Vec<DynamicPlacement>,

    /// Runtime train consist bindings.
    pub(super) trains: Vec<TrainBinding>,

    /// Non-train vehicle descriptors built from loaded mission and physics data.
    pub(super) vehicles: Vec<VehicleDescriptor>,

    /// Loaded exploding magic-object attachment descriptors.
    pub(super) explode_magic_objects: Vec<explode_magic::ExplodeMagicObjectDescriptor>,

    /// Loaded rocket-pod attachment descriptors.
    pub(super) rocket_pods: Vec<rocket_pod::RocketPodDescriptor>,
}

impl SceneDynamics {
    /// Returns whether one dynamic placement is a skinned character.
    #[must_use]
    pub fn is_character_placement(&self, placement_index: usize) -> bool {
        self.placements.iter().any(|placement| {
            placement.placement_index == placement_index
                && matches!(placement.behavior, PlacementBehavior::Character { .. })
        })
    }

    /// Reports whether one placement requires separate runtime entity transforms.
    #[must_use]
    pub fn is_dynamic_placement(&self, placement_index: usize) -> bool {
        self.placements
            .binary_search_by_key(&placement_index, |placement| placement.placement_index)
            .is_ok()
    }

    /// Returns the authored placement transform for one dynamic placement.
    #[must_use]
    pub fn initial_transform(&self, placement_index: usize) -> Option<SceneTransform> {
        self.placements
            .binary_search_by_key(&placement_index, |placement| placement.placement_index)
            .ok()
            .map(|index| self.placements[index].initial)
    }

    /// Returns the placement category for one dynamic placement.
    #[must_use]
    pub fn placement_kind(&self, placement_index: usize) -> Option<crate::model::PlacementKind> {
        self.placements
            .binary_search_by_key(&placement_index, |placement| placement.placement_index)
            .ok()
            .map(|index| self.placements[index].kind)
    }

    /// Returns every dynamic placement index owned by one raw mission task.
    #[must_use]
    pub fn placement_indices_for_raw_task(&self, raw_task_index: usize) -> Vec<usize> {
        self.placements
            .iter()
            .filter(|placement| placement.raw_task_index == raw_task_index)
            .map(|placement| placement.placement_index)
            .collect()
    }

    /// Returns all coupled placement indices for one animated target task.
    ///
    /// Train targets expand to every carriage in the same consist; other
    /// families return only the directly addressed placement indices.
    #[must_use]
    pub fn coupled_placement_indices(&self, raw_task_index: usize) -> Vec<usize> {
        let direct = self.placement_indices_for_raw_task(raw_task_index);
        let mut coupled = direct.clone();

        for binding in &self.trains {
            if binding
                .placement_indices
                .iter()
                .any(|index| direct.contains(index))
            {
                for &index in &binding.placement_indices {
                    if !coupled.contains(&index) {
                        coupled.push(index);
                    }
                }
            }
        }

        coupled
    }

    /// Returns the number of placements driven by runtime motion or animation.
    #[must_use]
    pub fn dynamic_placement_count(&self) -> usize {
        self.placements.len()
    }

    /// Returns the number of train carriages bound to runtime consist plans.
    #[must_use]
    pub fn train_car_count(&self) -> usize {
        self.trains
            .iter()
            .map(|binding| binding.placement_indices.len())
            .sum()
    }

    /// Returns the number of skinned character placements with runtime animation.
    #[must_use]
    pub fn animated_character_count(&self) -> usize {
        self.placements
            .iter()
            .filter(|placement| matches!(placement.behavior, PlacementBehavior::Character { .. }))
            .count()
    }
}

/// Normalized horizontal forward axes extracted from an initial transform.
#[derive(Debug, Clone, Copy)]
pub(super) struct ForwardAxes {
    /// Unit forward component along engine X.
    pub(super) x: f32,

    /// Unit forward component along engine Z.
    pub(super) z: f32,
}

impl ForwardAxes {
    /// Rotates local +X by an initial transform into normalized XZ forward axes.
    pub(super) fn from_transform(initial: SceneTransform) -> Option<Self> {
        let forward = initial
            .rotation
            .rotate_direction(SceneDirection::horizontal(1.0, 0.0));
        let length = forward.x.hypot(forward.z);

        if length <= 1.0e-5 {
            return None;
        }

        Some(Self {
            x: forward.x / length,
            z: forward.z / length,
        })
    }
}
