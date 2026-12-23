//! Mission mipmap-control sampling metadata.

use igix_mission::{MipMapControlRecord, MissionData};

use crate::error::{WorldError, WorldErrorKind};

/// Renderer mipmap sampling control derived from the mission `MipMapControl` task.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MipmapScene {
    /// Standard mipmapping LOD bias uploaded by the recovered control task.
    pub standard_lod_bias: f32,

    /// Trilinear mipmapping LOD bias preserved from the authored task.
    pub trilinear_lod_bias: f32,

    /// Authored `LOD blend` flag preserved from the task.
    pub lod_blend: bool,

    /// Authored mipmap mode selector preserved from the task.
    pub mipmap_mode: i32,
}

impl Default for MipmapScene {
    fn default() -> Self {
        Self {
            standard_lod_bias: 0.0,
            trilinear_lod_bias: 0.0,
            lod_blend: false,
            mipmap_mode: 0,
        }
    }
}

impl MipmapScene {
    /// Validates and selects the authored mission mipmap control.
    pub(crate) fn build(mission: &MissionData) -> Result<Self, WorldError> {
        let Some(record) = mission.environment_state.mipmap_control.as_ref() else {
            return Ok(Self::default());
        };

        Self::from_record(record)
    }

    /// Validates one extracted control record and converts it into scene state.
    fn from_record(record: &MipMapControlRecord) -> Result<Self, WorldError> {
        let context = format!("MipMapControl {}", record.header.script_name);

        if !record.standard_lod_bias.is_finite() || !record.trilinear_lod_bias.is_finite() {
            return Err(WorldError::context(
                WorldErrorKind::InvalidScene,
                &context,
                "mipmap LOD biases must be finite",
            ));
        }

        Ok(Self {
            standard_lod_bias: record.standard_lod_bias,
            trilinear_lod_bias: record.trilinear_lod_bias,
            lod_blend: record.lod_blend,
            mipmap_mode: record.mipmap_mode,
        })
    }
}

#[cfg(test)]
mod tests {
    use igix_mission::{MipMapControlRecord, TaskHeader};

    use super::MipmapScene;

    /// Builds one authored mipmap control record.
    fn record(standard: f32, trilinear: f32) -> MipMapControlRecord {
        MipMapControlRecord {
            header: TaskHeader {
                raw_task_index: 0,
                task_id: 1,
                script_name: "MipMapControl".to_owned(),
            },
            lod_blend: true,
            mipmap_mode: 1,
            standard_lod_bias: standard,
            trilinear_lod_bias: trilinear,
        }
    }

    #[test]
    fn authored_mipmap_bias_is_preserved() {
        let scene = MipmapScene::from_record(&record(-0.4, -0.5)).expect("valid mipmaps");

        assert_eq!(scene.standard_lod_bias, -0.4);
        assert_eq!(scene.trilinear_lod_bias, -0.5);
        assert!(scene.lod_blend);
        assert_eq!(scene.mipmap_mode, 1);
    }

    #[test]
    fn non_finite_mipmap_bias_fails_closed() {
        let error = MipmapScene::from_record(&record(f32::NAN, 0.0))
            .expect_err("non-finite bias must fail closed");

        assert!(error.reason().contains("finite"));
    }
}
