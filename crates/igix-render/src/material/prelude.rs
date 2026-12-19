//! Shared imports for legacy material modules and their generated trait impls.

pub(crate) use bevy::asset::Asset;
pub(crate) use bevy::image::Image;
pub(crate) use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
pub(crate) use bevy::prelude::{AlphaMode, Handle};
pub(crate) use bevy::reflect::TypePath;
pub(crate) use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
pub(crate) use bevy::shader::ShaderRef;

pub(crate) use crate::material::pipeline::{
    PipelineStateKey, alpha_mode_for, apply_pipeline_state,
};

/// Generates the shared pipeline-state mapping and Material trait methods for
/// one legacy material type with a `state` field.
macro_rules! impl_legacy_material {
    (
        $material:ty,
        vertex $vertex:expr,
        fragment $fragment:expr,
        depth_bias $depth:expr,
        alpha $alpha:expr,
        oit $oit:expr
    ) => {
        impl From<&$material> for PipelineStateKey {
            fn from(material: &$material) -> Self {
                Self::from_state(&material.state)
            }
        }

        impl Material for $material {
            fn vertex_shader() -> ShaderRef {
                $vertex
            }

            fn fragment_shader() -> ShaderRef {
                $fragment
            }

            fn alpha_mode(&self) -> AlphaMode {
                ($alpha)(self)
            }

            fn depth_bias(&self) -> f32 {
                $depth
            }

            fn enable_prepass() -> bool {
                false
            }

            fn enable_shadows() -> bool {
                false
            }

            fn enable_oit() -> bool {
                $oit
            }

            fn specialize(
                _pipeline: &MaterialPipeline,
                descriptor: &mut RenderPipelineDescriptor,
                _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
                key: MaterialPipelineKey<Self>,
            ) -> Result<(), SpecializedMeshPipelineError> {
                apply_pipeline_state(descriptor, key.bind_group_data);

                Ok(())
            }
        }
    };
}
