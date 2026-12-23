//! Static render scene planning from a Bevy-free world scene.

mod build;
pub(crate) mod data;
mod stats;

use bevy::image::Image;
use bevy::prelude::{Resource, Transform};
use igix_world::{BitmapFontScene, ProvisionalMarker, SceneColor, WorldScene};

use crate::camera::CameraSnapshot;

pub(crate) use build::TerrainBuildResult;
pub(crate) use data::{
    CloudLayerPlan, DynamicPlacementPlan, EffectArtImagePlan, LodLevelPlan, LodPlacementPlan,
    ModelBatchPlan, PresentationVariantPlan, SceneAssets, ScenePlan, SkyPlan, TerrainDrawPlan,
    TerrainRuntimePlan, scene_colour_rgb,
};
pub use data::{HudIconImage, HudSpriteImages};
pub use stats::RenderStats;

/// CPU asset and entity plan built from a [`WorldScene`] before window startup.
///
/// The resource holds upload-ready Bevy meshes and images plus deterministic
/// draw descriptors. Insert it into the Bevy app before `StaticRenderPlugin`
/// startup; startup consumes the CPU assets into Bevy asset collections and
/// spawns the static model, terrain, sky and cloud entities.
#[derive(Resource, Debug, Clone)]
pub struct RenderSceneData {
    /// Structural counters for tests and later HUD consumption.
    stats: RenderStats,

    /// Display-space clear colour taken from the `FlatSky` task.
    clear_colour: SceneColor,

    /// Anchored spawn camera transform in render-local space.
    spawn_transform: Transform,

    /// Pending upload assets drained by plugin startup.
    pub(crate) assets: Option<SceneAssets>,

    /// Decoded status-screen HUD sprite textures when the mission data carries them.
    hud_sprites: Option<HudSpriteImages>,

    /// Decoded retail pointer sprite image for the software game cursor.
    cursor_image: Option<Image>,

    /// Decoded crossed-out handicam battery sprite for cutscene overlays.
    camera_battery_image: Option<Image>,

    /// Decoded retail bitmap font for cutscene camera-overlay labels.
    overlay_font: Option<BitmapFontScene>,

    /// Initial camera basis used for cloud uniforms before camera updates.
    pub(crate) spawn_camera: CameraSnapshot,

    /// Draw plans consumed by startup and per-frame update systems.
    pub(crate) plan: ScenePlan,

    /// Terrain runtime source and texture offsets for camera-driven rebuilds.
    pub(crate) terrain_runtime: TerrainRuntimePlan,
}

impl RenderSceneData {
    /// Converts one assembled static world into render assets and draw plans.
    ///
    /// Every shared model section and terrain pass becomes a CPU mesh, each
    /// decoded texture becomes a display-space mip-chained image, and every
    /// placement and lightmap binding becomes an entity descriptor. The world
    /// scene invariants are assumed; malformed world data fails earlier in
    /// `igix-world`.
    #[must_use]
    pub fn from_world(world: &WorldScene) -> Self {
        Self::assemble_scene(world)
    }

    /// Returns structural counts describing the planned static scene.
    #[must_use]
    pub fn stats(&self) -> RenderStats {
        self.stats
    }

    /// Returns decoded HUD sprite textures ready for Bevy image insertion.
    #[must_use]
    pub fn hud_sprites(&self) -> Option<&HudSpriteImages> {
        self.hud_sprites.as_ref()
    }

    /// Returns decoded retail pointer image ready for Bevy image insertion.
    #[must_use]
    pub fn cursor_image(&self) -> Option<&Image> {
        self.cursor_image.as_ref()
    }

    /// Returns the decoded handicam battery image ready for Bevy image insertion.
    #[must_use]
    pub fn camera_battery_image(&self) -> Option<&Image> {
        self.camera_battery_image.as_ref()
    }

    /// Returns the decoded retail bitmap font for cutscene camera-overlay labels.
    #[must_use]
    pub fn overlay_font(&self) -> Option<&BitmapFontScene> {
        self.overlay_font.as_ref()
    }

    /// Returns the display-space clear colour from the mission sky task.
    #[must_use]
    pub fn clear_colour(&self) -> SceneColor {
        self.clear_colour
    }

    /// Returns the camera transform anchored at the mission spawn pose.
    #[must_use]
    pub fn spawn_camera_transform(&self) -> Transform {
        self.spawn_transform
    }

    /// Returns provisional assumptions recorded for the renderer baseline.
    #[must_use]
    pub fn provisional_markers(&self) -> &'static [ProvisionalMarker] {
        RENDER_PROVISIONAL_MARKERS
    }

    /// Removes pending upload assets so startup runs at most once.
    pub(crate) fn take_assets(&mut self) -> Option<SceneAssets> {
        self.assets.take()
    }

    /// Reports whether startup still has CPU assets waiting to be uploaded.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn has_pending_assets(&self) -> bool {
        self.assets.is_some()
    }
}

/// Ordered renderer-specific assumptions recorded alongside the scene plan.
static RENDER_PROVISIONAL_MARKERS: &[ProvisionalMarker] = &[
    ProvisionalMarker {
        capability: "render.texture_sampling",
        note: "CPU box-filtered mip chains use linear min/mag/mip selection recovered from the fixed-function pass states; terrain textures stay clamped while cloud layers repeat, atlas pages use aligned 8-pixel blocks filled with wrapped or clamped edges and capped at four mip levels so filtering stays inside each page, and odd-size filtering remains provisional.",
    },
    ProvisionalMarker {
        capability: "render.colour_pipeline",
        note: "Images and fragment shaders stay in display space while Bevy composites into a non-sRGB main texture; display-space blending and clear-colour encoding match the retail fixed-function pass, and absence of tonemapping or dither remains deliberate.",
    },
    ProvisionalMarker {
        capability: "render.alpha_passes",
        note: "Model sections with transparent source texels discard fully transparent texels and blend by source alpha with depth writes while sprite batches sort triangles back to front by horizontal camera yaw so vertical card order stays pitch-independent, fully opaque textures keep the opaque cutout state, and deferred REND additive flags select unlit additive overlays; remaining section state words, two-stage behavior, additive terrain output and sky/cloud depth ordering remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.vertex_lighting",
        note: "Lit model sections use category-one ambient plus directional front/back vertex lighting in static, dynamic and skinned batches, with the light direction pointing toward the source using the left-handed raw Z gamma sign aligned to baked lightmap-facing sides; object-lightmap sections multiply packed lightmap pages without the directional term, terrain-lightmap fallback vertex colours are retained in placement data but not applied by the model shader, and color scaling and category attribution remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.object_lightmaps",
        note: "LOD-0 placement and attached sub-model .olm pages pack into one shared atlas with remapped secondary UVs and multiply texture by baked light; static multi-level placements reuse the root binding while separate higher-LOD .olm page alignment, attachment runtime behavior and retail accept-test timestamps remain deferred.",
    },
    ProvisionalMarker {
        capability: "render.model_lod",
        note: "Static placements, generated deformed spline segments and skinned characters spawn per-level batches and select visibility each camera update from loaded explicit thresholds or implicit radius/complexity scales, hiding levels past authored cutoffs; skinned higher LOD meshes receive per-level posed vertices and normals.",
    },
    ProvisionalMarker {
        capability: "render.fog",
        note: "Model and terrain fog share category density scaling and display-space blending; terrain base, additive and lightmap passes apply exponential fog per vertex, fading lightmaps toward white, while per-object fog conversion remains in the model shader.",
    },
    ProvisionalMarker {
        capability: "render.sky_dome",
        note: "Dome tessellation, gradient stop ordering and depth-composited ordering remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.sky_clouds",
        note: "Cloud plane projection constants, tick scale, near fade and transparent sort bias await comparison.",
    },
    ProvisionalMarker {
        capability: "render.pass_order",
        note: "Merged model batches, camera-sorted sprite triangles and a per-frame frustum/screen-size culling pass reduce draw submissions; depth-bias ordering and transparent tie-breaks between separate batches remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.effect_presentation",
        note: "Authored LOOP effect sprites, material decals and snow textures decode into display-space GPU images; host billboard cards, oriented decal quads, vertex-coloured tracer ribbons and camera-relative recovered-bucket/line-list weather batches consume descriptor frame, blend, colour, alpha, traceline and fade fields through an explicit depth-test/no-depth-write/no-cull effect material with alpha/additive/darkening blending, active-list emission order preserved through camera-compensated effect-entity sort keys, 30 Hz frame advancement and camera-local weather volume with corner-probed geometry-clipped slabs. Exact ordering relative to non-effect world transparent batches and visual feel remain provisional pending maintainer playtest.",
    },
    ProvisionalMarker {
        capability: "render.camera_projection",
        note: "The modern aspect-driven widescreen projection anchored at the 73.74-degree vertical field is deliberate.",
    },
];
