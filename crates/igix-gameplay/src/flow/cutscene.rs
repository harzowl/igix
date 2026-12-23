//! Script-driven cutscene camera timelines, playback and active pose sampling.

use std::collections::HashMap;

use igix_core::RawPosition;
use igix_mission::{MissionData, TaskTree, TaskType, ordered_spline_waypoints};

use super::types::{CutsceneFilterColor, CutsceneFilterMode};
use crate::coords::ObjectPositionExt;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::mission::{GameplayFieldValue, GameplayTaskRecord};

use super::objects::init::{field_bool, field_float, field_int, field_position, field_text};
use super::objects::spline::SplinePath;

/// Upper bound for relative timeline Euler angle normalization.
const ANGLE_WRAP_HIGH: f64 = std::f64::consts::PI;

/// Lower bound for relative timeline Euler angle normalization.
const ANGLE_WRAP_LOW: f64 = -std::f64::consts::PI;

/// Full-turn angular step used by timeline angle normalization.
const ANGLE_WRAP_STEP: f64 = std::f64::consts::TAU;

/// Camera keyframe angles, field of view, timing, link targets and camera shake.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct EditCameraKeyframeMotion {
    /// Interpolated Alpha Euler angle in radians.
    pub(super) alpha: f64,

    /// Interpolated Beta Euler angle in radians.
    pub(super) beta: f64,

    /// Interpolated Gamma Euler angle in radians.
    pub(super) gamma: f64,

    /// Loaded field-of-view multiplier.
    pub(super) fov: f64,

    /// Timeline start time in seconds after time-scale scaling.
    pub(super) start_time: f64,

    /// Linked level task id used to follow a moving origin, or `-1`.
    pub(super) link_task_id: i32,

    /// Look-at target level task id, or `-1`.
    pub(super) target_task_id: i32,

    /// Whether this keyframe participates in smooth spline blending.
    pub(super) smooth_to_next: bool,

    /// Whether linked-task translation is sampled every frame.
    pub(super) update_link_continuously: bool,

    /// Whether look-at target position is sampled every frame.
    pub(super) update_target_continuously: bool,

    /// Authored line/band filter strength.
    pub(super) noise: f64,

    /// Authored camera-shake strength.
    pub(super) camera_shake: f64,
}

/// Raw camera keyframe authored on one `EditCamera` task.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct EditCameraKeyframe {
    /// Raw z-up world position at the keyframe.
    pub(super) position: RawPosition,

    /// Camera keyframe angles, field of view, timing, link targets and camera shake.
    pub(super) motion: EditCameraKeyframeMotion,

    /// Authored full-screen camera filter mode.
    pub(super) filter_mode: CutsceneFilterMode,

    /// Authored full-screen camera filter tint.
    pub(super) filter_color: CutsceneFilterColor,

    /// Authored time of day in hours, or negative to use the cutscene default.
    pub(super) time_of_day: f64,
}

/// Authored `CutScene` camera timeline built from its descendant `EditCamera` tasks.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CutsceneTimeline {
    /// Flattened camera keyframes in authored play order.
    pub(super) cameras: Vec<EditCameraKeyframe>,

    /// Total scaled timeline duration in seconds.
    pub(super) duration: f64,

    /// Authored viewport height factor before fade scaling.
    pub(super) viewport_height_factor: f64,

    /// Authored fade-in duration for letterbox viewport height.
    pub(super) viewport_fade_in_seconds: f64,

    /// Authored fade-out duration for letterbox viewport height.
    pub(super) viewport_fade_out_seconds: f64,

    /// Authored default time of day used when a camera keyframe requests it.
    pub(super) default_time_of_day: f64,
}

/// Reads one required finite real field for a cutscene task family.
fn required_finite_float(
    record: &GameplayTaskRecord,
    field: &str,
    task_type: &str,
) -> Result<f64, GameplayError> {
    let value = field_float(record, field)
        .ok_or_else(|| GameplayError::missing_field(record, task_type, field))?;

    if !value.is_finite() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!("{task_type} task has a non-finite {field} field"),
        ));
    }

    Ok(f64::from(value))
}

/// Reads one required finite real field from an `EditCamera` task.
fn required_float(record: &GameplayTaskRecord, field: &str) -> Result<f64, GameplayError> {
    required_finite_float(record, field, "EditCamera")
}

/// Reads one required integer field from an `EditCamera` task.
fn required_int(record: &GameplayTaskRecord, field: &str) -> Result<i32, GameplayError> {
    field_int(record, field)
        .ok_or_else(|| GameplayError::missing_field(record, "EditCamera", field))
}

/// Reads one required boolean field from an `EditCamera` task.
fn required_bool(record: &GameplayTaskRecord, field: &str) -> Result<bool, GameplayError> {
    field_bool(record, field)
        .ok_or_else(|| GameplayError::missing_field(record, "EditCamera", field))
}

/// One parsed `EditCamera` filter mode and clamped RGB tint.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CameraFilter {
    /// Full-screen filter operation selected by the task's `FILTER` token.
    mode: CutsceneFilterMode,

    /// RGB tint clamped into the unit display range.
    color: CutsceneFilterColor,
}

/// Reads one required authored `EditCamera` filter mode and RGB tint.
fn parse_camera_filter(record: &GameplayTaskRecord) -> Result<CameraFilter, GameplayError> {
    let token = field_text(record, "FILTER")
        .ok_or_else(|| GameplayError::missing_field(record, "EditCamera", "FILTER"))?;
    let mode = CutsceneFilterMode::from_token(&token).ok_or_else(|| {
        GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            format!("EditCamera task has unknown FILTER value '{token}'"),
        )
    })?;
    let color = match record.field("Filter color").map(|field| &field.value) {
        Some(GameplayFieldValue::Color { value }) => CutsceneFilterColor {
            red: f64::from(value.red.clamp(0.0, 1.0)),
            green: f64::from(value.green.clamp(0.0, 1.0)),
            blue: f64::from(value.blue.clamp(0.0, 1.0)),
        },
        _ => {
            return Err(GameplayError::missing_field(
                record,
                "EditCamera",
                "Filter color",
            ));
        }
    };

    Ok(CameraFilter { mode, color })
}

/// Reads and validates one authored `EditCamera` keyframe.
fn parse_edit_camera(
    record: &GameplayTaskRecord,
    start_time: f64,
) -> Result<EditCameraKeyframe, GameplayError> {
    let position = field_position(record, "Position")
        .ok_or_else(|| GameplayError::missing_field(record, "EditCamera", "Position"))?;
    let alpha = required_float(record, "Alpha")?;
    let beta = required_float(record, "Beta")?;
    let gamma = required_float(record, "Gamma")?;
    let fov = required_float(record, "FOV")?;
    let duration = required_float(record, "Duration")?;

    validate_camera_timing(record, fov, duration)?;

    let link_task_id = required_int(record, "Link task ID")?;
    let target_task_id = required_int(record, "Target task ID")?;
    let smooth_to_next = required_bool(record, "Smooth to next")?;
    let update_link_continuously = required_bool(record, "Update link continously")?;
    let update_target_continuously = required_bool(record, "Update target continously")?;

    let time_of_day = required_float(record, "Time of day (-1 means use default)")?;

    let appearance = parse_camera_appearance(record)?;

    Ok(EditCameraKeyframe {
        position: position.raw(),
        motion: EditCameraKeyframeMotion {
            alpha,
            beta,
            gamma,
            fov,
            start_time,
            link_task_id,
            target_task_id,
            smooth_to_next,
            update_link_continuously,
            update_target_continuously,
            noise: appearance.noise,
            camera_shake: appearance.camera_shake,
        },
        filter_mode: appearance.filter.mode,
        filter_color: appearance.filter.color,
        time_of_day,
    })
}

/// Rejects non-positive FOV or negative duration on an `EditCamera` task.
fn validate_camera_timing(
    record: &GameplayTaskRecord,
    fov: f64,
    duration: f64,
) -> Result<(), GameplayError> {
    if fov <= 0.0 || duration < 0.0 {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            "EditCamera task has an invalid FOV or Duration field",
        ));
    }

    Ok(())
}

/// Parsed filter mode, colour and clamped strength values for one camera keyframe.
struct CameraAppearance {
    /// Full-screen filter mode and tint colour.
    filter: CameraFilter,

    /// Clamped noise amplitude.
    noise: f64,

    /// Clamped camera-shake amplitude.
    camera_shake: f64,
}

/// Reads an `EditCamera` filter and clamped noise and shake strengths.
fn parse_camera_appearance(record: &GameplayTaskRecord) -> Result<CameraAppearance, GameplayError> {
    let filter = parse_camera_filter(record)?;
    let noise = required_float(record, "Noise")?.max(0.0);
    let camera_shake = required_float(record, "Camera shake")?.max(0.0);

    Ok(CameraAppearance {
        filter,
        noise,
        camera_shake,
    })
}

/// Recursively collects descendant `EditCamera` keyframes in authored order.
fn collect_camera_keyframes(
    tree: &TaskTree,
    by_raw: &HashMap<usize, &GameplayTaskRecord>,
    parent: usize,
    cursor: &mut f64,
    time_scale: f64,
    cameras: &mut Vec<EditCameraKeyframe>,
) -> Result<(), GameplayError> {
    for &child in tree.children(parent) {
        let Some(record) = by_raw.get(&child) else {
            continue;
        };

        if TaskType::from_name(&record.type_name) != Some(TaskType::EditCamera) {
            continue;
        }

        let mut camera = parse_edit_camera(record, *cursor)?;
        let duration = required_float(record, "Duration")?;

        *cursor += duration * time_scale;
        camera.motion.start_time = camera.motion.start_time.max(0.0);
        cameras.push(camera);
        collect_camera_keyframes(tree, by_raw, child, cursor, time_scale, cameras)?;
    }

    Ok(())
}

/// Wraps each keyframe Euler angle relative to the previous entry into one turn.
fn normalize_camera_angles(cameras: &mut [EditCameraKeyframe]) {
    if cameras.len() <= 1 {
        return;
    }

    let mut previous = (
        cameras[0].motion.alpha,
        cameras[0].motion.beta,
        cameras[0].motion.gamma,
    );

    for camera in cameras.iter_mut().skip(1) {
        for (value, previous_value) in [
            (&mut camera.motion.alpha, previous.0),
            (&mut camera.motion.beta, previous.1),
            (&mut camera.motion.gamma, previous.2),
        ] {
            while *value - previous_value > ANGLE_WRAP_HIGH {
                *value -= ANGLE_WRAP_STEP;
            }

            while *value - previous_value < ANGLE_WRAP_LOW {
                *value += ANGLE_WRAP_STEP;
            }
        }

        previous = (camera.motion.alpha, camera.motion.beta, camera.motion.gamma);
    }
}

/// Reads one required finite real field from a `CutScene` task.
fn required_cutscene_float(record: &GameplayTaskRecord, field: &str) -> Result<f64, GameplayError> {
    required_finite_float(record, field, "CutScene")
}

/// Requires the authored `Time delta (seconds)` expression field to exist.
fn validate_cutscene_time_delta(record: &GameplayTaskRecord) -> Result<(), GameplayError> {
    match record
        .field("Time delta (seconds)")
        .map(|field| &field.value)
    {
        Some(GameplayFieldValue::Expression { .. }) => Ok(()),
        Some(_) => Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            "CutScene task Time delta (seconds) field is not an expression string",
        )),
        None => Err(GameplayError::missing_field(
            record,
            "CutScene",
            "Time delta (seconds)",
        )),
    }
}

impl CutsceneTimeline {
    /// Builds one cutscene timeline from its authored child `EditCamera` tasks.
    pub(super) fn build(
        by_raw: &HashMap<usize, &GameplayTaskRecord>,
        tree: &TaskTree,
        record: &GameplayTaskRecord,
    ) -> Result<Option<Self>, GameplayError> {
        let time_scale = field_float(record, "Time scale")
            .ok_or_else(|| GameplayError::missing_field(record, "CutScene", "Time scale"))?;

        if !time_scale.is_finite() {
            return Err(GameplayError::without_offset(
                GameplayErrorKind::InvalidValue,
                &record.header.script_name,
                "CutScene task has a non-finite Time scale field",
            ));
        }

        let viewport_height_factor =
            required_cutscene_float(record, "Viewport height factor")?.clamp(0.0, 1.0);
        let viewport_fade_in_seconds =
            required_cutscene_float(record, "Viewport height factor fade in time")?.max(0.0);
        let viewport_fade_out_seconds =
            required_cutscene_float(record, "Viewport height factor fade out time")?.max(0.0);
        let default_time_of_day = required_cutscene_float(record, "Time of day")?;

        validate_cutscene_time_delta(record)?;

        let mut cameras = Vec::new();
        let mut cursor = 0.0;

        collect_camera_keyframes(
            tree,
            by_raw,
            record.header.raw_task_index,
            &mut cursor,
            f64::from(time_scale.max(0.0)),
            &mut cameras,
        )?;

        if cameras.is_empty() {
            return Ok(None);
        }

        normalize_camera_angles(&mut cameras);

        Ok(Some(Self {
            cameras,
            duration: cursor,
            viewport_height_factor,
            viewport_fade_in_seconds,
            viewport_fade_out_seconds,
            default_time_of_day,
        }))
    }
}

/// Reads the required authored cutscene start offset in seconds.
pub(super) fn cutscene_start_seconds(record: &GameplayTaskRecord) -> Result<f64, GameplayError> {
    let value = field_float(record, "Start time (seconds)")
        .ok_or_else(|| GameplayError::missing_field(record, "CutScene", "Start time (seconds)"))?;

    if !value.is_finite() {
        return Err(GameplayError::without_offset(
            GameplayErrorKind::InvalidValue,
            &record.header.script_name,
            "CutScene task has a non-finite Start time (seconds) field",
        ));
    }

    Ok(f64::from(value))
}

/// Initial task positions collected by script id and raw task index.
pub(super) struct CollectedTaskPositions {
    /// Initial positions keyed by raw mission task index.
    pub(super) raw_positions: HashMap<usize, RawPosition>,

    /// Initial positions keyed by non-negative script task id.
    pub(super) task_positions: HashMap<i32, RawPosition>,
}

impl CollectedTaskPositions {
    /// Collects initial raw positions for cutscene and attached-object queries.
    pub(super) fn collect(
        mission: &MissionData,
        tree: &TaskTree,
        projected: &[GameplayTaskRecord],
    ) -> Self {
        let mut collected = Self {
            raw_positions: HashMap::new(),
            task_positions: HashMap::new(),
        };

        for record in projected {
            collected.insert_record(record);
        }

        collected.insert_train_rail_positions(mission, tree);

        collected
    }

    /// Inserts one projected record's authored position when declared.
    fn insert_record(&mut self, record: &GameplayTaskRecord) {
        let Some(position) = task_record_position(record) else {
            return;
        };

        self.raw_positions
            .insert(record.header.raw_task_index, position);

        if record.header.task_id >= 0 {
            self.task_positions.insert(record.header.task_id, position);
        }
    }

    /// Inserts rail-sampled positions for trains without an authored position.
    fn insert_train_rail_positions(&mut self, mission: &MissionData, tree: &TaskTree) {
        let mut splines: HashMap<i32, Option<SplinePath>> = HashMap::new();

        for train in &mission.model_state.trains {
            if self
                .raw_positions
                .contains_key(&train.header.raw_task_index)
                || (train.header.task_id >= 0
                    && self.task_positions.contains_key(&train.header.task_id))
            {
                continue;
            }

            let path = splines
                .entry(train.parameters.railroad_task_id)
                .or_insert_with(|| {
                    build_rail_path(mission, tree, train.parameters.railroad_task_id)
                });
            let Some(position) = sample_train_rail_position(path.as_ref(), train) else {
                continue;
            };

            self.raw_positions
                .insert(train.header.raw_task_index, position);

            if train.header.task_id >= 0 {
                self.task_positions.insert(train.header.task_id, position);
            }
        }
    }
}

/// Samples one train's authored track distance along its resolved rail path.
fn sample_train_rail_position(
    path: Option<&SplinePath>,
    train: &igix_mission::TrainRecord,
) -> Option<RawPosition> {
    let path = path?;
    let total = path.total_length();

    if total <= 1.0e-9 {
        return None;
    }

    let mut distance = f64::from(train.parameters.track_position) % total;

    if distance < 0.0 {
        distance += total;
    }

    path.sample_position(distance)
}

/// Resolves one rail spline path by script task id.
fn build_rail_path(mission: &MissionData, tree: &TaskTree, task_id: i32) -> Option<SplinePath> {
    let spline = mission
        .effect_state
        .spline_objects
        .iter()
        .find(|spline| spline.header.task_id == task_id)?;
    let ordered = ordered_spline_waypoints(mission, tree, spline.header.raw_task_index);

    SplinePath::build(spline, &ordered)
}

/// Reads one authored world position field from a projected task record.
fn task_record_position(record: &GameplayTaskRecord) -> Option<RawPosition> {
    for name in ["Position", "Position start", "Holder Position"] {
        if let Some(position) = field_position(record, name) {
            return Some(position.raw());
        }
    }

    None
}
