# Static legacy renderer

`igix-render` turns the Bevy-free `WorldScene` from `igix-world` into upload-ready Bevy meshes, images, custom materials, draw plans and entities. The crate follows the Bevy-first baseline in [ADR 0002](../adr/0002-renderer-baseline.md); Bevy stays confined to this crate and the host, and the public surface exposes scene planning plus camera helpers rather than renderer internals.

## Scene planning and plugin startup

`RenderSceneData::from_world` builds all CPU assets and draw plans before the app opens its window. The resource holds structural counters, the display clear colour, the anchored spawn camera transform, upload-ready meshes and images, and deterministic entity descriptors. `StaticRenderPlugin` registers the custom material plugins, embeds the shaders and adds startup and per-frame systems. Startup consumes the CPU assets once: it inserts meshes and images, creates shared or per-placement materials on demand, and spawns terrain draws, model placement roots with section children, the sky dome and one entity per cloud layer.

The facade re-exports the crate as `igix::render`. The host supplies the window, camera entity and input systems, spawns the camera with `spawn_camera_transform` and `baseline_projection`, then updates it each frame. The renderer's camera tracking reads the active perspective `Camera3d` transform and projection after transform propagation, so resize aspect updates and camera motion feed fog and cloud uniforms without host coupling.

## Textures, colour and meshes

Decoded LOOP pixels upload as `Rgba8Unorm` images with direct display-space bytes. No texture sRGB decode, tonemapping, bloom or deband dither is applied. Custom fragment shaders perform lighting, fog and texture modulation in display space, then convert the final display-space RGB to linear with the sRGB transfer function at fragment exit so Bevy's sRGB camera target reproduces the intended display bytes instead of lifting and washing them out. Mip levels are generated on the CPU by 2x2 box averaging and stored layer-major; model and cloud samplers repeat with linear min/mag and nearest-mip selection while terrain and lightmap samplers clamp to the edge. Untextured model sections bind a 1x1 opaque white image at image index zero.

Model materials use one shared mesh per non-empty MEF section with position, normal, UV, secondary UV and normalised vertex colour attributes. Model triangle indices are reversed from legacy clockwise front-face order to counter-clockwise GPU winding so outward faces remain visible under back-face culling; the generated sky dome keeps its inward-facing counter-clockwise winding. Terrain groups become three explicit mesh families: opaque base, additive secondary and multiplicative lightmap, batched into one mesh and draw entity per pass texture and lightmap chunk so cell count does not multiply draw calls. Lightmap meshes carry lightmap UVs in the primary UV slot and white vertex colours; base and additive meshes carry base UVs, secondary UVs and white/black mask weights in vertex colour. The sky dome is an inward-facing 20x15 vertex-coloured sphere, and cloud layers share one clip-space quad mesh.

## Materials and pass state

Six custom material assets cover the static baseline: model sections, terrain base, terrain additive, terrain lightmap, sky dome and cloud layers. Each material maps its world draw state's cull mode, depth-write flag and blend role onto a Bevy specialization. Pipeline specialization uses reverse-Z `GreaterEqual` depth comparison; passes that disable depth writes still compare against the cleared far depth, which keeps sky and cloud output behind already drawn world geometry while Bevy sorts the transparent phase.

The model shader is a WESL vertex/fragment pair. The vertex stage transforms positions and normals through Bevy's mesh bindings, computes diffuse-only ambient plus directional front/back lighting per vertex, and computes linear vertex fog from `view_from_world`. The fragment stage samples the display-space texture, applies section vertex colour and interpolated lighting, discards fragments at or below the 1/255 alpha-test threshold, and blends fog over the shaded colour. Model alpha-mode selection follows the world blend role: opaque, alpha blend, additive premultiplied output with zero alpha, or multiplicative output with opaque alpha.

Terrain base and additive shaders sample the atlas texture with nearest-mip clamped sampling and multiply by the vertex mask. Additive output uses source-alpha zero and raw RGB so Bevy's additive blend adds source without attenuating destination; the shader attenuates the source by terrain fog transmittance. The lightmap shader samples lightmap UVs and returns opaque alpha so Bevy's multiply blend computes source times destination. The sky dome shader emits the interpolated vertex colour times a neutral tint; cloud layers sample their texture, multiply by tint and source alpha with near-fade opacity, and output ordinary alpha blending.

## Lighting, fog and sky motion

Mission-start lighting uses object category one ambient and the selected directional light's direction, front colour and back colour. Object category one fog supplies model fog colour and density; model materials are shared per texture and draw state across placements, and each vertex applies exponential category fog from view depth and the recovered density scale using Bevy's per-frame view transform. Rotating or moving the camera therefore updates shared view data without mutating model material assets. The earlier per-object linear fog range conversion remains deferred; its replacement uses the same exponential depth model as terrain fog and disables fog for zero non-finite density.

Terrain uses category zero fog colour and an exponential per-metre rate derived from the same recovered density scaling. Terrain surface materials receive camera position and forward each time the camera moves; the lightmap pass carries no fog. The sky dome follows camera translation without rotation. Cloud layers project view rays onto the FlatSky plane using raw `ZPos` and `Distance` scales, near fade computed from the task fog amount, task UV scale, wrapped scroll offsets and opacity. Scroll offsets advance with frame delta converted by the provisional 30-tick scale and wrap into `0..1`.

## Pass ordering

Bevy's opaque phase draws opaque terrain base draws and opaque model sections. Transparent phase items sort by view distance plus a material depth bias: sky dome first, cloud layers next, additive terrain overlays, multiplicative lightmaps, then alpha-blended model sections by distance. This ordering is a lightweight Bevy-sorted approximation of the retail pass sequence and remains provisional until maintainer playtest comparison.

## Provisional behavior and deferred work

`RenderSceneData::provisional_markers` records renderer assumptions awaiting playtest: CPU mip content and nearest-mip behavior, display-space colour and clear-colour path, model alpha/blend details, lighting direction sign and colour use, shared model and terrain fog formulas, dome tessellation and ordering, cloud projection and scroll constants, pass-order depth bias, and the modern aspect-driven 73.74-degree vertical FOV policy. Terrain and model LOD morphing, heightmap displacement, animated lighting keyframes, gamma emulation, fixed-function ordered dither and custom transparent tie-break keys remain deferred; world assembly already preserves their source records.

## Invariants and failure policy

Renderer planning assumes a validated `WorldScene`: model placements index existing shared models, section texture indices reference decoded model textures, terrain groups reference existing atlas blocks and lightmap chunks, and cloud layers reference decoded sky textures. World construction fails closed on malformed mission or resource input before renderer planning; the renderer reports warning and error counters as zero on a valid plan and leaves malformed world construction errors to `igix-world` diagnostics.
