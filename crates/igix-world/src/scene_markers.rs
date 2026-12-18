//! Ordered provisional assumptions recorded alongside the static baseline.

use crate::geometry::ProvisionalMarker;

/// Ordered provisional assumptions recorded alongside the first static baseline.
pub(crate) static PROVISIONAL_MARKERS: &[ProvisionalMarker] = &[
    ProvisionalMarker {
        capability: "render.transforms",
        note: "Spawn origin anchoring, raw axis mapping and full Euler order and signs await landmark playtest.",
    },
    ProvisionalMarker {
        capability: "terrain.material_assignment",
        note: "Row-major tile lookup, projection shifts, modifier order and bilinear mask threshold await retail comparison.",
    },
    ProvisionalMarker {
        capability: "terrain.multi_pass_render",
        note: "Projection-A/B masks, material layer groups, lightmap coverage and chunk batching are present; heightmap displacement and dynamic world-space LOD morphing are deferred.",
    },
    ProvisionalMarker {
        capability: "render.alpha_passes",
        note: "Model sections use an opaque 127/255 alpha-cutout mask; section blend and two-stage state words are not decoded yet.",
    },
    ProvisionalMarker {
        capability: "render.vertex_lighting",
        note: "Format-3 sections with resolved .olm pages use baked pages; unbound placements bake terrain-lightmap samples into vertex colours or placement tints, while remaining unlit sections keep category-one ambient plus directional front/back; direction signs, color scaling and category attribution remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.object_lightmaps",
        note: "LOD-0 placements bind per-placement .olm pages via LightmapInfo task-tree ref order validated against model LTMP dimensions; higher LODs, ATTA magic-object rendering and timestamp accept-test rejection remain deferred.",
    },
    ProvisionalMarker {
        capability: "sky",
        note: "Dome stop ordering, snap behavior, cloud projection constants and layer order await visual confirmation.",
    },
];
