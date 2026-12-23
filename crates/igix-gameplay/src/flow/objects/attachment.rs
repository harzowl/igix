//! Scene-object owner resolution and attached task transform composition.

use igix_core::RawPosition;

use crate::coords::RawPositionExt;
use crate::flow::cutscene_pose::TaskRotation;
use crate::flow::runtime::MissionFlowRuntime;
use crate::player::WorldVector;

/// Mission task types whose recovered registration chains reach `RigidDynCubeObj`.
const OBJECT_BASE_DERIVED_TYPES: &[&str] = &[
    "QObj",
    "DynCubeObj",
    "RigidDynCubeObj",
    "PhysicsObj",
    "Vehicle",
    "Car",
    "Heli",
    "Plane",
    "Train",
    "Missile",
    "T80",
    "APC",
    "MagicObj",
    "EditorMagicObj",
    "ExplodeMagicObj",
    "PhysicsMagicObj",
    "GenericPhysicsMagicObj",
    "RocketPod",
    "Glass",
    "Sector",
    "SectorObject",
    "SectorInteriorObject",
    "Building",
    "EditRigidObj",
    "EditRigidObjAttachedToBone",
    "MoveRigidObj",
    "Door",
    "Fence",
    "Wire",
    "Switch",
    "Terminal",
    "ExplodeObject",
    "Generator",
    "Cabinet",
    "Elevator",
    "GenericTBA",
    "PlaceExplosiveTBA",
    "Radio",
    "RotatingObject",
    "Siren",
    "AlarmControl",
    "GunPickup",
    "AmmoPickup",
    "GenericPickup",
    "StationaryGun",
    "AIStationaryGunHolder",
    "SCamera",
    "SCameraControl",
    "SCameraLens",
    "SCameraLensViewCone",
    "FireBall",
    "Gun",
    "GunMP5SD",
    "GunDRAGUNOV",
    "GunM16A2",
    "GunSPAS12",
    "GunFlame",
    "GunClip",
    "GunMovingPart",
    "GunCasing",
    "SplineObjWaypoint",
    "CarDoor",
    "HeliDoor",
    "HeliWheel",
    "DefineComputerObjective",
];

/// Resolved render-local position and rotation for one raw task.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TaskLivePose {
    /// Render-local world position.
    position: WorldVector,

    /// Render-local engine-space rotation.
    rotation: TaskRotation,
}

/// Reports whether one QVM task type derives from the recovered rigid object base.
///
/// The recovered `FindAncestorTaskOfType(task, GetObjectBaseTaskTypeId())`
/// walks owner links until a type derived from `RigidDynCubeObj` is reached.
/// Flow, container, human and base-only task types do not match and are skipped.
#[must_use]
pub(in crate::flow) fn derives_from_object_base(type_name: &str) -> bool {
    OBJECT_BASE_DERIVED_TYPES.contains(&type_name)
}

impl MissionFlowRuntime {
    /// Resolves the script task id mapped to one raw mission task index.
    fn raw_task_id(&self, raw_task_index: usize) -> Option<i32> {
        self.subsystems
            .task_index
            .raw_to_task_id
            .get(&raw_task_index)
            .copied()
    }

    /// Resolves one raw task's initial raw position.
    fn raw_task_initial_position(&self, raw_task_index: usize) -> Option<RawPosition> {
        self.subsystems
            .raw_task_poses
            .initial_positions
            .get(&raw_task_index)
            .copied()
            .or_else(|| {
                let task_id = self.raw_task_id(raw_task_index)?;

                self.subsystems
                    .task_poses
                    .initial_positions
                    .get(&task_id)
                    .copied()
            })
    }

    /// Resolves one raw task's current raw position.
    fn raw_task_current_position(&self, raw_task_index: usize) -> Option<RawPosition> {
        self.subsystems
            .raw_task_poses
            .positions
            .get(&raw_task_index)
            .copied()
            .or_else(|| {
                let task_id = self.raw_task_id(raw_task_index)?;

                self.subsystems.task_poses.positions.get(&task_id).copied()
            })
    }

    /// Resolves one raw task's current rotation.
    fn raw_task_current_rotation(&self, raw_task_index: usize) -> Option<TaskRotation> {
        self.subsystems
            .raw_task_poses
            .rotations
            .get(&raw_task_index)
            .copied()
            .or_else(|| {
                let task_id = self.raw_task_id(raw_task_index)?;

                self.subsystems.task_poses.rotations.get(&task_id).copied()
            })
    }

    /// Resolves one raw task's initial rotation.
    fn raw_task_initial_rotation(&self, raw_task_index: usize) -> Option<TaskRotation> {
        self.subsystems
            .raw_task_poses
            .initial_rotations
            .get(&raw_task_index)
            .copied()
            .or_else(|| {
                let task_id = self.raw_task_id(raw_task_index)?;

                self.subsystems
                    .task_poses
                    .initial_rotations
                    .get(&task_id)
                    .copied()
            })
    }

    /// Computes one task's offset from a parent's initial pose in parent-local space.
    fn parent_relative_position(
        &self,
        parent_raw_task_index: usize,
        world_position: WorldVector,
    ) -> Option<WorldVector> {
        let parent_initial_raw = self.raw_task_initial_position(parent_raw_task_index)?;
        let parent_initial = parent_initial_raw.raw_to_local(self.origin_engine);
        let parent_rotation = self
            .raw_task_initial_rotation(parent_raw_task_index)
            .unwrap_or(TaskRotation::IDENTITY);

        Some(
            parent_rotation
                .inverse()
                .rotate(world_position.minus(parent_initial)),
        )
    }

    /// Resolves one raw task's live world pose, composing attached owner chains.
    fn raw_task_live_pose(&self, raw_task_index: usize) -> Option<TaskLivePose> {
        self.raw_task_live_pose_inner(raw_task_index, 0)
    }

    /// Recursive live pose resolver with an owner-chain depth guard.
    fn raw_task_live_pose_inner(
        &self,
        raw_task_index: usize,
        depth: usize,
    ) -> Option<TaskLivePose> {
        if depth > self.subsystems.object_parent_by_raw.len() {
            return None;
        }

        let parent_raw = self
            .subsystems
            .object_parent_by_raw
            .get(raw_task_index)
            .copied()
            .flatten();

        if let Some(parent_raw) = parent_raw {
            return self.attached_live_pose(raw_task_index, parent_raw, depth);
        }

        let position_raw = self
            .raw_task_current_position(raw_task_index)
            .or_else(|| self.raw_task_initial_position(raw_task_index))?;
        let rotation = self
            .raw_task_current_rotation(raw_task_index)
            .or_else(|| self.raw_task_initial_rotation(raw_task_index))
            .unwrap_or(TaskRotation::IDENTITY);

        Some(TaskLivePose {
            position: position_raw.raw_to_local(self.origin_engine),
            rotation,
        })
    }

    /// Computes one attached raw task's pose from its parent's live pose.
    fn attached_live_pose(
        &self,
        raw_task_index: usize,
        parent_raw_task_index: usize,
        depth: usize,
    ) -> Option<TaskLivePose> {
        let task_initial_raw = self.raw_task_initial_position(raw_task_index)?;
        let task_initial = task_initial_raw.raw_to_local(self.origin_engine);
        let relative = self.parent_relative_position(parent_raw_task_index, task_initial)?;
        let parent = self.raw_task_live_pose_inner(parent_raw_task_index, depth + 1)?;
        let rotation = self
            .raw_task_current_rotation(raw_task_index)
            .unwrap_or(parent.rotation);

        Some(TaskLivePose {
            position: parent.position.offset_by(parent.rotation.rotate(relative)),
            rotation,
        })
    }

    /// Computes one attached effect task's live world position from its owner.
    ///
    /// The authored position is stored relative to the owner's initial pose
    /// using the owner orientation basis, then projected through the owner's
    /// current live pose, matching recovered smoke and explodable attachment.
    pub(in crate::flow) fn attached_task_world_position(
        &self,
        raw_task_index: usize,
        authored_position: WorldVector,
    ) -> Option<WorldVector> {
        let parent_raw = self
            .subsystems
            .object_parent_by_raw
            .get(raw_task_index)
            .copied()
            .flatten()?;
        let relative = self.parent_relative_position(parent_raw, authored_position)?;
        let parent = self.raw_task_live_pose(parent_raw)?;

        Some(parent.position.offset_by(parent.rotation.rotate(relative)))
    }
}
