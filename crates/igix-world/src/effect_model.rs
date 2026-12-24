//! World models rendered for transient gameplay effect instances.

use crate::model::ModelMesh;

/// One loaded model usable by a transient world-space effect instance.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectModel {
    /// Authored model stem such as `113_01_1`.
    pub model_name: String,

    /// Decoded model mesh using indices in `WorldGeometry::model_textures`.
    pub mesh: ModelMesh,
}

/// Loaded effect models keyed by authored model stem.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EffectModelScene {
    /// Loaded effect model records in first-reference order.
    pub models: Vec<EffectModel>,

    /// Destructible world placements paired with their shard effect models.
    pub breakable_objects: Vec<crate::breakable::BreakableObject>,
}

impl EffectModelScene {
    /// Registers one loaded effect model.
    pub(crate) fn insert(&mut self, model_name: &str, mesh: ModelMesh) {
        if self
            .models
            .iter()
            .any(|model| model.model_name.eq_ignore_ascii_case(model_name))
        {
            return;
        }

        self.models.push(EffectModel {
            model_name: model_name.to_owned(),
            mesh,
        });
    }

    /// Reports whether an authored model stem is already loaded.
    pub(crate) fn contains(&self, model_name: &str) -> bool {
        self.models
            .iter()
            .any(|model| model.model_name.eq_ignore_ascii_case(model_name))
    }

    /// Resolves one loaded effect model mesh by authored model stem.
    #[must_use]
    pub fn mesh(&self, model_name: &str) -> Option<&ModelMesh> {
        self.models
            .iter()
            .find(|model| model.model_name.eq_ignore_ascii_case(model_name))
            .map(|model| &model.mesh)
    }
}
