//! Explicit render-policy decisions for transient effect cards, decals, tracers and weather.

use bevy::camera::Camera3d;
use bevy::ecs::query::QueryFilter;
use bevy::math::Vec3;
use bevy::prelude::{Handle, Image, Query, Transform, With, Without};
use igix_gameplay::systems::{EffectDescriptor, SmokeFadeMode};

use crate::gameplay::ViewerGameplay;
use igix_render::{EffectBlendMode, EffectMaterial, EffectTint, EffectUvRect, ViewModelCamera};

/// Selects the main game camera while excluding the view-model overlay camera.
#[derive(QueryFilter)]
pub(crate) struct ActiveCameraFilter {
    /// Requires a Bevy 3D camera.
    camera: With<Camera3d>,

    /// Excludes the dedicated view-model overlay camera.
    view_model_camera: Without<ViewModelCamera>,
}

/// Base transparent sort key for weather after visible world transparent items.
const WEATHER_TRANSPARENT_ORDER_KEY: f32 = 10_000.0;

/// Base transparent sort key for effect primitives after weather batches.
const EFFECT_TRANSPARENT_ORDER_BASE: f32 = 20_000.0;

/// Per-descriptor transparent sort step preserving emission order across entities.
const EFFECT_TRANSPARENT_ORDER_STEP: f32 = 0.1;

/// Engine policy for transparent ordering used by effect visuals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EffectTransparentOrder {
    /// Emit cards, decals and tracers in descriptor/active-list order.
    EmissionOrder,

    /// Pack weather particles into coarse cell buckets and depth slabs.
    WeatherSlabOrder,
}

/// Explicit material and pipeline policy for one effect visual family.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EffectRenderPolicy {
    /// Blend state selected by the authored fade mode or visual role.
    pub(crate) blend_mode: EffectBlendMode,

    /// Whether fragments compare against the depth buffer.
    pub(crate) depth_test: bool,

    /// Whether effect fragments write depth (retail transparent effects do not).
    pub(crate) depth_write: bool,

    /// Whether back faces are culled (retail effect primitives are two-sided).
    pub(crate) cull_back: bool,

    /// Ordering policy for transparent effect primitives.
    pub(crate) transparent_order: EffectTransparentOrder,
}

impl EffectRenderPolicy {
    /// Builds the shared transparent effect policy for one blend mode.
    const fn transparent(blend_mode: EffectBlendMode, order: EffectTransparentOrder) -> Self {
        Self {
            blend_mode,
            depth_test: true,
            depth_write: false,
            cull_back: false,
            transparent_order: order,
        }
    }

    /// Builds one effect material enforcing this policy.
    #[must_use]
    pub(crate) fn material(
        self,
        texture: Handle<Image>,
        tint: EffectTint,
        uv_rect: EffectUvRect,
    ) -> EffectMaterial {
        debug_assert!(self.depth_test);
        debug_assert!(!self.depth_write);
        debug_assert!(!self.cull_back);

        EffectMaterial::builder()
            .texture(texture)
            .tint(tint)
            .blend_mode(self.blend_mode)
            .uv_rect(uv_rect)
            .build()
    }

    /// Maps one authored smoke fade mode onto the explicit effect blend policy.
    #[must_use]
    pub(crate) fn card(mode: SmokeFadeMode) -> Self {
        let blend_mode = match mode {
            SmokeFadeMode::Alpha => EffectBlendMode::Alpha,
            SmokeFadeMode::Additive => EffectBlendMode::Additive,
            SmokeFadeMode::Darkening => EffectBlendMode::Darkening,
        };

        Self::transparent(blend_mode, EffectTransparentOrder::EmissionOrder)
    }

    /// Returns the policy for oriented material impact and bullet-hole decals.
    #[must_use]
    pub(crate) fn decal() -> Self {
        Self::transparent(
            EffectBlendMode::Alpha,
            EffectTransparentOrder::EmissionOrder,
        )
    }

    /// Returns the policy for vertex-coloured screen-space tracer lines.
    #[must_use]
    pub(crate) fn tracer() -> Self {
        Self::transparent(
            EffectBlendMode::Alpha,
            EffectTransparentOrder::EmissionOrder,
        )
    }

    /// Returns the policy for weather line and snow-card batches.
    #[must_use]
    pub(crate) fn weather() -> Self {
        Self::transparent(
            EffectBlendMode::Alpha,
            EffectTransparentOrder::WeatherSlabOrder,
        )
    }
}

/// Preserves descriptor emission order for the transparent phase.
///
/// The retail 2D emitter does not sort active particles on the CPU; cards,
/// decals and tracers are submitted in active-list order and rely on the
/// shared depth test and transparency pass.
#[must_use]
pub(crate) fn order_effect_descriptors(
    descriptors: impl IntoIterator<Item = EffectDescriptor>,
) -> Vec<EffectDescriptor> {
    descriptors.into_iter().collect()
}

/// Returns the camera view-space distance used by Bevy's transparent phase sort.
#[must_use]
pub(crate) fn camera_view_distance(camera_transform: &Transform, center: Vec3) -> f32 {
    camera_transform
        .to_matrix()
        .inverse()
        .row(2)
        .dot(center.extend(1.0))
}

/// Returns the transparent sort key for one descriptor emission index.
#[must_use]
pub(crate) fn effect_order_key(order_index: usize) -> f32 {
    EFFECT_TRANSPARENT_ORDER_BASE + order_index as f32 * EFFECT_TRANSPARENT_ORDER_STEP
}

/// Returns the material sort bias placing one effect entity at its emission-order key.
#[must_use]
pub(crate) fn effect_sort_bias(
    camera_transform: &Transform,
    center: Vec3,
    order_index: usize,
) -> f32 {
    effect_order_key(order_index) - camera_view_distance(camera_transform, center)
}

/// Returns the transparent sort key for weather batches before effect primitives.
#[must_use]
pub(crate) fn weather_order_key() -> f32 {
    WEATHER_TRANSPARENT_ORDER_KEY
}

/// Returns the shared material sort bias placing weather after world transparents.
#[must_use]
pub(crate) fn weather_sort_bias() -> f32 {
    weather_order_key()
}

/// Returns the active gameplay, cutscene or free-fly camera transform.
#[must_use]
pub(crate) fn active_effect_camera(
    gameplay: Option<&ViewerGameplay>,
    cameras: &Query<&Transform, ActiveCameraFilter>,
) -> Transform {
    if let Some(gameplay) = gameplay
        && !gameplay.free_fly
    {
        return gameplay.render_camera().transform;
    }

    cameras
        .iter()
        .next()
        .copied()
        .unwrap_or(Transform::IDENTITY)
}
