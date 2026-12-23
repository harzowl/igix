//! Public object pose queries and subsystem event interfaces.

use igix_mission::TaskType;

use crate::coords::RawPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::super::runtime::MissionFlowRuntime;
use super::super::types::{
    AiGunHolderState, AreaHuman, ComputerHighlight, ElevatorPose, MissionObjectEvent,
    ObjectModelSelection, ObjectVisibility, ScameraPose, ScriptedObjectPose, TbaActivation,
};
use super::state::ObjectBehavior;

/// Loaded fence task activity snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FenceActivityState {
    /// Raw mission task index of the `Fence` task.
    pub raw_task_index: usize,

    /// Whether the task's authored electric expression evaluates true.
    pub active: bool,
}

impl MissionFlowRuntime {
    /// Returns the current pose for one elevator task id.
    #[must_use]
    pub fn elevator_pose(&self, task_id: i32) -> Option<ElevatorPose> {
        self.execution
            .tasks
            .iter()
            .find(|task| {
                task.task_state.task_type == Some(TaskType::Elevator)
                    && task.task_state.task_id == task_id
            })
            .and_then(|task| match &task.object.behavior {
                ObjectBehavior::Elevator { state } => {
                    Some(state.pose(task_id, |raw| raw.raw_to_local(self.origin_engine)))
                }
                _ => None,
            })
    }

    /// Returns every loaded elevator pose in mission task order.
    #[must_use]
    pub fn elevator_poses(&self) -> Vec<ElevatorPose> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Elevator { state } => {
                    Some(state.pose(task.task_state.task_id, |raw| {
                        raw.raw_to_local(self.origin_engine)
                    }))
                }
                _ => None,
            })
            .collect()
    }

    /// Returns scripted render-local poses for doors and elevators.
    #[must_use]
    pub fn scripted_object_poses(&self) -> Vec<ScriptedObjectPose> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Door { state } => Some(state.pose(
                    task.task_state.raw_task_index,
                    task.task_state.task_id,
                    task.object.object_door.door_progress,
                )),
                ObjectBehavior::Elevator { state } => {
                    let pose = state.pose(task.task_state.task_id, |raw| {
                        raw.raw_to_local(self.origin_engine)
                    });

                    Some(ScriptedObjectPose {
                        raw_task_index: task.task_state.raw_task_index,
                        task_id: task.task_state.task_id,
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
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match task.task_state.task_type? {
                TaskType::AiStationaryGunHolder => Some(ObjectVisibility {
                    raw_task_index: task.task_state.raw_task_index,
                    visible: task.task_state.flags.get("isOn").copied().unwrap_or(false),
                    task_type: TaskType::AiStationaryGunHolder,
                }),
                TaskType::BinocularOverlayHolder => Some(ObjectVisibility {
                    raw_task_index: task.task_state.raw_task_index,
                    visible: task
                        .task_state
                        .flags
                        .get("isVisible")
                        .copied()
                        .unwrap_or(false),
                    task_type: TaskType::BinocularOverlayHolder,
                }),
                _ => None,
            })
            .collect()
    }

    /// Resolves one script task's current render-local position when known.
    #[must_use]
    pub fn task_position_local(&self, task_id: i32) -> Option<WorldVector> {
        let raw = self.subsystems.task_poses.positions.get(&task_id)?;

        Some(raw.raw_to_local(self.origin_engine))
    }

    /// Returns every loaded security camera pose in mission task order.
    #[must_use]
    pub fn scamera_poses(&self) -> Vec<ScameraPose> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Scamera { state } => Some(state.pose(task.task_state.task_id)),
                _ => None,
            })
            .collect()
    }

    /// Sets the render-local listener position used by ambient sound areas.
    pub fn set_ambient_listener(&mut self, position: Option<WorldVector>) {
        self.subsystems.ambient_listener = position;
    }

    /// Sets the render-local observer position tested by security camera cones.
    pub fn set_scamera_observer(&mut self, position: Option<WorldVector>) {
        self.execution.scamera_observer = position;
    }

    /// Replaces living humans and vehicles tested by loaded `AreaActivate` boxes.
    pub fn set_area_occupants(&mut self, humans: &[AreaHuman], vehicles: &[WorldVector]) {
        self.execution.area_humans.clear();
        self.execution.area_humans.extend_from_slice(humans);
        self.subsystems.area_vehicles.clear();
        self.subsystems.area_vehicles.extend_from_slice(vehicles);
    }

    /// Updates a shooter-supplied line-of-sight result for one security camera.
    pub fn set_scamera_line_of_sight(
        &mut self,
        task_id: i32,
        clear: bool,
    ) -> Result<(), GameplayError> {
        let index = self.typed_task_index(
            TaskType::SecurityCamera,
            task_id,
            "security camera",
            "SCamera",
        )?;

        if let ObjectBehavior::Scamera { state } = &mut self.execution.tasks[index].object.behavior
        {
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
        let index = self.typed_task_index(
            TaskType::GuardGenerator,
            generator_task_id,
            "guard generator",
            "GuardGenerator",
        )?;

        if let ObjectBehavior::GuardGenerator { state } =
            &mut self.execution.tasks[index].object.behavior
            && state.report_dead(instance_id)
        {
            self.execution.tasks[index].set_flag("isSpawned", false);
            self.sync_task_symbols(index);
        }

        Ok(())
    }

    /// Returns whether one fence task's current expression is active.
    ///
    /// `None` means no loaded flow task owns the raw task index or it is not a
    /// `Fence` task; an inactive expression returns `Some(false)`.
    #[must_use]
    pub fn fence_active(&self, raw_task_index: usize) -> Option<bool> {
        self.execution
            .tasks
            .iter()
            .find(|task| task.task_state.raw_task_index == raw_task_index)
            .and_then(|task| match &task.object.behavior {
                ObjectBehavior::Fence { state } => Some(state.active),
                _ => None,
            })
    }

    /// Returns every loaded `Fence` task's raw index and current activity.
    #[must_use]
    pub fn fence_states(&self) -> Vec<FenceActivityState> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::Fence { state } => Some(FenceActivityState {
                    raw_task_index: task.task_state.raw_task_index,
                    active: state.active,
                }),
                _ => None,
            })
            .collect()
    }

    /// Returns active rotation clocks for every loaded rotating object.
    #[must_use]
    pub fn rotating_object_clocks(&self) -> Vec<crate::flow::types::RotatingObjectClock> {
        self.execution
            .tasks
            .iter()
            .filter(|task| task.task_state.task_type == Some(TaskType::RotatingObject))
            .map(|task| crate::flow::types::RotatingObjectClock {
                raw_task_index: task.task_state.raw_task_index,
                active_seconds: task.object.audio.rotation_seconds as f32,
            })
            .collect()
    }

    /// Returns loaded TBA activation animation, icon and placement fields.
    #[must_use]
    pub fn tba_activations(&self) -> Vec<TbaActivation> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| {
                if !matches!(
                    task.task_state.task_type,
                    Some(TaskType::GenericTba | TaskType::PlaceExplosiveTba)
                ) {
                    return None;
                }

                Some(TbaActivation {
                    task_id: task.task_state.task_id,
                    activate_animation_id: task.object.object_tba.activate_animation_id,
                    status_icon: task.object.object_tba.status_icon.clone(),
                    activate_radius_metres: task.object.object_tba.activate_radius_metres,
                    task_id_to_place: task.object.object_tba.task_id_to_place,
                })
            })
            .collect()
    }

    /// Returns loaded AI stationary gun-holder expression, team and view-cone state.
    #[must_use]
    pub fn ai_gun_holder_states(&self) -> Vec<AiGunHolderState> {
        self.execution
            .tasks
            .iter()
            .filter(|task| task.task_state.task_type == Some(TaskType::AiStationaryGunHolder))
            .map(|task| AiGunHolderState {
                task_id: task.task_state.task_id,
                active: task.task_state.flags.get("isOn").copied().unwrap_or(false),
                team: task.object.object_core.ai_gun_holder_team,
                viewcone_alpha_degrees: task
                    .task_state
                    .reals
                    .get("Viewcone Alpha")
                    .copied()
                    .unwrap_or(0.0) as f32,
                viewcone_gamma_degrees: task
                    .task_state
                    .reals
                    .get("Viewcone Gamma")
                    .copied()
                    .unwrap_or(0.0) as f32,
                viewcone_length_metres: task
                    .task_state
                    .reals
                    .get("Viewcone Length")
                    .copied()
                    .unwrap_or(0.0) as f32,
            })
            .collect()
    }

    /// Returns the live rounded map-computer interaction task selector.
    #[must_use]
    pub fn map_computer_task(&self) -> Option<i32> {
        self.execution
            .tasks
            .iter()
            .find_map(|task| match &task.object.behavior {
                ObjectBehavior::HumanPlayerInput { state } => Some(state.map_computer_task),
                _ => None,
            })
    }

    /// Returns loaded computer-map highlight markers in mission task order.
    #[must_use]
    pub fn computer_highlights(&self) -> Vec<ComputerHighlight> {
        self.execution
            .tasks
            .iter()
            .filter_map(|task| match &task.object.behavior {
                ObjectBehavior::ComputerHilight { state } => {
                    Some(state.snapshot(task.task_state.task_id))
                }
                _ => None,
            })
            .collect()
    }

    /// Returns one vehicle task's evaluated `Play sound` gate by raw task index.
    #[must_use]
    pub fn vehicle_play_sound(&self, raw_task_index: usize) -> Option<bool> {
        self.play_sound_gate(raw_task_index, |task_type| {
            matches!(
                task_type,
                Some(TaskType::Car | TaskType::Heli | TaskType::Plane)
            )
        })
    }

    /// Returns one vehicle task's evaluated `Open door` gate by raw task index.
    #[must_use]
    pub fn vehicle_open_door(&self, raw_task_index: usize) -> Option<bool> {
        self.vehicle_option_gate(raw_task_index, "isOpenDoor", false)
    }

    /// Returns one vehicle task's evaluated `Can fire` gate by raw task index.
    #[must_use]
    pub fn vehicle_can_fire(&self, raw_task_index: usize) -> Option<bool> {
        self.vehicle_option_gate(raw_task_index, "isCanFire", false)
    }

    /// Returns one train task's evaluated `Play Sound` gate by raw task index.
    #[must_use]
    pub fn train_play_sound(&self, raw_task_index: usize) -> Option<bool> {
        self.play_sound_gate(raw_task_index, |task_type| {
            task_type == Some(TaskType::Train)
        })
    }

    /// Looks up one vehicle option flag by raw task index.
    fn vehicle_option_gate(
        &self,
        raw_task_index: usize,
        flag: &str,
        default: bool,
    ) -> Option<bool> {
        self.execution.tasks.iter().find_map(|task| {
            (matches!(
                task.task_state.task_type,
                Some(TaskType::Car | TaskType::Heli | TaskType::Plane)
            ) && task.task_state.raw_task_index == raw_task_index)
                .then(|| task.task_state.flags.get(flag).copied().unwrap_or(default))
        })
    }

    /// Looks up one task's published `isPlaySound` flag by raw task index.
    fn play_sound_gate(
        &self,
        raw_task_index: usize,
        accepts_type: impl Fn(Option<TaskType>) -> bool,
    ) -> Option<bool> {
        self.execution.tasks.iter().find_map(|task| {
            (accepts_type(task.task_state.task_type)
                && task.task_state.raw_task_index == raw_task_index)
                .then(|| {
                    self.raw_task_container_enabled(raw_task_index)
                        && task
                            .task_state
                            .flags
                            .get("isPlaySound")
                            .copied()
                            .unwrap_or(true)
                })
        })
    }

    /// Returns every selectable object's current model stem in mission order.
    #[must_use]
    pub fn object_models(&self) -> Vec<ObjectModelSelection> {
        self.execution
            .tasks
            .iter()
            .filter(|task| task.object.presentation.is_selectable())
            .map(|task| ObjectModelSelection {
                task_id: task.task_state.task_id,
                raw_task_index: task.task_state.raw_task_index,
                type_name: task.task_state.type_name.clone(),
                model: task.object.presentation.model(&task.task_state.flags),
            })
            .collect()
    }

    /// Drains native object events emitted since the previous call.
    pub fn drain_object_events(&mut self) -> Vec<MissionObjectEvent> {
        std::mem::take(&mut self.execution.object_events)
    }

    /// Drains effect simulation events emitted since the previous call.
    pub fn drain_effect_events(&mut self) -> Vec<crate::flow::types::MissionEffectEvent> {
        std::mem::take(&mut self.execution.effect_events)
    }

    /// Finds the execution task index for one task type and id.
    fn typed_task_index(
        &self,
        task_type: TaskType,
        task_id: i32,
        kind: &str,
        source: &str,
    ) -> Result<usize, GameplayError> {
        self.execution
            .tasks
            .iter()
            .position(|task| {
                task.task_state.task_type == Some(task_type) && task.task_state.task_id == task_id
            })
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::UnknownDefinition,
                    source,
                    format!("{kind} task {task_id} was not loaded"),
                )
            })
    }
}
