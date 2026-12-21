//! Embedded shader paths resolved through Bevy's embedded asset source.

/// Model section WESL shader implementing Gouraud lighting and vertex fog.
pub(crate) const MODEL_SHADER: &str = "embedded://igix_render/shaders/model.wesl";

/// Shared terrain vertex shader applying live camera morphing and masks.
pub(crate) const TERRAIN_VERTEX_SHADER: &str = "embedded://igix_render/shaders/terrain.wesl";

/// Opaque terrain surface shader for one projection/material layer.
pub(crate) const TERRAIN_BASE_SHADER: &str = "embedded://igix_render/shaders/terrain_base.wgsl";

/// Additive terrain secondary-layer shader.
pub(crate) const TERRAIN_ADDITIVE_SHADER: &str =
    "embedded://igix_render/shaders/terrain_additive.wgsl";

/// Multiplicative terrain lightmap shader.
pub(crate) const TERRAIN_LIGHTMAP_SHADER: &str =
    "embedded://igix_render/shaders/terrain_lightmap.wgsl";

/// Unlit vertex-coloured sky dome shader.
pub(crate) const SKY_DOME_SHADER: &str = "embedded://igix_render/shaders/sky_dome.wgsl";

/// Full-screen projected scrolling cloud layer shader.
pub(crate) const CLOUD_SHADER: &str = "embedded://igix_render/shaders/cloud.wgsl";

/// Unlit textured effect card, decal, tracer and weather shader.
pub(crate) const EFFECT_SHADER: &str = "embedded://igix_render/shaders/effect.wesl";
