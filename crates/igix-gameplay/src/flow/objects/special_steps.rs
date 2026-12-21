//! Specialized elevator, camera and guard-generator task steps.

use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::types::MissionObjectEvent;

use super::elevator::ElevatorWantedFloors;
use super::state::ObjectBehavior;

impl MissionFlowRuntime {
    /// Advances camera sweep, view-cone detection and pose state.
    pub(super) fn step_scamera(
        &mut self,
        index: usize,
        delta_seconds: f64,
    ) -> Result<(), crate::error::GameplayError> {
        let was_detection = self.task_flag(index, "isDetection");
        let exploded = self.task_flag(index, "isExploded");
        let enabled = self
            .expression_truthy(index, "On Expression")
            .ok_or_else(|| {
                crate::error::GameplayError::without_offset(
                    crate::error::GameplayErrorKind::InvalidValue,
                    &self.tasks[index].script_name,
                    "SCamera task is missing its On Expression field",
                )
            })?;
        let active = !exploded && enabled;
        let observer = self.scamera_observer;

        self.tasks[index].object.camera_active = active;

        if let ObjectBehavior::Scamera { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(delta_seconds, active, exploded, observer);
            let detection = if observer.is_none() && active {
                was_detection
            } else {
                step.detection
            };

            self.tasks[index].set_flag("isDetection", detection);
            self.tasks[index].set_flag("isLastDetection", was_detection);
            self.tasks[index].set_integer("nDetectionTime", i64::from(step.detection_timer));
        } else {
            self.tasks[index].set_flag("isDetection", false);
            self.tasks[index].set_flag("isLastDetection", false);
        }

        if !active {
            self.tasks[index].set_flag("isDetection", false);
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances authored elevator travel, floor state and arrival events.
    pub(super) fn step_elevator(&mut self, index: usize) {
        let can_start = if has_expression(&self.tasks[index], "Can start") {
            self.expression_truthy(index, "Can start").unwrap_or(false)
        } else {
            true
        };
        let floor_up = self.expression_truthy(index, "Floor up").unwrap_or(false);
        let floor_down = self.expression_truthy(index, "Floor down").unwrap_or(false);
        let mut wanted_flags = [false; 10];

        for (floor, value) in wanted_flags.iter_mut().enumerate() {
            *value = self
                .expression_truthy(index, &format!("Wanted floor {floor}"))
                .unwrap_or(false);
        }

        let wanted = ElevatorWantedFloors {
            first: wanted_flags[0],
            second: wanted_flags[1],
            third: wanted_flags[2],
            fourth: wanted_flags[3],
            fifth: wanted_flags[4],
            sixth: wanted_flags[5],
            seventh: wanted_flags[6],
            eighth: wanted_flags[7],
            ninth: wanted_flags[8],
            tenth: wanted_flags[9],
        };
        let task_id = self.tasks[index].task_id;
        let previous_floor = self.tasks[index]
            .reals
            .get("vFloor")
            .copied()
            .unwrap_or(0.0);
        let mut arrived = None;

        if let ObjectBehavior::Elevator { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(can_start, &wanted, floor_up, floor_down);

            self.tasks[index].set_flag("isMoving", step.moving);
            self.tasks[index].set_flag("isStart", step.start_pulse);
            self.tasks[index].set_flag("isStop", step.stop_pulse);
            self.tasks[index].set_integer("nWantedFloor", i64::from(step.target_floor));

            for (floor, value) in wanted_flags.iter().copied().enumerate() {
                self.tasks[index]
                    .flags
                    .insert(format!("isWantedFloor{floor}"), value);
            }

            if step.stop_pulse {
                arrived = Some(step.current_floor);
                self.tasks[index].set_real("vLastFloor", previous_floor);
                self.tasks[index].set_real("vFloor", f64::from(step.current_floor));
            }
        }

        if let Some(floor) = arrived {
            self.object_events
                .push(MissionObjectEvent::ElevatorArrived { task_id, floor });
        }

        self.sync_task_symbols(index);
    }

    /// Evaluates guard-generator enable state and instantiates templates.
    pub(super) fn step_guard_generator(
        &mut self,
        index: usize,
    ) -> Result<(), crate::error::GameplayError> {
        let is_on = self
            .expression_truthy(index, "Generate guards")
            .ok_or_else(|| {
                crate::error::GameplayError::without_offset(
                    crate::error::GameplayErrorKind::InvalidValue,
                    &self.tasks[index].script_name,
                    "GuardGenerator task is missing its Generate guards field",
                )
            })?;
        let task_id = self.tasks[index].task_id;
        let mut threshold = None;

        if let ObjectBehavior::GuardGenerator { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(is_on, task_id, &mut self.object_events);

            self.tasks[index].set_flag("isOn", step.is_on);
            self.tasks[index].set_flag("isSpawned", step.is_spawned);
            self.tasks[index].set_integer("nSpawns", i64::from(step.spawn_count));
            threshold = Some(step);
        }

        if threshold.is_none() {
            self.tasks[index].set_flag("isOn", is_on);
        }

        self.sync_task_symbols(index);

        Ok(())
    }
}

/// Reports whether one task declared an expression with the requested name.
fn has_expression(task: &crate::flow::state::FlowTask, name: &str) -> bool {
    task.expressions
        .iter()
        .any(|expression| expression.name == name)
}
