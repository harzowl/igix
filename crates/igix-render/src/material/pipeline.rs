//! Pipeline-state mapping from world draw descriptors to Bevy materials.

use bevy::prelude::AlphaMode;
use bevy::render::render_resource::{
    BlendState, CompareFunction, Face, FrontFace, RenderPipelineDescriptor,
};
use igix_world::{BlendMode, CullMode, MaterialDrawState};

/// Specialization data controlling culling and depth writes per material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PipelineStateKey {
    /// Whether back faces are rejected for the pass.
    pub cull_back: bool,

    /// Whether returning fragments write the depth buffer.
    pub depth_write: bool,
}

impl PipelineStateKey {
    /// Derives pipeline flags from one world material draw-state descriptor.
    pub(crate) fn from_state(state: &MaterialDrawState) -> Self {
        Self {
            cull_back: state.cull == CullMode::Back,
            depth_write: state.depth_write,
        }
    }
}

/// Maps one legacy blend mode onto the nearest built-in Bevy alpha mode.
///
/// Additive and multiplicative passes rely on their shaders premultiplying
/// source output for the corresponding Bevy blend state.
pub(crate) fn alpha_mode_for(blend: BlendMode) -> AlphaMode {
    match blend {
        BlendMode::Opaque => AlphaMode::Opaque,
        BlendMode::AlphaBlend => AlphaMode::Blend,
        BlendMode::Additive => AlphaMode::Add,
        BlendMode::Multiply => AlphaMode::Multiply,
    }
}

/// Applies explicit culling and depth-write flags to a specialized pipeline.
///
/// Bevy uses reverse-Z depth with `GreaterEqual`, so all legacy passes compare
/// with that function. Passes that disable depth writes still compare against
/// the cleared far depth to composite sky and cloud layers behind opaque world
/// geometry; the comparison is provisional until playtest comparison.
pub(crate) fn apply_pipeline_state(
    descriptor: &mut RenderPipelineDescriptor,
    key: PipelineStateKey,
) {
    descriptor.primitive.front_face = FrontFace::Ccw;
    descriptor.primitive.cull_mode = if key.cull_back {
        Some(Face::Back)
    } else {
        None
    };

    if let Some(depth) = descriptor.depth_stencil.as_mut() {
        depth.depth_write_enabled = Some(key.depth_write);
        depth.depth_compare = Some(CompareFunction::GreaterEqual);
    }
}

/// Replaces the primary color-target blend state on one specialized pipeline.
pub(crate) fn set_pipeline_blend(descriptor: &mut RenderPipelineDescriptor, blend: BlendState) {
    let Some(fragment) = descriptor.fragment.as_mut() else {
        return;
    };
    let Some(Some(target)) = fragment.targets.first_mut() else {
        return;
    };

    target.blend = Some(blend);
}
