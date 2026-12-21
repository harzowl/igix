//! Script-driven cutscene playback transitions and active camera selection.

use crate::coords::local_to_raw;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::cutscene_pose::sample_camera_pose;
use super::runtime::MissionFlowRuntime;
use super::state::TaskKind;
use super::types::{CutsceneCameraPose, CutsceneFilterMode, MissionFlowTransition};

impl MissionFlowRuntime {
    /// Advances one `CutScene` run, reset, timeline and completion state.
    pub(super) fn step_cutscene(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let reset = self.expression_truthy(index, "Reset").unwrap_or(false);

        if reset {
            self.tasks[index].seconds = 0.0;
            self.tasks[index].cutscene_camera_entry = None;
            self.tasks[index].set_integer("nTick", 0);
            self.tasks[index].set_flag("isFinished", false);
            self.tasks[index].set_flag("isRun", false);
            self.tasks[index].last_run = false;
        }

        let parent_enabled = self.tasks[index]
            .container_ancestors
            .iter()
            .all(|parent| self.task_flag(*parent, "isRun"));

        if !parent_enabled {
            let parent_ready = self.tasks[index]
                .container_ancestors
                .iter()
                .all(|parent| self.tasks.get(*parent).is_none_or(|task| task.evaluated));

            if parent_ready {
                self.tasks[index].set_flag("isRun", false);
                self.tasks[index].last_run = false;
            }

            self.sync_task_symbols(index);

            return Ok(());
        }

        let time_scale = self.tasks[index]
            .reals
            .get("Time scale")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.tasks[index].script_name,
                    "CutScene task is missing its Time scale field",
                )
            })?;

        if !time_scale.is_finite() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.tasks[index].script_name,
                "CutScene task has a non-finite Time scale field",
            ));
        }

        let time_scale = time_scale.max(0.0);
        let has_run_expression = self.tasks[index]
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let requested = if has_run_expression {
            self.expression_truthy(index, "Run").unwrap_or(false)
        } else {
            self.task_flag(index, "isRun")
        };

        if requested != self.tasks[index].last_run {
            let name = if requested {
                "Start expression"
            } else {
                "Stop expression"
            };

            self.evaluate_named_expression(index, name)?;
        }

        let was_finished = self.task_flag(index, "isFinished");

        if requested && !was_finished {
            if let Some(duration) = self.tasks[index]
                .cutscene_timeline
                .as_ref()
                .map(|timeline| timeline.duration)
            {
                let seconds = self.tasks[index].seconds + delta_seconds;

                self.set_task_seconds(index, seconds);

                if seconds + 1.0e-9 >= duration {
                    self.set_task_seconds(index, duration);
                    self.tasks[index].set_flag("isFinished", true);
                }
            } else {
                let seconds = self.tasks[index].seconds + delta_seconds * time_scale;

                self.set_task_seconds(index, seconds);
            }
        } else if !requested
            && !was_finished
            && self.tasks[index].cutscene_timeline.is_none()
            && self.tasks[index].last_run
        {
            self.tasks[index].set_flag("isFinished", true);
        }

        self.tasks[index].set_flag("isRun", requested);

        let finished = self.task_flag(index, "isFinished");

        if finished && !self.tasks[index].last_finished {
            transitions.push(MissionFlowTransition::CutSceneFinished {
                script_name: self.tasks[index].script_name.clone(),
            });
        }

        self.tasks[index].last_finished = finished;
        self.tasks[index].last_run = requested;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Recomputes active cutscene state and camera pose from current task state.
    pub(super) fn update_cutscene_camera(&mut self) {
        let mut active = false;
        let mut pose = None;

        for index in 0..self.tasks.len() {
            if self.tasks[index].kind != TaskKind::CutScene {
                continue;
            }

            let running = self.tasks[index]
                .flags
                .get("isRun")
                .copied()
                .unwrap_or(false)
                && !self.tasks[index]
                    .flags
                    .get("isFinished")
                    .copied()
                    .unwrap_or(false)
                && self.tasks[index].container_ancestors.iter().all(|parent| {
                    self.tasks
                        .get(*parent)
                        .and_then(|task| task.flags.get("isRun"))
                        .copied()
                        .unwrap_or(false)
                });

            if !running {
                self.tasks[index].cutscene_camera_entry = None;

                continue;
            }

            active = true;

            let sampled = self.tasks[index]
                .cutscene_timeline
                .as_ref()
                .and_then(|timeline| {
                    sample_camera_pose(
                        timeline,
                        self.tasks[index].seconds,
                        &self.task_positions,
                        &self.task_initial_positions,
                        self.origin_engine,
                        self.camera_filter_mode,
                    )
                });

            if let Some(mut sampled_pose) = sampled {
                let entry_changed = self.tasks[index].cutscene_camera_entry
                    != Some(sampled_pose.camera_keyframe_index);

                if entry_changed {
                    if sampled_pose.filter_mode == CutsceneFilterMode::BandUpdate {
                        self.camera_filter_mode = next_camera_filter_mode(self.camera_filter_mode);
                    }

                    self.tasks[index].cutscene_camera_entry =
                        Some(sampled_pose.camera_keyframe_index);
                }

                sampled_pose.filter_mode_number = self.camera_filter_mode;
                pose = Some(sampled_pose);
            }
        }

        self.cutscene_active = active;
        self.cutscene_pose = pose;
    }

    /// Updates one level task's current position from render-local coordinates.
    pub fn set_task_position(&mut self, task_id: i32, position: WorldVector) {
        let raw = local_to_raw(position, self.origin_engine);

        self.task_positions.insert(
            task_id,
            igix_core::RawPosition {
                x: raw[0],
                y: raw[1],
                z: raw[2],
            },
        );
    }

    /// Reports whether a scripted cutscene is actively playing.
    #[must_use]
    pub fn cutscene_active(&self) -> bool {
        self.cutscene_active
    }

    /// Returns the current interpolated cutscene camera pose when active.
    #[must_use]
    pub fn cutscene_camera_pose(&self) -> Option<CutsceneCameraPose> {
        self.cutscene_pose
    }
}

/// Cycles the engine camera-filter mode counter through 1..=9.
fn next_camera_filter_mode(current: i32) -> i32 {
    if current < 9 { current + 1 } else { 1 }
}
