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
        let enabled = self.required_expression_truthy(
            index,
            "On Expression",
            "SCamera task is missing its On Expression field",
        )?;
        let active = !exploded && enabled;
        let observer = self.execution.scamera_observer;

        self.execution.tasks[index].object.object_core.camera_active = active;

        if let ObjectBehavior::Scamera { state } = &mut self.execution.tasks[index].object.behavior
        {
            let step = state.step(delta_seconds, active, exploded, observer);
            let detection = if observer.is_none() && active {
                was_detection
            } else {
                step.detection
            };

            self.execution.tasks[index].set_flag("isDetection", detection);
            self.execution.tasks[index].set_flag("isLastDetection", was_detection);
            self.execution.tasks[index]
                .set_integer("nDetectionTime", i64::from(step.detection_timer));
        } else {
            self.execution.tasks[index].set_flag("isDetection", false);
            self.execution.tasks[index].set_flag("isLastDetection", false);
        }

        if !active {
            self.execution.tasks[index].set_flag("isDetection", false);
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Advances authored elevator travel, floor state and arrival events.
    pub(super) fn step_elevator(&mut self, index: usize) {
        let can_start = if has_expression(&self.execution.tasks[index], "Can start") {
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
        let task_id = self.execution.tasks[index].task_state.task_id;
        let previous_floor = self.execution.tasks[index]
            .task_state
            .reals
            .get("vFloor")
            .copied()
            .unwrap_or(0.0);
        let mut arrived = None;
        let mut start_pulse = false;
        let mut stop_pulse = false;

        if let ObjectBehavior::Elevator { state } = &mut self.execution.tasks[index].object.behavior
        {
            let step = state.step(can_start, &wanted, floor_up, floor_down);

            start_pulse = step.start_pulse;
            stop_pulse = step.stop_pulse;
            self.execution.tasks[index].set_flag("isMoving", step.moving);
            self.execution.tasks[index].set_flag("isStart", step.start_pulse);
            self.execution.tasks[index].set_flag("isStop", step.stop_pulse);
            self.execution.tasks[index].set_integer("nWantedFloor", i64::from(step.target_floor));

            for (floor, value) in wanted_flags.iter().copied().enumerate() {
                self.execution.tasks[index]
                    .task_state
                    .flags
                    .insert(format!("isWantedFloor{floor}"), value);
            }

            if step.stop_pulse {
                arrived = Some(step.current_floor);
                self.execution.tasks[index].set_real("vLastFloor", previous_floor);
                self.execution.tasks[index].set_real("vFloor", f64::from(step.current_floor));
            }
        }

        if start_pulse {
            self.queue_object_sound(index, "Start sound");
        }

        if stop_pulse {
            self.queue_object_sound(index, "Stop sound");
        }

        let moving = self.task_flag(index, "isMoving");
        self.set_loop_for_power(index, moving, "Move sound");

        if let Some(floor) = arrived {
            self.execution
                .object_events
                .push(MissionObjectEvent::ElevatorArrived { task_id, floor });
        }

        self.sync_task_symbols(index);
    }

    /// Evaluates guard-generator enable state and instantiates templates.
    pub(super) fn step_guard_generator(
        &mut self,
        index: usize,
    ) -> Result<(), crate::error::GameplayError> {
        let is_on = self.required_expression_truthy(
            index,
            "Generate guards",
            "GuardGenerator task is missing its Generate guards field",
        )?;
        let task_id = self.execution.tasks[index].task_state.task_id;
        let mut threshold = None;

        if let ObjectBehavior::GuardGenerator { state } =
            &mut self.execution.tasks[index].object.behavior
        {
            let step = state.step(is_on, task_id, &mut self.execution.object_events);

            self.execution.tasks[index].set_flag("isOn", step.is_on);
            self.execution.tasks[index].set_flag("isSpawned", step.is_spawned);
            self.execution.tasks[index].set_integer("nSpawns", i64::from(step.spawn_count));
            threshold = Some(step);
        }

        if threshold.is_none() {
            self.execution.tasks[index].set_flag("isOn", is_on);
        }

        self.sync_task_symbols(index);

        Ok(())
    }

    /// Reads a required expression field or reports an invalid value error.
    fn required_expression_truthy(
        &self,
        index: usize,
        field: &str,
        message: &str,
    ) -> Result<bool, crate::error::GameplayError> {
        self.expression_truthy(index, field).ok_or_else(|| {
            crate::error::GameplayError::without_offset(
                crate::error::GameplayErrorKind::InvalidValue,
                &self.execution.tasks[index].task_state.script_name,
                message,
            )
        })
    }
}

/// Reports whether one task declared an expression with the requested name.
fn has_expression(task: &crate::flow::state::FlowTask, name: &str) -> bool {
    task.task_state
        .expressions
        .iter()
        .any(|expression| expression.name == name)
}
