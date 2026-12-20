//! Specialized elevator, camera and guard-generator task steps.

use crate::flow::runtime::MissionFlowRuntime;
use crate::flow::types::MissionObjectEvent;

use super::state::ObjectBehavior;

impl MissionFlowRuntime {
    /// Advances camera sweep, view-cone detection and pose state.
    pub(super) fn step_scamera(&mut self, index: usize, delta_seconds: f64) {
        let was_detection = self.task_flag(index, "isDetection");
        let exploded = self.task_flag(index, "isExploded");
        let active = !exploded
            && self
                .expression_truthy(index, "On Expression")
                .unwrap_or(true);
        let observer = self.scamera_observer;

        self.tasks[index].object.camera_active = active;

        if let ObjectBehavior::Scamera { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(delta_seconds, active, exploded, observer);
            let detection = if observer.is_none() && active {
                was_detection
            } else {
                step.detection
            };

            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), detection);
            self.tasks[index]
                .flags
                .insert("isLastDetection".to_owned(), was_detection);
            self.tasks[index]
                .integers
                .insert("nDetectionTime".to_owned(), i64::from(step.detection_timer));
        } else {
            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), false);
            self.tasks[index]
                .flags
                .insert("isLastDetection".to_owned(), false);
        }

        if !active {
            self.tasks[index]
                .flags
                .insert("isDetection".to_owned(), false);
        }

        self.sync_task_symbols(index);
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
        let mut wanted = [false; 10];

        for (floor, value) in wanted.iter_mut().enumerate() {
            *value = self
                .expression_truthy(index, &format!("Wanted floor {floor}"))
                .unwrap_or(false);
        }

        let task_id = self.tasks[index].task_id;
        let previous_floor = self.tasks[index]
            .reals
            .get("vFloor")
            .copied()
            .unwrap_or(0.0);
        let mut arrived = None;

        if let ObjectBehavior::Elevator { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(can_start, &wanted, floor_up, floor_down);

            self.tasks[index]
                .flags
                .insert("isMoving".to_owned(), step.moving);
            self.tasks[index]
                .flags
                .insert("isStart".to_owned(), step.start_pulse);
            self.tasks[index]
                .flags
                .insert("isStop".to_owned(), step.stop_pulse);
            self.tasks[index]
                .integers
                .insert("nWantedFloor".to_owned(), i64::from(step.target_floor));

            for (floor, value) in wanted.iter().copied().enumerate() {
                self.tasks[index]
                    .flags
                    .insert(format!("isWantedFloor{floor}"), value);
            }

            if step.stop_pulse {
                arrived = Some(step.current_floor);
                self.tasks[index]
                    .reals
                    .insert("vLastFloor".to_owned(), previous_floor);
                self.tasks[index]
                    .reals
                    .insert("vFloor".to_owned(), f64::from(step.current_floor));
            }
        }

        if let Some(floor) = arrived {
            self.object_events
                .push(MissionObjectEvent::ElevatorArrived { task_id, floor });
        }

        self.sync_task_symbols(index);
    }

    /// Evaluates guard-generator enable state and instantiates templates.
    pub(super) fn step_guard_generator(&mut self, index: usize) {
        let is_on = self
            .expression_truthy(index, "Generate guards")
            .unwrap_or(false);
        let task_id = self.tasks[index].task_id;
        let mut threshold = None;

        if let ObjectBehavior::GuardGenerator { state } = &mut self.tasks[index].object.behavior {
            let step = state.step(is_on, task_id, &mut self.object_events);

            self.tasks[index]
                .flags
                .insert("isOn".to_owned(), step.is_on);
            self.tasks[index]
                .flags
                .insert("isSpawned".to_owned(), step.is_spawned);
            self.tasks[index]
                .integers
                .insert("nSpawns".to_owned(), i64::from(step.spawn_count));
            threshold = Some(step);
        }

        if threshold.is_none() {
            self.tasks[index].flags.insert("isOn".to_owned(), is_on);
        }

        self.sync_task_symbols(index);
    }
}

/// Reports whether one task declared an expression with the requested name.
fn has_expression(task: &crate::flow::state::FlowTask, name: &str) -> bool {
    task.expressions
        .iter()
        .any(|expression| expression.name == name)
}
