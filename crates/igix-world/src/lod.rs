//! Mission LOD scale settings, explicit model distance thresholds and selection.

use std::collections::BTreeMap;

use igix_mission::{LodSettingsRecord, MissionData, ModelLodSettingsRecord};

use crate::error::{WorldError, WorldErrorKind};

/// Maximum loaded LOD model slots per registry entry.
pub const MAX_MODEL_LOD_LEVELS: usize = 5;

/// Authored relative distance scale applied by `LODSettingsWriteHandler`.
const LOD_SCALE_CONVERSION: f32 = 0.02;

/// Mesh family selecting its authored LOD scale category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailMeshCategory {
    /// Spline-object mesh using the recovered spline category.
    Spline,

    /// Rigid object/model mesh using the recovered rigid category.
    Rigid,

    /// Bone/skinned object mesh using the recovered bone category.
    Bone,
}

/// First-switch and cutoff scales for one authored object category.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailScaleCategory {
    /// Distance to first detail switch relative to object radius.
    pub first_switch: f32,

    /// Cutoff distance relative to object radius.
    pub cutoff: f32,
}

/// Engine-default detail scales before any authored `LODSettings` task applies.
const DEFAULT_DETAIL_SCALES: DetailScales = DetailScales {
    spline: DetailScaleCategory {
        first_switch: 0.5,
        cutoff: 1000.0,
    },
    rigid: DetailScaleCategory {
        first_switch: 0.5,
        cutoff: 1000.0,
    },
    bone: DetailScaleCategory {
        first_switch: 0.5,
        cutoff: 1000.0,
    },
    radius_influence: 1.0,
    ideal_radius: 4.0,
};

/// Global `LODSettings` scales and radius reference in engine metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailScales {
    /// Spline-object detail scales.
    pub spline: DetailScaleCategory,

    /// Rigid-object detail scales.
    pub rigid: DetailScaleCategory,

    /// Bone-object detail scales.
    pub bone: DetailScaleCategory,

    /// Authored weight of object radius in the implicit LOD metric.
    pub radius_influence: f32,

    /// Ideal object radius in metres used by the implicit LOD metric.
    pub ideal_radius: f32,
}

impl DetailScales {
    /// Returns the authored scale category for one mesh family.
    #[must_use]
    pub fn category(&self, category: DetailMeshCategory) -> DetailScaleCategory {
        match category {
            DetailMeshCategory::Spline => self.spline,
            DetailMeshCategory::Rigid => self.rigid,
            DetailMeshCategory::Bone => self.bone,
        }
    }

    /// Validates one authored `LODSettings` record and applies its conversion.
    fn from_record(record: &LodSettingsRecord) -> Result<Self, WorldError> {
        let context = format!("LODSettings {}", record.header.script_name);
        let values = [
            record.spline_first_switch_scale,
            record.rigid_first_switch_scale,
            record.bone_first_switch_scale,
            record.spline_cutoff_scale,
            record.rigid_cutoff_scale,
            record.bone_cutoff_scale,
            record.radius_influence,
            record.ideal_radius,
        ];

        for (index, value) in values.iter().enumerate() {
            if !value.is_finite() {
                return Err(invalid_lod(
                    &context,
                    format!("field {index} must be finite"),
                ));
            }
        }

        if record.spline_first_switch_scale <= 0.0
            || record.rigid_first_switch_scale <= 0.0
            || record.bone_first_switch_scale <= 0.0
        {
            return Err(invalid_lod(
                &context,
                "detail first-switch scales must be positive",
            ));
        }

        if record.spline_cutoff_scale < 0.0
            || record.rigid_cutoff_scale < 0.0
            || record.bone_cutoff_scale < 0.0
        {
            return Err(invalid_lod(
                &context,
                "detail cutoff scales must be non-negative",
            ));
        }

        if record.ideal_radius <= 0.0 {
            return Err(invalid_lod(&context, "ideal radius must be positive"));
        }

        Ok(Self {
            spline: DetailScaleCategory {
                first_switch: record.spline_first_switch_scale * LOD_SCALE_CONVERSION,
                cutoff: record.spline_cutoff_scale * LOD_SCALE_CONVERSION,
            },
            rigid: DetailScaleCategory {
                first_switch: record.rigid_first_switch_scale * LOD_SCALE_CONVERSION,
                cutoff: record.rigid_cutoff_scale * LOD_SCALE_CONVERSION,
            },
            bone: DetailScaleCategory {
                first_switch: record.bone_first_switch_scale * LOD_SCALE_CONVERSION,
                cutoff: record.bone_cutoff_scale * LOD_SCALE_CONVERSION,
            },
            radius_influence: record.radius_influence,
            ideal_radius: record.ideal_radius,
        })
    }
}

impl Default for DetailScales {
    fn default() -> Self {
        DEFAULT_DETAIL_SCALES
    }
}

/// Effective explicit distance thresholds in metres after monotonic clamping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelLodThresholds {
    /// Distance to LOD 1 in metres.
    pub lod1: f32,

    /// Distance to LOD 2 in metres.
    pub lod2: f32,

    /// Distance to LOD 3 in metres.
    pub lod3: f32,

    /// Distance to LOD 4 in metres.
    pub lod4: f32,

    /// Cutoff distance in metres beyond which the model is culled.
    pub cutoff: f32,
}

impl ModelLodThresholds {
    /// Validates authored thresholds and applies recovered monotonic clamping.
    fn from_record(record: &ModelLodSettingsRecord) -> Result<Self, WorldError> {
        let context = format!(
            "ModelLODSettings {} ({})",
            record.model, record.header.script_name
        );
        let fields = [
            record.distance_to_lod1,
            record.distance_to_lod2,
            record.distance_to_lod3,
            record.distance_to_lod4,
            record.distance_to_cutoff,
        ];

        for (index, value) in fields.iter().enumerate() {
            if !value.is_finite() || *value < 0.0 {
                return Err(invalid_lod(
                    &context,
                    format!("threshold {index} must be finite and non-negative"),
                ));
            }
        }

        let mut clamped = fields;

        for index in 1..clamped.len() {
            if clamped[index] < clamped[index - 1] {
                clamped[index] = clamped[index - 1];
            }
        }

        Ok(Self {
            lod1: clamped[0],
            lod2: clamped[1],
            lod3: clamped[2],
            lod4: clamped[3],
            cutoff: clamped[4],
        })
    }
}

/// One resolved LOD model mesh attached to a model registry entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelLodLevel {
    /// Model stem naming this LOD mesh.
    pub model_name: String,

    /// Index into `WorldGeometry::models`.
    pub mesh_index: usize,

    /// Recovered detail complexity used by the implicit metric.
    pub complexity: u32,
}

/// One model registry entry with optional explicit thresholds and loaded LODs.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelLodEntry {
    /// Model stem registered by placements.
    pub model_name: String,

    /// Explicit `ModelLODSettings` thresholds when authored.
    pub thresholds: Option<ModelLodThresholds>,

    /// Loaded LOD mesh levels starting with LOD 0.
    pub levels: Vec<ModelLodLevel>,
}

/// Mission model LOD settings, loaded chains and selection metric state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LodScene {
    /// Global `LODSettings` scale fields or recovered engine defaults.
    pub scales: DetailScales,

    /// Model registry entries keyed by upper-case model stem.
    pub entries: BTreeMap<String, ModelLodEntry>,

    /// Per-placement deformed mesh indices for generated spline LOD chains.
    pub generated_mesh_levels: BTreeMap<usize, Vec<usize>>,
}

impl LodScene {
    /// Builds validated LOD settings from typed mission records.
    pub fn build(mission: &MissionData) -> Result<Self, WorldError> {
        Self::from_records(
            mission.lod_state.lod_settings.as_ref(),
            &mission.lod_state.model_lod_settings,
        )
    }

    /// Builds validated LOD settings from raw typed records.
    pub(crate) fn from_records(
        lod_settings: Option<&LodSettingsRecord>,
        model_lod_settings: &[ModelLodSettingsRecord],
    ) -> Result<Self, WorldError> {
        let scales = match lod_settings {
            Some(record) => DetailScales::from_record(record)?,
            None => DetailScales::default(),
        };
        let mut entries = BTreeMap::new();

        for record in model_lod_settings {
            let model_name = record.model.trim();

            if model_name.is_empty() {
                return Err(invalid_lod(
                    "ModelLODSettings",
                    "model name must be non-empty",
                ));
            }

            let thresholds = ModelLodThresholds::from_record(record)?;
            let key = model_name.to_ascii_uppercase();

            entries.insert(
                key,
                ModelLodEntry {
                    model_name: model_name.to_owned(),
                    thresholds: Some(thresholds),
                    levels: Vec::new(),
                },
            );
        }

        Ok(Self {
            scales,
            entries,
            generated_mesh_levels: BTreeMap::new(),
        })
    }

    /// Returns or creates the registry entry for one model stem.
    pub(crate) fn entry_mut(&mut self, model_name: &str) -> &mut ModelLodEntry {
        let key = model_name.to_ascii_uppercase();

        self.entries.entry(key).or_insert_with(|| ModelLodEntry {
            model_name: model_name.to_owned(),
            thresholds: None,
            levels: Vec::new(),
        })
    }

    /// Returns the registry entry for one model stem.
    #[must_use]
    pub fn entry(&self, model_name: &str) -> Option<&ModelLodEntry> {
        self.entries.get(&model_name.to_ascii_uppercase())
    }

    /// Returns generated deformed mesh indices for one raw task placement.
    #[must_use]
    pub fn generated_mesh_levels(&self, raw_task_index: usize) -> Option<&[usize]> {
        self.generated_mesh_levels
            .get(&raw_task_index)
            .map(Vec::as_slice)
    }

    /// Stores generated deformed mesh indices for one raw task placement.
    pub(crate) fn set_generated_mesh_levels(
        &mut self,
        raw_task_index: usize,
        mesh_indices: Vec<usize>,
    ) {
        self.generated_mesh_levels
            .insert(raw_task_index, mesh_indices);
    }

    /// Reports whether one model has multiple loaded LOD levels.
    #[must_use]
    pub fn has_multiple_levels(&self, model_name: &str) -> bool {
        self.entry(model_name)
            .is_some_and(|entry| entry.levels.len() > 1)
    }

    /// Selects an LOD level or returns `None` when the model is culled.
    ///
    /// Depth and extent are metres, and `projection_scale` is the recovered
    /// horizontal half-field tangent (`ProjectionContext::width`).
    #[must_use]
    pub fn select_level(
        &self,
        model_name: &str,
        category: DetailMeshCategory,
        depth: f32,
        extent: f32,
        projection_scale: f32,
    ) -> Option<usize> {
        let Some(entry) = self.entry(model_name) else {
            return Some(0);
        };

        if entry.levels.is_empty() {
            return Some(0);
        }

        let level_count = entry.levels.len().min(MAX_MODEL_LOD_LEVELS);

        if let Some(thresholds) = entry.thresholds {
            return select_explicit(&thresholds, level_count, depth, extent, projection_scale);
        }

        self.select_implicit(
            entry,
            category,
            level_count,
            depth,
            extent,
            projection_scale,
        )
    }

    /// Applies the recovered implicit complexity-ratio selection metric.
    fn select_implicit(
        &self,
        entry: &ModelLodEntry,
        category: DetailMeshCategory,
        level_count: usize,
        depth: f32,
        extent: f32,
        projection_scale: f32,
    ) -> Option<usize> {
        let scale = self.scales.category(category);
        let adjust =
            (1.0 - self.scales.radius_influence) * (self.scales.ideal_radius - extent) + extent;

        if adjust <= 0.0 {
            return Some(0);
        }

        let metric = depth - adjust;

        if metric <= 0.0 {
            return Some(0);
        }

        let inverse_metric = 1.0 / metric;
        let base_threshold = 1.0 / (scale.first_switch * adjust);
        let root_complexity = entry.levels[0].complexity.max(1) as f32;
        let selected = select_implicit_index(
            entry,
            level_count,
            root_complexity,
            base_threshold,
            inverse_metric,
            projection_scale,
        );

        if selected == level_count - 1 && scale.cutoff * adjust < projection_scale * metric {
            return None;
        }

        Some(selected)
    }
}

/// Walks implicit complexity thresholds for one model entry.
fn select_implicit_index(
    entry: &ModelLodEntry,
    level_count: usize,
    root_complexity: f32,
    base_threshold: f32,
    inverse_metric: f32,
    projection_scale: f32,
) -> usize {
    let mut selected = 0;

    if inverse_metric < projection_scale * base_threshold {
        while selected < level_count - 1 {
            selected += 1;

            let ratio = entry.levels[selected].complexity as f32 / root_complexity;
            let threshold = ratio * ratio * base_threshold;

            if !(inverse_metric < projection_scale * threshold) {
                break;
            }
        }
    }

    selected
}

/// Applies explicit distance thresholds and cutoff culling.
fn select_explicit(
    thresholds: &ModelLodThresholds,
    level_count: usize,
    depth: f32,
    extent: f32,
    projection_scale: f32,
) -> Option<usize> {
    let distances = [
        thresholds.lod1,
        thresholds.lod2,
        thresholds.lod3,
        thresholds.lod4,
    ];
    let metric = projection_scale * (depth - extent);

    if thresholds.cutoff < metric {
        return None;
    }

    let mut selected = 0;

    if distances[0] == 0.0 {
        selected = level_count.saturating_sub(1).min(1);
    }

    while selected + 1 < level_count && selected < distances.len() && distances[selected] < metric {
        selected += 1;
    }

    Some(selected.min(level_count.saturating_sub(1)))
}

/// Builds one malformed/settings validation error.
fn invalid_lod(context: &str, reason: impl Into<String>) -> WorldError {
    WorldError::context(WorldErrorKind::InvalidScene, context, reason)
}

#[cfg(test)]
mod tests {
    use igix_mission::{LodSettingsRecord, ModelLodSettingsRecord, TaskHeader};

    use super::{DetailMeshCategory, LodScene, ModelLodEntry, ModelLodLevel, ModelLodThresholds};

    /// Builds one task header for an LOD record.
    fn header(script_name: &str) -> TaskHeader {
        TaskHeader {
            raw_task_index: 0,
            task_id: -1,
            script_name: script_name.to_owned(),
        }
    }

    /// Builds one authored LODSettings record from raw field values.
    fn lod_settings(values: [f32; 8]) -> LodSettingsRecord {
        LodSettingsRecord {
            header: header("LODSettings"),
            spline_first_switch_scale: values[0],
            rigid_first_switch_scale: values[1],
            bone_first_switch_scale: values[2],
            spline_cutoff_scale: values[3],
            rigid_cutoff_scale: values[4],
            bone_cutoff_scale: values[5],
            radius_influence: values[6],
            ideal_radius: values[7],
        }
    }

    /// Builds one authored ModelLODSettings record from distance values.
    fn model_lod_settings(model: &str, values: [f32; 5]) -> ModelLodSettingsRecord {
        ModelLodSettingsRecord {
            header: header(model),
            model: model.to_owned(),
            distance_to_lod1: values[0],
            distance_to_lod2: values[1],
            distance_to_lod3: values[2],
            distance_to_lod4: values[3],
            distance_to_cutoff: values[4],
        }
    }

    /// Builds one model entry with explicit thresholds and four LOD levels.
    fn explicit_scene(values: [f32; 5]) -> LodScene {
        let mut scene =
            LodScene::from_records(None, &[model_lod_settings("300_01_1", values)]).expect("scene");
        let entry = scene.entry_mut("300_01_1");

        entry.levels = (0..4)
            .map(|index| ModelLodLevel {
                model_name: format!("300_01_{}", index + 1),
                mesh_index: index,
                complexity: 100,
            })
            .collect();

        scene
    }

    #[test]
    fn explicit_thresholds_select_levels_and_cull_past_cutoff() {
        let scene = explicit_scene([7.0, 17.0, 30.0, 35.0, 50.0]);

        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 5.0, 0.0, 1.0),
            Some(0)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 10.0, 0.0, 1.0),
            Some(1)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 20.0, 0.0, 1.0),
            Some(2)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 32.0, 0.0, 1.0),
            Some(3)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 51.0, 0.0, 1.0),
            None
        );
    }

    #[test]
    fn authored_cutoff_and_monotonic_clamp_affect_selection() {
        let clamped = explicit_scene([20.0, 10.0, 30.0, 35.0, 15.0]);
        let entry = clamped.entry("300_01_1").expect("entry");

        assert_eq!(
            entry.thresholds,
            Some(ModelLodThresholds {
                lod1: 20.0,
                lod2: 20.0,
                lod3: 30.0,
                lod4: 35.0,
                cutoff: 35.0,
            })
        );
        assert_eq!(
            clamped.select_level("300_01_1", DetailMeshCategory::Rigid, 34.0, 0.0, 1.0),
            Some(3)
        );
        assert_eq!(
            clamped.select_level("300_01_1", DetailMeshCategory::Rigid, 36.0, 0.0, 1.0),
            None
        );
    }

    /// Builds one model entry with explicit thresholds and five LOD levels.
    fn five_level_explicit_scene() -> LodScene {
        let mut scene = explicit_scene([7.0, 17.0, 30.0, 35.0, 50.0]);
        let entry = scene.entry_mut("300_01_1");

        entry.levels.push(ModelLodLevel {
            model_name: "300_01_5".to_owned(),
            mesh_index: 4,
            complexity: 100,
        });

        scene
    }

    #[test]
    fn explicit_thresholds_select_highest_five_level_lod() {
        let scene = five_level_explicit_scene();

        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 34.0, 0.0, 1.0),
            Some(3)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 36.0, 0.0, 1.0),
            Some(4)
        );
        assert_eq!(
            scene.select_level("300_01_1", DetailMeshCategory::Rigid, 51.0, 0.0, 1.0),
            None
        );
    }

    /// Builds one implicit two-level scene with equal level complexity.
    fn implicit_scene(values: [f32; 8]) -> LodScene {
        let settings = lod_settings(values);
        let mut scene = LodScene::from_records(Some(&settings), &[]).expect("scene");
        let entry: &mut ModelLodEntry = scene.entry_mut("prop");

        entry.levels = vec![
            ModelLodLevel {
                model_name: "prop".to_owned(),
                mesh_index: 0,
                complexity: 100,
            },
            ModelLodLevel {
                model_name: "prop_next".to_owned(),
                mesh_index: 1,
                complexity: 100,
            },
        ];

        scene
    }

    #[test]
    fn implicit_selection_consumes_authored_lod_settings() {
        let scene = implicit_scene([50.0, 50.0, 50.0, 2450.0, 2450.0, 2450.0, 0.25, 15.0]);

        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Rigid, 20.0, 1.0, 1.0),
            Some(0)
        );
        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Rigid, 30.0, 1.0, 1.0),
            Some(1)
        );
        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Rigid, 600.0, 1.0, 1.0),
            None
        );
    }

    #[test]
    fn implicit_selection_uses_spline_rigid_and_bone_scales() {
        let scene = implicit_scene([10.0, 20.0, 40.0, 100.0, 100.0, 100.0, 0.5, 10.0]);

        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Spline, 8.0, 2.0, 1.0),
            Some(1)
        );
        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Rigid, 8.0, 2.0, 1.0),
            Some(0)
        );
        assert_eq!(
            scene.select_level("prop", DetailMeshCategory::Bone, 8.0, 2.0, 1.0),
            Some(0)
        );
    }

    #[test]
    fn malformed_lod_settings_fail_closed() {
        let empty = model_lod_settings("", [1.0, 2.0, 3.0, 4.0, 5.0]);
        let error = LodScene::from_records(None, &[empty]).expect_err("empty model");

        assert!(error.reason().contains("non-empty"));

        let non_finite = model_lod_settings("prop", [1.0, f32::NAN, 3.0, 4.0, 5.0]);
        let error = LodScene::from_records(None, &[non_finite]).expect_err("nan threshold");

        assert!(error.reason().contains("finite"));

        let bad_scale = lod_settings([50.0, 65.0, 65.0, 2450.0, 2450.0, 1600.0, 0.25, 0.0]);
        let error = LodScene::from_records(Some(&bad_scale), &[]).expect_err("zero radius");

        assert!(error.reason().contains("ideal radius"));
    }
}
