//! Ordered provisional assumptions recorded alongside the static baseline.

use crate::geometry::ProvisionalMarker;

/// Ordered provisional assumptions recorded alongside the first static baseline.
pub(crate) static PROVISIONAL_MARKERS: &[ProvisionalMarker] = &[
    ProvisionalMarker {
        capability: "render.transforms",
        note: "Spawn origin anchoring, the provisional standing eye offset above the spawn origin, raw axis mapping, full Euler order and signs, and attachment rotation-basis composition await landmark playtest.",
    },
    ProvisionalMarker {
        capability: "terrain.material_assignment",
        note: "Row-major tile lookup, projection shifts and floor-sampled single-bit modifier masks follow the retail terrain path; exact modifier order and edge rounding await playtest.",
    },
    ProvisionalMarker {
        capability: "terrain.multi_pass_render",
        note: "Projection-A/B masks, material layer groups, lightmap coverage, terrain discard hole cells, source-winding back-face culling with reflected-cell swaps, camera-distance LOD selection with depth-seven minimum emission, vertex-shader live morph weights, heightmap displacement and chunk batching are present; exact retail LOD thresholds remain provisional pending playtest.",
    },
    ProvisionalMarker {
        capability: "render.alpha_passes",
        note: "Model sections with transparent source texels blend by source alpha without depth writes, while fully opaque textures keep the opaque cutout state; section state words and two-stage behavior are not decoded yet.",
    },
    ProvisionalMarker {
        capability: "render.vertex_lighting",
        note: "Format-3 sections with resolved .olm pages use baked pages; unbound placements bake per-vertex terrain-lightmap samples into placement vertex colours so shared meshes stay continuous, while remaining unlit sections keep category-one ambient plus directional front/back; direction signs, color scaling and category attribution remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.object_lightmaps",
        note: "LOD-0 placements and attached sub-models bind per-placement .olm pages via LightmapInfo task-tree ref order for every placed model instance keyed by task, model-instance index and attachment path, validated against model LTMP dimensions; higher LODs, attachment runtime behavior and timestamp accept-test rejection remain deferred.",
    },
    ProvisionalMarker {
        capability: "world.static_dynamic_families",
        note: "Character, vehicle, gun-holder and train tasks place initial static poses; format-1 characters skin against the first stand clip frame stored in common/anims and probe nearby placed geometry and terrain to ground their lowest point, train cars walk a sampled SplineObj polyline with MVTX coupler anchors and signed displacements, and missing model mappings for these newer families stay unrendered; grounded probe range, dynamic motion, per-task pose variants and exact retail coupler/vehicle behavior await playtest.",
    },
    ProvisionalMarker {
        capability: "sky",
        note: "Dome stop ordering, snap behavior, cloud projection constants and layer order await visual confirmation.",
    },
];
