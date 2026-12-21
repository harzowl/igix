//! Public object pose queries and subsystem event interfaces.

use igix_mission::TaskType;

use crate::coords::raw_to_local;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::super::runtime::MissionFlowRuntime;
use super::super::types::{
    AreaHuman, ElevatorPose, MissionObjectEvent, ObjectModelSelection, ObjectVisibility,
    ScameraPose, ScriptedObjectPose,
};
use super::state::ObjectBehavior;

impl MissionFlowRuntime {
    /// Returns the current pose for one elevator task id.
    #[must_use]
    pub fn elevator_pose(&self, task_id: i32) -> Option<ElevatorPose> {
        self.tasks
            .iter()
            .find(|task| task.task_type == Some(TaskType::Elevator) && task.task_id == task_id)
            .and_then(|task| match &task.object.behavior {
                ObjectBehavior::Elevator { state } => {
                    Some(state.pose(task_id, |raw| raw_to_local(raw, self.origin_engine)))
                }
                _ => None,
            })
    }

    /// Returns every loaded elevator pose in mission task order.
    #[must_use]
    pub fn elevator_poses(&self) -> Vec<ElevatorPose> {
        self.tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Elevator { state } => {
                    Some(state.pose(task.task_id, |raw| raw_to_local(raw, self.origin_engine)))
                }
                _ => None,
            })
            .collect()
    }

    /// Returns scripted render-local poses for doors and elevators.
    #[must_use]
    pub fn scripted_object_poses(&self) -> Vec<ScriptedObjectPose> {
        self.tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Door { state } => {
                    Some(state.pose(task.raw_task_index, task.task_id, task.object.door_progress))
                }
                ObjectBehavior::Elevator { state } => {
                    let pose =
                        state.pose(task.task_id, |raw| raw_to_local(raw, self.origin_engine));

                    Some(ScriptedObjectPose {
                        raw_task_index: task.raw_task_index,
                        task_id: task.task_id,
                        position: pose.position,
                        orientation: pose.orientation,
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Returns scripted visibility states for overlay and holder tasks.
    #[must_use]
    pub fn object_visibilities(&self) -> Vec<ObjectVisibility> {
        self.tasks
            .iter()
            .filter_map(|task| match task.task_type? {
                TaskType::AiStationaryGunHolder => Some(ObjectVisibility {
                    raw_task_index: task.raw_task_index,
                    task_type: TaskType::AiStationaryGunHolder,
                    visible: task.flags.get("isOn").copied().unwrap_or(false),
                }),
                TaskType::BinocularOverlayHolder => Some(ObjectVisibility {
                    raw_task_index: task.raw_task_index,
                    task_type: TaskType::BinocularOverlayHolder,
                    visible: task.flags.get("isVisible").copied().unwrap_or(false),
                }),
                _ => None,
            })
            .collect()
    }

    /// Resolves one script task's current render-local position when known.
    #[must_use]
    pub fn task_position_local(&self, task_id: i32) -> Option<WorldVector> {
        let raw = self.task_positions.get(&task_id)?;

        Some(raw_to_local([raw.x, raw.y, raw.z], self.origin_engine))
    }

    /// Returns every loaded security camera pose in mission task order.
    #[must_use]
    pub fn scamera_poses(&self) -> Vec<ScameraPose> {
        self.tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Scamera { state } => Some(state.pose(task.task_id)),
                _ => None,
            })
            .collect()
    }

    /// Sets the render-local observer position tested by security camera cones.
    pub fn set_scamera_observer(&mut self, position: Option<WorldVector>) {
        self.scamera_observer = position;
    }

    /// Replaces living humans and vehicles tested by loaded `AreaActivate` boxes.
    pub fn set_area_occupants(&mut self, humans: &[AreaHuman], vehicles: &[WorldVector]) {
        self.area_humans.clear();
        self.area_humans.extend_from_slice(humans);
        self.area_vehicles.clear();
        self.area_vehicles.extend_from_slice(vehicles);
    }

    /// Updates a shooter-supplied line-of-sight result for one security camera.
    pub fn set_scamera_line_of_sight(
        &mut self,
        task_id: i32,
        clear: bool,
    ) -> Result<(), GameplayError> {
        let index = self
            .tasks
            .iter()
            .position(|task| {
                task.task_type == Some(TaskType::SecurityCamera) && task.task_id == task_id
            })
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::UnknownDefinition,
                    "SCamera",
                    format!("security camera task {task_id} was not loaded"),
                )
            })?;

        if let ObjectBehavior::Scamera { state } = &mut self.tasks[index].object.behavior {
            state.set_line_of_sight(clear);
        }

        Ok(())
    }

    /// Reports that a spawned guard instance is no longer alive.
    pub fn report_guard_dead(
        &mut self,
        generator_task_id: i32,
        instance_id: Option<u64>,
    ) -> Result<(), GameplayError> {
        let index = self
            .tasks
            .iter()
            .position(|task| {
                task.task_type == Some(TaskType::GuardGenerator)
                    && task.task_id == generator_task_id
            })
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::UnknownDefinition,
                    "GuardGenerator",
                    format!("guard generator task {generator_task_id} was not loaded"),
                )
            })?;

        if let ObjectBehavior::GuardGenerator { state } = &mut self.tasks[index].object.behavior
            && state.report_dead(instance_id)
        {
            self.tasks[index].set_flag("isSpawned", false);
            self.sync_task_symbols(index);
        }

        Ok(())
    }

    /// Returns every selectable object's current model stem in mission order.
    #[must_use]
    pub fn object_models(&self) -> Vec<ObjectModelSelection> {
        self.tasks
            .iter()
            .filter(|task| task.object.presentation.is_selectable())
            .map(|task| ObjectModelSelection {
                task_id: task.task_id,
                raw_task_index: task.raw_task_index,
                type_name: task.type_name.clone(),
                model: task.object.presentation.model(&task.flags),
            })
            .collect()
    }

    /// Drains native object events emitted since the previous call.
    pub fn drain_object_events(&mut self) -> Vec<MissionObjectEvent> {
        std::mem::take(&mut self.object_events)
    }

    /// Drains effect simulation events emitted since the previous call.
    pub fn drain_effect_events(&mut self) -> Vec<crate::flow::types::MissionEffectEvent> {
        std::mem::take(&mut self.effect_events)
    }
}
