//! Script-driven cutscene playback transitions and active camera selection.

use crate::coords::WorldVectorExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::cutscene_pose::TaskRotation;
use super::runtime::MissionFlowRuntime;
use super::state::TaskKind;
use super::types::{CutsceneCameraPose, CutsceneFilterMode, MissionFlowTransition};

impl MissionFlowRuntime {
    /// Resolves the authored time-delta expression or falls back to the real tick delta.
    fn cutscene_time_advance(&self, index: usize, fallback: f64) -> Result<f64, GameplayError> {
        let has_expression = self.execution.tasks[index]
            .task_state
            .expressions
            .iter()
            .any(|expression| expression.name == "Time delta (seconds)");

        if !has_expression {
            return Ok(fallback);
        }

        let value = self
            .expression_number(index, "Time delta (seconds)")
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.execution.tasks[index].task_state.script_name,
                    "CutScene Time delta (seconds) expression did not evaluate to a number",
                )
            })?;

        if !value.is_finite() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.execution.tasks[index].task_state.script_name,
                "CutScene Time delta (seconds) expression produced a non-finite value",
            ));
        }

        Ok(value)
    }

    /// Advances one `CutScene` run, reset, timeline and completion state.
    pub(super) fn step_cutscene(
        &mut self,
        index: usize,
        delta_seconds: f64,
        transitions: &mut Vec<MissionFlowTransition>,
    ) -> Result<(), GameplayError> {
        let reset = self.expression_truthy(index, "Reset").unwrap_or(false);

        if reset {
            self.execution.tasks[index].runtime_state.seconds = 0.0;
            self.execution.tasks[index]
                .runtime_state
                .cutscene_camera_entry = None;
            self.execution.tasks[index].set_integer("nTick", 0);
            self.execution.tasks[index].set_flag("isFinished", false);
            self.execution.tasks[index].set_flag("isRun", false);
            self.execution.tasks[index].runtime_state.last_run = false;
        }

        let parent_enabled = self.execution.tasks[index]
            .runtime_state
            .container_ancestors
            .iter()
            .all(|parent| self.task_flag(*parent, "isRun"));

        if !parent_enabled {
            let parent_ready = self.execution.tasks[index]
                .runtime_state
                .container_ancestors
                .iter()
                .all(|parent| {
                    self.execution
                        .tasks
                        .get(*parent)
                        .is_none_or(|task| task.runtime_state.evaluated)
                });

            if parent_ready {
                self.execution.tasks[index].set_flag("isRun", false);
                self.execution.tasks[index].runtime_state.last_run = false;
            }

            self.sync_task_symbols(index);

            return Ok(());
        }

        let time_scale = self.execution.tasks[index]
            .task_state
            .reals
            .get("Time scale")
            .copied()
            .ok_or_else(|| {
                GameplayError::without_offset(
                    GameplayErrorKind::InvalidValue,
                    &self.execution.tasks[index].task_state.script_name,
                    "CutScene task is missing its Time scale field",
                )
            })?;

        if !time_scale.is_finite() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &self.execution.tasks[index].task_state.script_name,
                "CutScene task has a non-finite Time scale field",
            ));
        }

        let time_scale = time_scale.max(0.0);
        let has_run_expression = self.execution.tasks[index]
            .task_state
            .expressions
            .iter()
            .any(|expression| expression.name == "Run");
        let requested = if has_run_expression {
            self.expression_truthy(index, "Run").unwrap_or(false)
        } else {
            self.task_flag(index, "isRun")
        };

        if requested != self.execution.tasks[index].runtime_state.last_run {
            let name = if requested {
                "Start expression"
            } else {
                "Stop expression"
            };

            self.evaluate_named_expression(index, name)?;
        }

        let was_finished = self.task_flag(index, "isFinished");

        if requested && !was_finished {
            let fallback = if self.execution.tasks[index]
                .runtime_state
                .cutscene_timeline
                .is_some()
            {
                delta_seconds
            } else {
                delta_seconds * time_scale
            };
            let advance = self.cutscene_time_advance(index, fallback)?;
            let seconds = (self.execution.tasks[index].runtime_state.seconds + advance).max(0.0);
            let duration = self.execution.tasks[index]
                .runtime_state
                .cutscene_timeline
                .as_ref()
                .map(|timeline| timeline.duration);

            if let Some(duration) = duration
                && seconds + 1.0e-9 >= duration
            {
                self.set_task_seconds(index, duration);
                self.execution.tasks[index].set_flag("isFinished", true);
            } else {
                self.set_task_seconds(index, seconds);
            }
        } else if !requested
            && !was_finished
            && self.execution.tasks[index]
                .runtime_state
                .cutscene_timeline
                .is_none()
            && self.execution.tasks[index].runtime_state.last_run
        {
            self.execution.tasks[index].set_flag("isFinished", true);
        }

        self.execution.tasks[index].set_flag("isRun", requested);

        let finished = self.task_flag(index, "isFinished");

        if finished && !self.execution.tasks[index].runtime_state.last_finished {
            transitions.push(MissionFlowTransition::CutSceneFinished {
                script_name: self.execution.tasks[index].task_state.script_name.clone(),
            });
        }

        self.execution.tasks[index].runtime_state.last_finished = finished;
        self.execution.tasks[index].runtime_state.last_run = requested;
        self.sync_task_symbols(index);

        Ok(())
    }

    /// Recomputes active cutscene state and camera pose from current task state.
    pub(super) fn update_cutscene_camera(&mut self) {
        let mut active = false;
        let mut pose = None;

        for index in 0..self.execution.tasks.len() {
            if self.execution.tasks[index].kind != TaskKind::CutScene {
                continue;
            }

            let running = self.execution.tasks[index]
                .task_state
                .flags
                .get("isRun")
                .copied()
                .unwrap_or(false)
                && !self.execution.tasks[index]
                    .task_state
                    .flags
                    .get("isFinished")
                    .copied()
                    .unwrap_or(false)
                && self.execution.tasks[index]
                    .runtime_state
                    .container_ancestors
                    .iter()
                    .all(|parent| {
                        self.execution
                            .tasks
                            .get(*parent)
                            .and_then(|task| task.task_state.flags.get("isRun"))
                            .copied()
                            .unwrap_or(false)
                    });

            if !running {
                self.execution.tasks[index]
                    .runtime_state
                    .cutscene_camera_entry = None;

                continue;
            }

            active = true;

            let sampled = self.execution.tasks[index]
                .runtime_state
                .cutscene_timeline
                .as_ref()
                .and_then(|timeline| {
                    timeline.sample_camera_pose(
                        self.execution.tasks[index].runtime_state.seconds,
                        &self.subsystems.task_poses.positions,
                        &self.subsystems.task_poses.initial_positions,
                        &self.subsystems.task_poses.rotations,
                        &self.subsystems.task_poses.initial_rotations,
                        self.origin_engine,
                        self.subsystems.camera_filter_mode,
                    )
                });

            if let Some(mut sampled_pose) = sampled {
                let entry_changed = self.execution.tasks[index]
                    .runtime_state
                    .cutscene_camera_entry
                    != Some(sampled_pose.camera_keyframe_index);

                if entry_changed {
                    if sampled_pose.filter_mode == CutsceneFilterMode::BandUpdate {
                        self.subsystems.camera_filter_mode =
                            next_camera_filter_mode(self.subsystems.camera_filter_mode);
                    }

                    self.execution.tasks[index]
                        .runtime_state
                        .cutscene_camera_entry = Some(sampled_pose.camera_keyframe_index);
                }

                sampled_pose.filter_mode_number = self.subsystems.camera_filter_mode;
                pose = Some(sampled_pose);
            }
        }

        self.subsystems.cutscene_active = active;
        self.subsystems.cutscene_pose = pose;
    }

    /// Resolves the raw task index mapped to one script task id.
    fn raw_index_for_task_id(&self, task_id: i32) -> Option<usize> {
        self.subsystems
            .task_index
            .task_to_raw
            .get(&task_id)
            .copied()
    }

    /// Resolves the script task id mapped to one raw task index.
    fn task_id_for_raw_index(&self, raw_task_index: usize) -> Option<i32> {
        self.subsystems
            .task_index
            .raw_to_task_id
            .get(&raw_task_index)
            .copied()
    }

    /// Updates one level task's current position from render-local coordinates.
    pub fn set_task_position(&mut self, task_id: i32, position: WorldVector) {
        let raw = position.local_to_raw(self.origin_engine);
        let raw_task_index = self.raw_index_for_task_id(task_id);

        self.store_current_position(Some(task_id), raw_task_index, raw);
    }

    /// Updates one level task's current rotation from an engine quaternion.
    pub fn set_task_rotation(&mut self, task_id: i32, rotation: TaskRotation) {
        let raw_task_index = self.raw_index_for_task_id(task_id);

        self.store_current_rotation(Some(task_id), raw_task_index, rotation);
    }

    /// Updates one level task's current position and rotation.
    pub fn set_task_pose(&mut self, task_id: i32, position: WorldVector, rotation: TaskRotation) {
        self.set_task_position(task_id, position);
        self.set_task_rotation(task_id, rotation);
    }

    /// Updates one raw task's current position from render-local coordinates.
    pub fn set_task_position_by_raw_index(&mut self, raw_task_index: usize, position: WorldVector) {
        let raw = position.local_to_raw(self.origin_engine);
        let task_id = self.task_id_for_raw_index(raw_task_index);

        self.store_current_position(task_id, Some(raw_task_index), raw);
    }

    /// Updates one raw task's current rotation from an engine quaternion.
    pub fn set_task_rotation_by_raw_index(
        &mut self,
        raw_task_index: usize,
        rotation: TaskRotation,
    ) {
        let task_id = self.task_id_for_raw_index(raw_task_index);

        self.store_current_rotation(task_id, Some(raw_task_index), rotation);
    }

    /// Updates one raw task's current position and rotation.
    pub fn set_task_pose_by_raw_index(
        &mut self,
        raw_task_index: usize,
        position: WorldVector,
        rotation: TaskRotation,
    ) {
        self.set_task_position_by_raw_index(raw_task_index, position);
        self.set_task_rotation_by_raw_index(raw_task_index, rotation);
    }

    /// Stores one level task's initial position for cutscene link composition.
    pub fn seed_task_position(&mut self, task_id: i32, position: WorldVector) {
        let raw = position.local_to_raw(self.origin_engine);
        let raw_task_index = self.raw_index_for_task_id(task_id);

        self.store_initial_position(Some(task_id), raw_task_index, raw);
    }

    /// Stores one level task's initial rotation for cutscene link composition.
    pub fn seed_task_rotation(&mut self, task_id: i32, rotation: TaskRotation) {
        let raw_task_index = self.raw_index_for_task_id(task_id);

        self.store_initial_rotation(Some(task_id), raw_task_index, rotation);
    }

    /// Stores one raw task's initial position for attached-object composition.
    pub fn seed_task_position_by_raw_index(
        &mut self,
        raw_task_index: usize,
        position: WorldVector,
    ) {
        let raw = position.local_to_raw(self.origin_engine);
        let task_id = self.task_id_for_raw_index(raw_task_index);

        self.store_initial_position(task_id, Some(raw_task_index), raw);
    }

    /// Stores one raw task's initial rotation for attached-object composition.
    pub fn seed_task_rotation_by_raw_index(
        &mut self,
        raw_task_index: usize,
        rotation: TaskRotation,
    ) {
        let task_id = self.task_id_for_raw_index(raw_task_index);

        self.store_initial_rotation(task_id, Some(raw_task_index), rotation);
    }

    /// Records one current position in script-id and raw-index pose tables.
    fn store_current_position(
        &mut self,
        task_id: Option<i32>,
        raw_task_index: Option<usize>,
        raw: igix_core::RawPosition,
    ) {
        insert_pose_entry(&mut self.subsystems.task_poses.positions, task_id, raw);
        insert_pose_entry(
            &mut self.subsystems.raw_task_poses.positions,
            raw_task_index,
            raw,
        );
    }

    /// Records one current rotation in script-id and raw-index pose tables.
    fn store_current_rotation(
        &mut self,
        task_id: Option<i32>,
        raw_task_index: Option<usize>,
        rotation: TaskRotation,
    ) {
        insert_pose_entry(&mut self.subsystems.task_poses.rotations, task_id, rotation);
        insert_pose_entry(
            &mut self.subsystems.raw_task_poses.rotations,
            raw_task_index,
            rotation,
        );
    }

    /// Records one initial position in both current and initial pose tables.
    fn store_initial_position(
        &mut self,
        task_id: Option<i32>,
        raw_task_index: Option<usize>,
        raw: igix_core::RawPosition,
    ) {
        insert_pose_entry(
            &mut self.subsystems.task_poses.initial_positions,
            task_id,
            raw,
        );
        insert_pose_entry(
            &mut self.subsystems.raw_task_poses.initial_positions,
            raw_task_index,
            raw,
        );
        self.store_current_position(task_id, raw_task_index, raw);
    }

    /// Records one initial rotation in both current and initial pose tables.
    fn store_initial_rotation(
        &mut self,
        task_id: Option<i32>,
        raw_task_index: Option<usize>,
        rotation: TaskRotation,
    ) {
        insert_pose_entry(
            &mut self.subsystems.task_poses.initial_rotations,
            task_id,
            rotation,
        );
        insert_pose_entry(
            &mut self.subsystems.raw_task_poses.initial_rotations,
            raw_task_index,
            rotation,
        );
        self.store_current_rotation(task_id, raw_task_index, rotation);
    }

    /// Reports whether a scripted cutscene is actively playing.
    #[must_use]
    pub fn cutscene_active(&self) -> bool {
        self.subsystems.cutscene_active
    }

    /// Returns the current interpolated cutscene camera pose when active.
    #[must_use]
    pub fn cutscene_camera_pose(&self) -> Option<CutsceneCameraPose> {
        self.subsystems.cutscene_pose
    }
}

/// Inserts one optional-key pose value into a lookup table.
fn insert_pose_entry<K: std::hash::Hash + Eq, V>(
    map: &mut std::collections::HashMap<K, V>,
    key: Option<K>,
    value: V,
) {
    if let Some(key) = key {
        map.insert(key, value);
    }
}

/// Cycles the engine camera-filter mode counter through 1..=9.
fn next_camera_filter_mode(current: i32) -> i32 {
    if current < 9 { current + 1 } else { 1 }
}
