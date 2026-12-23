//! Typed `LODSettings` and `ModelLODSettings` task projections.

use igix_mission_derive::TaskExtractor;

use crate::value::TaskHeader;

/// Typed `LODSettings` task from mission object scripts.
///
/// Recovered `LODSettingsWriteHandler` converts the first six relative
/// distance fields with `* 0.02`, keeps the radius-influence field directly
/// and converts the ideal radius to raw units with `* 4096`.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [LodSettings], store = lod::lod_settings)]
pub struct LodSettingsRecord {
    /// Raw task metadata for `LodSettingsRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// First-switch distance relative to object radius for spline objects.
    #[task(field = "Distance to first switch, relative to object radius (Spline Objects)")]
    pub spline_first_switch_scale: f32,

    /// First-switch distance relative to object radius for rigid objects.
    #[task(field = "Distance to first switch, relative to object radius (Rigid Objects)")]
    pub rigid_first_switch_scale: f32,

    /// First-switch distance relative to object radius for bone objects.
    #[task(field = "Distance to first switch, relative to object radius (Bone Objects)")]
    pub bone_first_switch_scale: f32,

    /// Cutoff distance relative to object radius for spline objects.
    #[task(field = "Cutoff distance, relative to object radius (Spline Objects)")]
    pub spline_cutoff_scale: f32,

    /// Cutoff distance relative to object radius for rigid objects.
    #[task(field = "Cutoff distance, relative to object radius (Rigid Objects)")]
    pub rigid_cutoff_scale: f32,

    /// Cutoff distance relative to object radius for bone objects.
    #[task(field = "Cutoff distance, relative to object radius (Bone Objects)")]
    pub bone_cutoff_scale: f32,

    /// Authored degree to which object radius affects LOD selection.
    #[task(field = "Degree to which radius affects LOD")]
    pub radius_influence: f32,

    /// Authored ideal object radius in metres.
    #[task(field = "Ideal radius")]
    pub ideal_radius: f32,
}

/// Typed `ModelLODSettings` task from the global `lod.qvm` script.
#[derive(Debug, Clone, PartialEq, TaskExtractor)]
#[task(types = [ModelLodSettings], store = lod::model_lod_settings)]
pub struct ModelLodSettingsRecord {
    /// Raw task metadata for `ModelLodSettingsRecord`.
    #[task(header)]
    pub header: TaskHeader,

    /// Model stem receiving explicit distance thresholds.
    #[task(field = "Model", ty = StringShort)]
    pub model: String,

    /// Authored distance in metres to LOD 1.
    #[task(field = "Distance to LOD 1")]
    pub distance_to_lod1: f32,

    /// Authored distance in metres to LOD 2.
    #[task(field = "Distance to LOD 2")]
    pub distance_to_lod2: f32,

    /// Authored distance in metres to LOD 3.
    #[task(field = "Distance to LOD 3")]
    pub distance_to_lod3: f32,

    /// Authored distance in metres to LOD 4.
    #[task(field = "Distance to LOD 4")]
    pub distance_to_lod4: f32,

    /// Authored cutoff distance in metres beyond which the model is culled.
    #[task(field = "Distance to cutoff")]
    pub distance_to_cutoff: f32,
}

#[cfg(test)]
mod tests {
    use igix_qvm::{RecordedCall, Value};

    use crate::MissionData;

    use super::ModelLodSettingsRecord;

    /// Builds one float task argument.
    fn float(value: f32) -> Value {
        Value::Float { value }
    }

    /// Builds one string task argument.
    fn string(text: &str) -> Value {
        Value::String {
            text: text.to_owned(),
        }
    }

    /// Builds one `Task_New` call for the supplied type and fields.
    fn task_call(type_name: &str, task_id: i32, fields: Vec<Value>) -> RecordedCall {
        let mut arguments = vec![
            Value::Int { value: task_id },
            string(type_name),
            string("instance"),
        ];

        arguments.extend(fields);

        RecordedCall {
            script: "test/lod.qvm".to_owned(),
            pc: 4,
            name: "Task_New".to_owned(),
            arguments,
        }
    }

    /// Builds a minimal manifest callback.
    fn manifest_call() -> RecordedCall {
        let arguments = vec![
            Value::Int { value: 1 },
            string("name"),
            string("description"),
            string(""),
            Value::Int { value: 2 },
            string("missions/location0/level1"),
            string("missions/location0/common"),
            string("missions/location0/level1"),
            string("location0"),
            string("level1"),
            string("mission1.spr"),
        ];

        RecordedCall {
            script: "test/mission.qvm".to_owned(),
            pc: 4,
            name: "DefineMission".to_owned(),
            arguments,
        }
    }

    #[test]
    fn extracts_lod_settings_threshold_fields() {
        let call = task_call(
            "LODSettings",
            -1,
            vec![
                float(50.0),
                float(65.0),
                float(70.0),
                float(2450.0),
                float(2500.0),
                float(1600.0),
                float(0.25),
                float(15.0),
            ],
        );
        let data = MissionData::extract(&[manifest_call(), call]).expect("lod settings");

        let record = data.lod_state.lod_settings.expect("lod settings record");

        assert_eq!(record.spline_first_switch_scale, 50.0);
        assert_eq!(record.rigid_first_switch_scale, 65.0);
        assert_eq!(record.bone_first_switch_scale, 70.0);
        assert_eq!(record.spline_cutoff_scale, 2450.0);
        assert_eq!(record.rigid_cutoff_scale, 2500.0);
        assert_eq!(record.bone_cutoff_scale, 1600.0);
        assert_eq!(record.radius_influence, 0.25);
        assert_eq!(record.ideal_radius, 15.0);
    }

    #[test]
    fn extracts_model_lod_settings_and_preserves_raw_thresholds() {
        let call = task_call(
            "ModelLODSettings",
            -1,
            vec![
                string("300_01_1"),
                float(7.0),
                float(17.0),
                float(30.0),
                float(35.0),
                float(50.0),
            ],
        );
        let data = MissionData::extract(&[manifest_call(), call]).expect("model lod settings");

        assert_eq!(data.lod_state.model_lod_settings.len(), 1);

        let record: &ModelLodSettingsRecord = &data.lod_state.model_lod_settings[0];

        assert_eq!(record.model, "300_01_1");
        assert_eq!(record.distance_to_lod1, 7.0);
        assert_eq!(record.distance_to_lod2, 17.0);
        assert_eq!(record.distance_to_lod3, 30.0);
        assert_eq!(record.distance_to_lod4, 35.0);
        assert_eq!(record.distance_to_cutoff, 50.0);
    }

    #[test]
    fn malformed_lod_task_fields_fail_closed() {
        let lod_settings = task_call("LODSettings", -1, vec![float(1.0)]);
        let model_lod = task_call("ModelLODSettings", -1, vec![string("300_01_1")]);

        assert!(MissionData::extract(&[manifest_call(), lod_settings]).is_err());
        assert!(MissionData::extract(&[manifest_call(), model_lod]).is_err());
    }
}
