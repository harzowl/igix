//! Runtime world-space instances of loaded transient effect models.

use bevy::mesh::Mesh;
use bevy::prelude::{
    Commands, Component, Entity, Handle, Local, Mesh3d, MeshMaterial3d, Res, Resource, Vec3,
    Visibility,
};
use igix_world::SceneTransform;

use crate::dynamic::bevy_transform;
use crate::material::ModelMaterial;

/// Marker component for one spawned transient effect model batch entity.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct TransientModelEntity;

/// One runtime instance of a loaded effect model.
#[derive(Debug, Clone, PartialEq)]
pub struct TransientModelInstance {
    /// Authored model stem matching a loaded world effect model.
    pub model_name: String,

    /// Render-local world transform applied to the model.
    pub transform: SceneTransform,

    /// Uniform model scale factor.
    pub scale: f32,
}

/// Host-published transient effect model instances rendered each frame.
#[derive(Resource, Debug, Clone, Default)]
pub struct TransientModelInstances {
    /// Active model instances in emission order.
    instances: Vec<TransientModelInstance>,
}

impl TransientModelInstances {
    /// Replaces all published transient model instances.
    pub fn replace(&mut self, instances: Vec<TransientModelInstance>) {
        self.instances = instances;
    }

    /// Returns the currently published transient model instances.
    #[must_use]
    pub fn instances(&self) -> &[TransientModelInstance] {
        &self.instances
    }
}

/// Loaded mesh and material handles for one effect model batch.
pub(crate) struct TransientModelBatchHandles {
    /// Shared model mesh handle indexed by plan mesh index.
    pub(crate) mesh: Handle<Mesh>,

    /// Shared model material handle with static world lighting.
    pub(crate) material: Handle<ModelMaterial>,
}

/// Loaded mesh and material handles for one authored effect model stem.
pub(crate) struct TransientModelHandles {
    /// Authored model stem matching instance descriptors.
    pub(crate) model_name: String,

    /// Local-space batch handles making up this model.
    pub(crate) batches: Vec<TransientModelBatchHandles>,
}

/// Loaded transient effect models available to runtime instance descriptors.
#[derive(Resource, Default)]
pub(crate) struct TransientModelLibrary {
    /// Loaded models in scene effect-model order.
    pub(crate) models: Vec<TransientModelHandles>,
}

impl TransientModelLibrary {
    /// Finds one loaded effect model by authored stem.
    pub(crate) fn find(&self, model_name: &str) -> Option<&TransientModelHandles> {
        self.models
            .iter()
            .find(|model| model.model_name.eq_ignore_ascii_case(model_name))
    }
}

/// Rebuilds transient effect model entities from published instances.
pub(crate) fn update_transient_models(
    mut commands: Commands,
    library: Option<Res<TransientModelLibrary>>,
    instances: Res<TransientModelInstances>,
    mut spawned: Local<Vec<Entity>>,
) {
    let _span = tracing::trace_span!("render_transient_models").entered();

    for entity in spawned.drain(..) {
        commands.entity(entity).despawn();
    }

    let Some(library) = library else {
        return;
    };

    for instance in instances.instances() {
        let Some(model) = library.find(&instance.model_name) else {
            continue;
        };
        let transform =
            bevy_transform(instance.transform).with_scale(Vec3::splat(instance.scale.max(0.0)));

        for batch in &model.batches {
            let entity = commands
                .spawn((
                    Mesh3d(batch.mesh.clone()),
                    MeshMaterial3d(batch.material.clone()),
                    transform,
                    Visibility::Visible,
                    TransientModelEntity,
                ))
                .id();

            spawned.push(entity);
        }
    }
}
