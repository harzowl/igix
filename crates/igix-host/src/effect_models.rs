//! Host publication of gameplay transient effect model instances.

use bevy::prelude::{Res, ResMut};
use igix_core::RenderPosition;
use igix_render::{TransientModelInstance, TransientModelInstances};
use igix_world::{SceneDirection, SceneRotation, SceneTransform};

use crate::gameplay::ViewerGameplay;

/// Publishes gameplay transient effect models to the renderer each frame.
pub(crate) fn sync_effect_models(
    gameplay: Option<Res<ViewerGameplay>>,
    mut instances: ResMut<TransientModelInstances>,
) {
    let _span = tracing::trace_span!("host_effect_models").entered();
    let Some(gameplay) = gameplay else {
        instances.replace(Vec::new());

        return;
    };

    let descriptors = gameplay.session.effect_model_descriptors();
    let converted = descriptors
        .into_iter()
        .map(|descriptor| TransientModelInstance {
            model_name: descriptor.model_name,
            transform: SceneTransform {
                translation: RenderPosition {
                    x: descriptor.position.x as f32,
                    y: descriptor.position.y as f32,
                    z: descriptor.position.z as f32,
                },
                rotation: SceneRotation::from_columns(
                    SceneDirection {
                        x: descriptor.basis.right.x as f32,
                        y: descriptor.basis.right.y as f32,
                        z: descriptor.basis.right.z as f32,
                    },
                    SceneDirection {
                        x: descriptor.basis.up.x as f32,
                        y: descriptor.basis.up.y as f32,
                        z: descriptor.basis.up.z as f32,
                    },
                    SceneDirection {
                        x: descriptor.basis.back.x as f32,
                        y: descriptor.basis.back.y as f32,
                        z: descriptor.basis.back.z as f32,
                    },
                ),
            },
            scale: descriptor.scale,
        })
        .collect();

    instances.replace(converted);
}
