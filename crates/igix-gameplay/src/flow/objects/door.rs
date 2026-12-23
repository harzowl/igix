//! Loaded `Door` placement geometry and scripted open-pose evaluation.

use igix_core::EnginePosition;
use igix_mission::{MissionData, OrientationAngles};

use crate::coords::ObjectPositionExt;
use crate::flow::types::ScriptedObjectPose;
use crate::mission::GameplayTaskRecord;
use crate::player::WorldVector;

/// Loaded door placement and authored slide/swing motion fields.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::flow) struct DoorState {
    /// Render-local closed door position.
    start: WorldVector,

    /// Local raw X slide distance in metres at full open progress.
    stop_x: f32,

    /// Local raw Y slide distance in metres at full open progress.
    stop_y: f32,

    /// Swing angle in degrees at full open progress.
    max_angle: f32,

    /// Authored closed raw-axis Euler orientation.
    orientation: OrientationAngles,
}

impl DoorState {
    /// Loads door geometry from the typed mission catalog when present.
    pub(in crate::flow) fn from_mission(
        mission: &MissionData,
        record: &GameplayTaskRecord,
        origin_engine: EnginePosition,
    ) -> Option<Self> {
        let door = mission
            .world_state
            .doors
            .iter()
            .find(|door| door.header.raw_task_index == record.header.raw_task_index)?;

        Some(Self {
            start: door.position_start.object_to_local(origin_engine),
            stop_x: door.track.stop_x,
            stop_y: door.track.stop_y,
            max_angle: door.state.max_angle,
            orientation: door.orientation,
        })
    }

    /// Returns the authored closed render-local door position used for sounds.
    pub(in crate::flow) fn sound_position(&self) -> WorldVector {
        self.start
    }

    /// Computes the current render-local pose for one normalized open progress.
    pub(in crate::flow) fn pose(
        &self,
        raw_task_index: usize,
        task_id: i32,
        progress: f32,
    ) -> ScriptedObjectPose {
        let progress = progress.clamp(0.0, 1.0);
        let mut position = self.start;
        let mut orientation = self.orientation;

        if self.max_angle.abs() > 1.0e-5 {
            orientation.third += self.max_angle.to_radians() * progress;
        } else {
            let yaw = f64::from(self.orientation.third);
            let (sin, cos) = yaw.sin_cos();
            let local_x = f64::from(self.stop_x) * f64::from(progress);
            let local_y = f64::from(self.stop_y) * f64::from(progress);
            let rotated_x = local_x * cos - local_y * sin;
            let rotated_y = local_x * sin + local_y * cos;

            position.x += rotated_x;
            position.z -= rotated_y;
        }

        ScriptedObjectPose {
            raw_task_index,
            task_id,
            position,
            orientation,
        }
    }
}
