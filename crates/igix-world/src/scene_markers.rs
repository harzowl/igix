//! Ordered provisional assumptions recorded alongside the static baseline.

use crate::geometry::ProvisionalMarker;

/// Ordered provisional assumptions recorded alongside the first static baseline.
pub(crate) static PROVISIONAL_MARKERS: &[ProvisionalMarker] = &[
    ProvisionalMarker {
        capability: "render.transforms",
        note: "Spawn origin anchoring, raw axis mapping, full Euler order and signs, and attachment rotation-basis composition await landmark playtest.",
    },
    ProvisionalMarker {
        capability: "terrain.material_assignment",
        note: "Row-major tile lookup, projection shifts and floor-sampled single-bit modifier masks follow the retail terrain path; exact modifier order and edge rounding await playtest.",
    },
    ProvisionalMarker {
        capability: "terrain.multi_pass_render",
        note: "Projection-A/B masks, material layer groups, lightmap coverage, terrain discard hole cells pruned only when terminal cells are fully contained, source-winding back-face culling with reflected-cell swaps, horizontal-distance camera LOD selection with depth-seven minimum emission, vertex-shader live horizontal-distance morph weights, heightmap displacement and chunk batching are present; exact retail LOD thresholds remain provisional pending playtest.",
    },
    ProvisionalMarker {
        capability: "render.alpha_passes",
        note: "Model sections with transparent source texels discard fully transparent texels and blend by source alpha with depth writes while sprite batches sort triangles back to front by horizontal camera yaw so vertical card order stays pitch-independent, fully opaque textures keep the opaque cutout state, and deferred REND additive flags select unlit additive overlays; remaining section state words and two-stage behavior are not decoded yet.",
    },
    ProvisionalMarker {
        capability: "render.vertex_lighting",
        note: "Lit model sections use category-one ambient plus directional front/back vertex lighting with the light direction pointing toward the source using the left-handed raw Z gamma sign aligned to baked lightmap-facing sides; format-3 sections with resolved .olm pages use baked lightmap pages without the directional term, and unbound placement terrain-lightmap fallback colours remain stored but are not applied by the model shader; color scaling and category attribution remain provisional.",
    },
    ProvisionalMarker {
        capability: "render.object_lightmaps",
        note: "LOD-0 placements, magic parameter children and attached sub-models align .olm pages to LightmapInfo task-tree refs by model LTMP page dimensions, pairing displaced chains and skipping extra archive refs for every placed model instance keyed by task, model-instance index and attachment path; static multi-level placements reuse their root binding while separate higher-LOD .olm page alignment, attachment runtime behavior and timestamp accept-test rejection remain deferred.",
    },
    ProvisionalMarker {
        capability: "world.model_lod",
        note: "Mission LODSettings and global ModelLODSettings records load fail-closed into scaled detail categories and explicit model distances; static placements and generated deformed spline segments switch loaded trailing-character LOD chains by live camera depth with loaded cutoffs, and skinned characters spawn higher LOD meshes with per-level skeleton posing; per-level .olm lightmap page assignment remains deferred.",
    },
    ProvisionalMarker {
        capability: "world.static_dynamic_families",
        note: "Character, vehicle, gun-holder and train tasks place authored records; format-1 characters parse full common/anims rotation tracks, evaluate per-placement skeleton and stand clips with support grounding, play patrol motion, rotating objects integrate angular velocity and acceleration, turrets track the viewer inside side limits, a fixed 30 Hz world runtime owns vehicle physics and collision plus train travel along a sampled SplineObj polyline with MVTX coupler anchors, the renderer applies published runtime vehicle/train poses without integrating them, and missing model mappings for these newer families stay unrendered.",
    },
    ProvisionalMarker {
        capability: "sky",
        note: "Dome stop ordering, snap behavior, cloud projection constants and layer order await visual confirmation.",
    },
];
