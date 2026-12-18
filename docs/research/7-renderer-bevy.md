# Research 7: Original IGI renderer and its Bevy mapping

Ticket: #7, "Research the original IGI renderer and its Bevy mapping". Scope is the static-world look needed by the map viewer. Gameplay HUD, animation, weapon view models and audio are out of scope except where they share render state.

Current stable Bevy verified on 2026-12-18: `0.20.1` (crates.io and docs.rs). The pinned public recovery reference revision is `c5782c9`.

## Provenance labels

- **Public**: fact read from the pinned public recovery repository at `c5782c9`, including `docs/recovery/analysis-notes.md`, `src/io/io.cpp`, `tools/readers/loop.py`.
- **Decomp**: fact recovered from decompilation reconstruction of the retail executable. These notes are not part of the pinned public revision; confidence is noted where it is below high.
- **Asset**: structural observation from retail `.qvm` string tables and config files. Only names, counts and defaults are reported here.
- **Pending**: unpublished recovery-branch finding or an implementation approximation that has not been published or verified against retail output.
- **Inferred**: design deduction or mapping that still needs a maintainer retail comparison.

## Bottom line

The retail static-world look is a Direct3D 7 fixed-function pipeline. It targets a 640x480, 4:3, 8-bit colour pipeline with legacy RGB555/RGB565/ARGB8888 textures, linear min/mag filtering with nearest-mip selection, Gouraud vertex lighting, linear vertex fog, multi-pass tiled terrain with additive material blending and multiplicative lightmaps, and a vertex-coloured sky dome plus projected scrolling alpha cloud layers. [Decomp][Asset][Public]

Bevy 0.20.1 can own the window, asset loading, meshes, images, camera, lights, UI and frame scheduling. Parity with the original look needs custom unlit/legacy materials and shaders, explicit terrain passes, and custom per-object fog and sky-layer handling. `StandardMaterial` PBR is useful for a quick placeholder but is not a behavioural match. [Inferred]

## 1. Coordinates and projection

### World and view conventions

- Raw world units are 1/4096 m with z-up raw axes. The pending recovery notes map raw coordinates to engine `(x, z, -y)`, apply row-major raw yaw directly as an engine Y rotation, and add `pi` to the raw human heading for the engine camera yaw. [Pending; formats and transforms are owned by the model/terrain tickets]
- The D3D view path scales world offsets by `0.001`, giving 4.096 internal view units per metre. The recovered visibility near plane is 409.6 raw units (0.1 m); the scaled layer-1 near value is 0.4096. [Decomp]
- The original uses three depth layers/contexts for projection and viewport setup. Their recovered ranges are layer 0 near 0.2048 / far 6.144 scaled units, layer 1 near 0.4096 / far 409600 scaled units, and layer 2 at the far limit. This partitions a 16-bit depth range; depth format selection flags short (under 25-bit) Z formats separately. [Decomp]
- The default profile display is 640x480x32 with fullscreen enabled; windowed rendering uses the primary surface format. The Z buffer is created from a device-matched depth format, normally 16-bit in the recovered path. [Asset][Decomp]
- Depth test is `LESSEQUAL`. Z write is enabled for opaque passes and disabled for translucent, overlay and lightmap passes. The sky dome and immediate-mode QVertex path disable depth test where appropriate. [Decomp]

### Projection and aspect

- Projection is a symmetric perspective built from stored half-angle tangents. The pending recovery uses a 75 degree vertical FOV as an approximation; the decompiled projection defaults point to a different exact value. [Pending][Decomp]
- Recovered aspect math: `displayAspect = (height * 4) / (width * 3)`. `aspectScale = (layerHeight * projectionWidth) / (displayAspect * layerWidth)`. `scaleX = halfWidth / projectionWidth`, `scaleY = displayAspect * scaleX`. [Decomp]
- This reduces to a horizontal half-angle tangent equal to the projection-width parameter and a vertical half-angle tangent equal to `0.75 * projectionWidth`, independent of display aspect. The default camera-state FOV tangent is `1.0`, which gives a 90 degree horizontal FOV and a 73.74 degree vertical FOV when the 4:3 projection is mapped to the viewport. [Decomp; exact default needs retail confirmation]
- The same formula maps that fixed angular field across the full viewport rectangle. A wider-than-4:3 viewport therefore stretches the 4:3 image rather than widening horizontal FOV or cropping vertically. [Decomp formula; Inferred visual consequence]
- Pending recovery code uses viewport width/height for focal length and a 75 degree vertical FOV, which is horizontally wider than the decompiled default and behaves differently on non-4:3 windows. Treat that as an approximation. [Pending]

### Bevy mapping

- Bevy 0.20.1 `PerspectiveProjection` takes a vertical `fov` in radians and automatically updates `aspect_ratio` from the window. Set `fov = 2 * atan(0.75 * tanHalfWidth)` for a 4:3 baseline, with near 0.1 m and a far plane covering the map extent. [Bevy docs][Inferred]
- For exact non-4:3 retail behaviour, render to a 4:3 target or override the projection so the fixed 4:3 field stretches to the window. Do not rely on Bevy's default aspect update for parity outside 4:3. [Inferred]
- Bevy uses f32 depth instead of the original layered 16-bit depth. This avoids the original depth partitioning but can change z-fighting artifacts near coplanar surfaces. [Inferred]

## 2. Texture formats, filtering and mip behaviour

### Formats and upload

- LOOP `.tex` v2, v9 and v11 containers are identified in the public reader; raw pixel/layer/trailer bytes are preserved. [Public]
- Decoded texture formats in the recovered renderer are paletted, RGB555, RGB565 and 32-bit ARGB/BGRA paths. Format 67 is ARGB8888, and format 3/67 carry alpha used for geometry and sky layers; 2-byte formats are opaque. [Decomp; pending mission notes agree on format 3/67 alpha]
- Texture dimensions are rounded up to powers of two, clamped to min/max limits (maximum 2048 in recovered setup), and aspect span is capped at 256 by reducing the longer dimension. The original stores a width/height ratio and compensates UVs. [Decomp]
- The renderer enumerates device texture formats. Format choice depends on transparency: alpha above 0.2 prefers the most alpha bits; low non-zero alpha prefers alpha-capable formats; opaque textures prefer the largest total channel bit count. Channel precision therefore depends on the device. [Decomp]
- Texture uploads create a matching surface and convert source pixels through a temporary surface/blit. Mip chain generation or upload is requested by the texture descriptor's mipmap flag. The integer `SetLOD` value shifts the source base mip at download and limits uploaded levels. [Decomp]

### Filtering and mip state by path

| Render path | Min / mag | Mip filter | Address | Notes |
| --- | --- | --- | --- | --- |
| Terrain pass | Linear / Linear | Point (nearest mip) | Clamp | No alpha test on terrain; stage 0 modulate; no second stage in base pass. [Decomp] |
| Opaque/lit model mesh pass | Linear / Linear | Point (nearest mip) | Wrap | Modulate texture by diffuse; alpha from texture selected. [Decomp] |
| Two-stage lit mesh pass | Linear / Linear | Point (nearest mip) | Wrap stage 0, clamp stage 1 | Second stage modulates another texture with a second UV set. [Decomp] |
| QVertex immediate path | Point / Point by default; Linear with flag `0x01000000` | None | Clamp by default; Wrap with flag `0x00400000` | Used by primitive/sprite/sky-strip style draws, not the terrain/model passes. [Decomp] |
| Sky dome | Unused | Unused | Unused | Vertex colours only; no depth, blend, fog, test or lighting. [Decomp] |

- The mesh passes use `D3DTFP_POINT` (nearest-mip selection), not trilinear. Pending recovery uses linear mip filtering; that is a visual difference to check against retail. [Decomp][Pending]
- `MipMapControl` task script parameters include LOD mode and standard/trilinear LOD bias names; the recovered update path sets the stage `MIPMAPLODBIAS` from the task float. Other mode fields are not fully mapped. [Decomp][Asset]
- Terrain UVs are generated as `(coord & 0xff + 1) / 256` per tile, with material scale and level shifts; terrain uses clamp to avoid tile bleed. [Decomp]

### Bevy mapping

- Bevy 0.20.1 `ImageSamplerDescriptor` exposes `address_mode_u/v/w` (`Repeat`, `ClampToEdge`, `MirrorRepeat`, `ClampToBorder`), `mag_filter`/`min_filter`/`mipmap_filter` (`Linear`, `Nearest`) and LOD clamps. [Bevy docs]
- Configure mesh textures with linear min/mag and `Nearest` mipmap filter to match nearest-mip selection, and use Clamp for terrain and Repeat for mesh/wrap cases. QVertex-style sprites need separate sampler settings (point/default clamp) or a dedicated material. [Bevy docs][Inferred]
- `ImageSamplerDescriptor` has no `lod_bias` field in 0.20.1. Express LOD bias in a custom shader or by selecting/shifting mip levels in the asset pipeline. [Bevy docs verified]
- Keep texture colour values as direct display-space bytes. Expanding 5/6-bit channels to 8-bit for Bevy images is required, but do not linearize or colour-grade them if matching the original 8-bit pipeline. [Inferred]

## 3. Alpha test, blending, depth and draw order

### Fixed-function state

- Model mesh draws enable alpha blending. Blend factors depend on primitive flags: default `SRCALPHA / INVSRCALPHA`; additive-style `SRCALPHA / ONE`; multiplicative-style `ZERO / INVSRCCOLOR`; another variant `ZERO / SRCCOLOR`. [Decomp]
- Alpha test on mesh paths uses `ALPHAREF = 1` and `ALPHAFUNC = GREATER` when enabled, rejecting only alpha 0/1 of 255. Overlay/translucent passes use the same threshold; a mesh section can both alpha-test and blend. [Decomp]
- The QVertex immediate path uses a separate alpha-test rule: enabled only for flags containing `0x8000003c`, with `ALPHAREF = 10` and `GREATER`. Its blend factors follow the same flag family, and z-test/write are chosen by flags `0x20000` (test and write) and `0x40000` (test, no write). [Decomp]
- Terrain's opaque pass has no alpha test and no blending. Its additive material pass uses `ONE / ONE`. Its multiplicative lightmap pass uses `ZERO / SRCCOLOR`, multiplying destination by source. Depth write is off for the additive and lightmap passes. [Decomp]
- Sky dome state disables alpha blending, alpha test, depth test/write, fog and lighting; it enables dither and culls counter-clockwise faces. Cloud layers use the QVertex textured/blended path. [Decomp]
- Dither is enabled on most mesh and terrain passes, disabled in some fixed states. It affects gradient banding slightly. [Decomp]
- Specular is disabled throughout the recovered passes. Lighting is on for opaque model/chunk passes and off for terrain base rendering and immediate primitives. [Decomp]

### Draw order

1. Sky dome gradient is drawn with depth off; FlatSkyLayer cloud strips are then submitted as alpha-blended textured geometry. [Decomp]
2. Terrain is batched in three passes: opaque base cells grouped by texture, additive material/LOD cells grouped by texture, then multiplicative lightmaps grouped by surface. [Decomp]
3. Static model sections are drawn during scene traversal. Dynamic rigid, format-3 rigid bind, and spline/skinned sections are deferred as render commands with a depth key. [Decomp]
4. Deferred commands are sorted by a stable four-pass LSD radix sort on the depth key before playback. [Decomp]
5. Transparent primitives use a separate TransparencyList with sorted `{key, primitive}` entries; small ranges use selection sort and larger ranges use quicksort, then batches are submitted. [Decomp]
6. HUD/UI overlays follow the world render and do not write depth. [Decomp]

Exact key composition and the tie-breaking order among sky, terrain, model, water and transparency passes are not completely recovered. Confirm with retail captures before claiming pixel-identical ordering. [Inferred]

### Bevy mapping

- Bevy 0.20.1 `AlphaMode` variants: `Opaque`, `Mask(f32)`, `Blend`, `Premultiplied`, `AlphaToCoverage`, `Add`, `Multiply`. `StandardMaterial` exposes `alpha_mode`, `cull_mode`, `double_sided`, `depth_bias`, `unlit` and `fog_enabled`. [Bevy docs]
- Use `Opaque`, `Mask`, `Blend`, `Add` and `Multiply` where one state matches the original pass. The model path that both alpha-tests (`GREATER 1/255`) and blends needs a custom fragment discard plus pipeline blend state; a single `AlphaMode` cannot express both exact behaviours. [Bevy docs][Inferred]
- Bevy's automatic transparent sorting is distance-based. If exact TransparencyList/depth-key ordering is required, add a custom sort key/material or separate render phase; otherwise accept approximate sorting for the fly-around. [Inferred]
- Depth write disable for clouds, additive terrain and lightmaps requires either `AlphaMode::Blend/Add/Multiply` paths or custom pipeline depth state in a `MaterialExtension`. [Bevy docs verified][Inferred]

## 4. Culling, visibility and LOD

- Culling states: terrain pass `CULL_NONE`; mesh/chunk pass `CULL_CCW`; sky dome `CULL_CCW`; QVertex immediate path `CULL_NONE`. Dynamic rigid commands do not set cull mode explicitly and inherit the active state, so confirm winding and cull behaviour in retail. [Decomp]
- Models and scene objects: a view-space sphere/point test uses object origin, radius and viewport frustum planes, with near and far clipping; excluded objects skip draw and LOD selection. [Decomp]
- Model LOD selection uses view depth and bounding extent against per-model threshold lists or complexity-ratio thresholds. `LODSettings` tasks scale the height/limit constants and fade bias from mission scripts. [Decomp]
- Terrain uses the control tree with frustum/screen-extent tests, orientation-aware children, active-child masks and LOD-level traversal. It descends while the projected screen radius exceeds 100 px, with a 32768 visit cap in the reconstruction. Pending recovery notes say level limit 17 and a 420 m far cutoff; decomp notes say level limit 16. Resolve that discrepancy with retail tests. [Decomp][Pending]
- Terrain LOD morphs vertices between levels using a camera-distance weight; level 14+ optionally applies heightmap displacement; base (group A) and morph (group B) vertices feed per-material blend masks. [Decomp][Pending formats ticket]
- Scene fade/sector logic can exclude far object categories using a fade owner and distance. [Decomp]

### Bevy mapping

- Bevy frustum-culls entities automatically from bounds, but it does not know the terrain control-tree LOD, screen-radius threshold, material grouping or IGI model LOD lists. Implement a custom visibility/LOD system that walks recovered terrain cells and selects model meshes before spawning/updating instances. [Inferred]
- Rebuild terrain chunk meshes per visible cell group; enable/disable child entities with `Visibility` or spawn chunks on demand. Keep the original's material grouping and morph weights if close parity is needed. [Inferred]

## 5. Vertex lighting and fog

### Models and chunk lighting

- Opaque model/chunk passes use Direct3D fixed-function Gouraud lighting with vertex normals, a default material (white diffuse/ambient), no specular, color-vertex disabled, and dither enabled. [Decomp]
- Active pooled directional lights come from `Dirlight` tasks. The reconstruction submits each active effect as a directional light with diffuse colour scaled by `0.001` and direction negated; this scaling and sign are medium-confidence. [Decomp]
- Scene ambient comes from the active `GlobalLight` category. `GlobalLight` carries five categories: terrain plus object categories 1-4. Each category stores ambient RGB, fog RGB and fog density; keyframes interpolate these values. Model mesh passes read category 1; terrain reads category 0 through the terrain/software globals. Categories 2-4 attribution is not fully recovered. [Decomp][Asset]
- On applying global light, fog density is scaled by `0.0005`. [Decomp]
- `Dirlight` keyframes interpolate colours linearly and rotate direction between keys with an axis-angle rotation. `GlobalLightKeyframe` also carries extra base-state floats whose task strings include "Texture filter ambient colour", "Texture filter scale" and "Texture filter gamma"; their renderer use is not fully mapped. [Decomp][Asset]

### Terrain lighting

- The terrain base pass has fixed-function lighting off and color-vertex on. Its vertex colours are gray material/LOD blend masks, not normal lighting. The base pass modulates tiled textures by those masks; extra material groups draw additively. [Decomp]
- Terrain lighting comes from the terrain GlobalLight category, a generated palette/ramp derived from the active Dirlight colour plus terrain ambient, and a multiplicative lightmap pass. Terrain lightmap tiles are set up from `TerrainLightMap` tasks and `.olm` resources; the pass multiplies a white-diffuse cell mesh by a lightmap texture. [Decomp][Asset]
- The terrain pass in the reconstruction computes triangle normals and other geometry data, but its D3D terrain cell vertex format carries masks/UVs, not a normal-lit colour. Pending recovery adds approximate normal lighting (`0.60 + 0.40 * N·L`); that is a recovery approximation, not confirmed retail terrain shading. [Decomp][Pending]
- Terrain lighting/ramp details, lightmap coverage for models vs terrain, and the exact influence of the Dirlight/task base state remain medium-confidence gaps. [Inferred]

### Fog

- Mesh passes use linear vertex fog (`FOGVERTEXMODE = LINEAR`, table fog disabled), with global fog colour and density from `GlobalLight`. [Decomp]
- For each model/object, fog start and end are recomputed from the camera-plane distance to the object's centre plus/minus its radius, fog density and near-plane scale. The recovered formulas convert exponential factors into linear start/end distances and write them as fog start/end state. [Decomp, medium-high confidence]
- Terrain/software fog uses an exponential factor from depth and the terrain fog range, with colour from the terrain fog category; some passes fold fog into vertex alpha/specular. Sky and QVertex immediate draws disable fog. [Decomp, medium confidence]
- A shared viewport render-state word controls whether fog is enabled in some passes; its source is a viewport task field and is not fully mapped. [Decomp]

### Bevy mapping

- Bevy 0.20.1 has `GlobalAmbientLight`, `DirectionalLight` and `DistanceFog` with `FogFalloff::{Linear, Exponential, ExponentialSquared, Atmospheric}`. They can provide a rough placeholder on `StandardMaterial`. [Bevy docs]
- `DistanceFog` is camera/global and PBR-oriented. It cannot express original per-object fog ranges, the terrain/object category split, keyframed ambient/fog arrays or legacy clamped vertex lighting. Use a custom `MaterialExtension` shader with uniforms for ambient, directional lights, per-object fog start/end, and fog colour/density; or bake vertex lighting/fog per mesh/object for the map viewer. [Bevy docs][Inferred]
- A custom unlit or custom-lit material should implement the original diffuse-only vertex lighting (`ambient + sum(N·L * light)`), no specular, no IBL, with direct 8-bit colour output. [Inferred]

## 6. Sky rendering

- `FlatSky` tasks configure the sky background/clear colour, sky dome angle, five colour stops (top, middle 1, middle 2, bottom 1, bottom 2), a colour-snap flag, and mesh-level colour/scale inputs. [Asset][Decomp]
- The sky dome is a fixed 321-vertex sphere: a top cap, 15 latitude rings of 20 vertices, and a closing 20-vertex ring, with 1860 indices. Positions use radius `0.8 * 409,600,000` raw units. [Decomp]
- Vertex colours interpolate the five RGB stops by latitude and longitude: above the dome angle it blends top/middle stops; below the angle it blends middle/bottom stops around the equator, with per-vertex longitude weighting. [Decomp]
- The dome render state has no depth test/write, fog, alpha blend, alpha test, lighting or texture. It uses vertex colour as diffuse and a transform scaled by the near-plane scale; its rotation derives from the first active pooled effect direction in the recovered code. [Decomp]
- Each child `FlatSkyLayer` has a texture name, UV scale, U/V scroll velocities, wrapped U/V offsets, opacity and RGB tint. The layer is drawn as a screen-space 13x2 strip grid (26 points). Camera rays are projected onto a plane using `levelScale / projectZ`; UV is `worldXY * layerScale + wrappedOffset`; alpha uses a near/grid fade from `nearFactor`, `levelScale` and `gridScale`, clamped below 1 and multiplied by layer opacity. [Decomp][Asset]
- Layer offsets advance each update by the scroll velocity and wrap to `[0,1)`. Layer textures are loaded through the same LOOP path. [Decomp]
- `FlatSkyLayer` count is bounded in the reconstructed renderer; retail tasks supply one or two layers depending on mission data. [Pending][Asset]
- QVM parameter strings near sky tasks include "Fog Amount" and "Fog Color"; their owner and whether they affect sky/fog state is unresolved. [Asset; open gap]

### Bevy mapping

- Build the dome as a mesh with vertex colours or generate the piecewise gradient in a custom unlit material. Attach the sky root to the camera, disable depth write, cull as needed, disable fog and tone mapping, and set the camera clear colour from the FlatSky sky colour. [Inferred]
- Implement cloud layers with a custom material shader (ray/plane projection, scroll, near fade, tint, alpha blend) or precompute/update a small textured strip mesh. `AlphaMode::Blend` covers the blend mode; a custom shader is needed for the projection and near fade. [Bevy docs][Inferred]
- If cloud layers need exact screen-space strip geometry or ordering, a custom material/system is simpler than forcing `StandardMaterial`. [Inferred]

## 7. Colour, gamma, format and aspect handling

- Rendering is 8-bit device colour space: texture bytes, vertex colours, lighting, fog and blending are used directly by D3D7 fixed function with no sRGB decode, linear-space lighting or tone mapping in the recovered code. [Decomp; medium-high]
- Mission colours are floats in 0..1 converted to 8-bit channels. Fog density is scaled on apply; alpha test thresholds are expressed in 0..255. [Decomp]
- `GOGfxGamma` defaults to 1.0 and is stored in the player profile; the config script and profile writer both persist it. No runtime gamma-ramp or colour-transform application was found in the recovered rendering code. Retail gamma behaves as an open question; test by changing `GOGfxGamma` in retail. [Asset][Decomp gap]
- Texture filtering, 5/6-bit source formats and 16-bit surface modes can introduce banding and dither differences that should be judged visually. [Decomp][Inferred]
- Aspect handling is fixed 4:3 angular framing stretched to the full viewport by the aspect formula above; native retail baseline is 640x480. [Decomp]
- Windowed presentation blits the back buffer to the client rectangle; the GDI fallback uses `StretchDIBits` to the client area. The pending recovery's fixed 640x480 render stretched to any window is a similar presentation approximation, not a recovered original setting. [Decomp][Pending]

### Bevy mapping

- Use a parity camera with `Tonemapping::None` and `DebandDither::Disabled`; disable PBR environment/IBL and bloom. Confirm the colour-target/sRGB encoding path with flat swatches before trusting shader output. [Bevy docs verified: types exist in 0.20.1]
- Enable dithering only where the original pass does; otherwise chromatic banding will differ. [Inferred]
- When loading LOOP textures into Bevy `Image`, choose the image format and texture view colour space explicitly. For parity, preserve decoded 8-bit values and do not apply an extra linearization or display gamma correction. [Inferred]

## 8. Mission data feeding render state

Retail `objects.qvm` string tables confirm these render-task and parameter families; pending mission extraction maps them into tasks. Exact values belong to the QVM and terrain-format tickets. [Asset][Pending]

| Mission task/source | Render-state inputs | Confidence |
| --- | --- | --- |
| `GlobalLight` + `GlobalLightKeyframe` | Five category sets (terrain, objects 1-4): ambient colour, fog colour, fog density; extra base-state floats including texture-filter parameters; keyframe interpolation. | High for structure, medium for usage. [Decomp][Asset] |
| `Dirlight` + `DirlightKeyframe` | Direction, colour/keyframe direction, angular/ambient effect parameters; active directional lights and pooled effect. | High structure, medium render mapping. [Decomp][Asset] |
| `FlatSky` + `FlatSkyLayer` | Clear/sky colour, dome colour stops/angle/snap, cloud layer texture, scale, scroll, opacity, tint, near/grid fade parameters. | High. [Decomp][Asset] |
| `MipMapControl` | LOD mode and standard/trilinear LOD bias fields; stage `MIPMAPLODBIAS`. | Partial. [Decomp][Asset] |
| `TextureModifier` | Bitmap selection masks, scale/tile shifts, origin and grid snapping; selects terrain materials per world position. | High for mask structure; mapping in terrain notes. [Decomp][Pending] |
| Terrain scripts (`terrain.qvm`) | 32 material levels x 7 fields, 8x8 tile maps, layer scale/tile sets, terrain textures and modifier order. | High for task names; details pending format ticket. [Asset][Pending] |
| `TerrainLightMap` + `LightmapInfo` + `.olm` in `lightmaps.res` | Per-tile lightmap resources/render entries; multiplicative terrain lightmap pass and lightmap UV math. | Medium-high. [Decomp][Asset] |
| `LODSettings` | Object/model/bone detail height/limit scaling and fade basis. | High. [Decomp] |
| `objects.qvm` model/material tasks | Instance transforms, model selection, model/terrain texture bindings, viewport/model scene tasks. | Formats owned by other tickets. [Asset][Pending] |
| `config.qsc` / profile | Default 640x480x32, gamma 1.0, device GUID, performance option flags. | High. [Asset] |

## 9. Bevy 0.20.1 capability split

| Area | Bevy 0.20.1 capability verified | Gap for IGI parity |
| --- | --- | --- |
| Geometry | `Mesh` with arbitrary vertex attributes, `Mesh3d`, `MeshMaterial3d` | None for static meshes; custom vertex attributes carry UV1/colour masks/lightmap UVs. |
| Images/samplers | `Image`, `ImageSamplerDescriptor`, `ImageAddressMode`, `ImageFilterMode` | No sampler LOD bias field; separate sampler settings per pass may need custom material or shader. |
| Materials | `StandardMaterial` (`unlit`, `alpha_mode`, `cull_mode`, `double_sided`, `depth_bias`, `fog_enabled`), `ExtendedMaterial<B,E>` and `MaterialExtension` | Fixed-function diffuse-only lighting, dual alpha-test+blend, two-stage terrain masks, additive/multiply passes, direct 8-bit output need custom shaders. |
| Lighting/fog | `GlobalAmbientLight`, `DirectionalLight`, `DistanceFog` + `FogFalloff` | PBR lighting and global fog do not match legacy vertex lighting, category fog and per-object fog ranges. Use custom uniforms/shader or bake. |
| Camera/aspect | `Camera3d`, `PerspectiveProjection` with vertical `fov` and automatic `aspect_ratio` | Original fixed 4:3 projection with stretch on non-4:3; override projection or use 4:3 target. |
| Sky | Mesh + custom `Material`, `AlphaMode::Blend`, clear colour, camera child | Projected scrolling cloud strip, near fade, vertex-colour dome and sky rotation need custom geometry/shader. |
| Visibility/LOD | Automatic frustum culling, entity visibility | Terrain control-tree LOD/morph and model LOD lists need a custom system. |
| Colour pipeline | Camera can set `Tonemapping::None` and disable deband; colour spaces are explicit | Bevy defaults use linear lighting/tonemapping/sRGB; calibrate swatches and avoid PBR. |

Bevy docs used: `docs.rs/bevy/0.20.1` pages for `PerspectiveProjection`, `AlphaMode`, `StandardMaterial`, `ExtendedMaterial`, `MaterialExtension`, `ImageSamplerDescriptor`, `ImageAddressMode`, `ImageFilterMode`, `DistanceFog`, `FogFalloff`, `GlobalAmbientLight`, `DirectionalLight`.

## 10. Diagnostic visual checks

1. **4:3 framing and aspect:** render the spawn view at 640x480 with a known yaw/pitch. Compare a landmark's screen position against retail. Repeat at 16:9 to decide whether to match the original stretch or adopt a viewer-specific policy. [Decomp formula; retail check required]
2. **FOV sanity:** compare horizontal angular span using two landmarks near screen edges. Default horizontal tangent is 1.0 (90 degrees), vertical about 73.74 degrees; the pending 75-degree vertical approximation will differ by roughly 1.3 degrees vertically. [Decomp][Pending]
3. **Texture magnification/minification:** view a tiled ground/wall surface at grazing angle. Compare linear min/mag + nearest mip against trilinear and point sampling; check distant mip pops and RGB555/565 banding. [Decomp][Pending]
4. **Sampler boundaries:** inspect tiled terrain edges for bleed (clamp) and model/sky textures for wrap seams; verify immediate-mode sprites stay point/clamp unless flagged. [Decomp]
5. **Alpha cutouts and blending:** inspect chain-link fence and foliage/alpha geometry: check whether alpha 1 of 255 passes, whether cutout edges blend, and whether additive/multiplicative sections use the expected factors. [Decomp]
6. **Depth:** inspect coplanar decals, chain-link over terrain, sky behind terrain and lightmap overlay; confirm no z-write from sky/clouds/lightmaps and compare any 16-bit depth artifacts. [Decomp][Inferred]
7. **Terrain multi-layer:** choose a cell on a material/LOD boundary. Verify base texture, additive second layer and multiplicative lightmap modulation; check UV alignment, clamp behaviour and mask threshold near 0.3. [Decomp][Pending]
8. **Terrain LOD transition:** fly toward a distant hillside; observe morph threshold (screen-radius descent around 100 px) and heightmap displacement onset; compare popping and morph smoothness. [Decomp][Pending]
9. **Vertex lighting:** rotate a building model relative to Dirlight direction. Verify diffuse-only Gouraud shading, white default material, no specular, ambient from GlobalLight category 1, and sky/object lighting changes at keyframe times. [Decomp]
10. **Fog:** fly away from an object across its fog range; compare per-object fog start/end against a global `DistanceFog` approximation. Check terrain category fog and terrain exponential falloff separately. [Decomp][Inferred]
11. **Sky:** compare sky background clear colour, five-stop dome gradient, dome angle and cloud rolling near the horizon; verify scroll speed/wrap, near fade, tint and blend, and whether sky/clouds rotate with the active light direction. [Decomp]
12. **Colour/gamma:** capture flat swatches (sky stop, fog colour, unlit texture) with `GOGfxGamma=1.0`. Check for tonemapping, sRGB double conversion and dithering. Change gamma in retail if available to determine whether it affects output. [Asset][Decomp gap]
13. **Transparent ordering:** overlap transparent panes, cloud layers and terrain additive edges; check ordering against retail and record whether Bevy distance sorting is acceptable. [Inferred]

## 11. Open gaps requiring retail comparison or more recovery

- Exact default FOV tangent per camera/view mode and whether non-4:3 stretches; reconcile pending 75-degree vertical approximation with the decompiled default formula.
- Runtime effect of `GOGfxGamma`; no application path was recovered.
- Mipmap source content, nearest-mip vs trilinear differences, `SetLOD` base-mip offset and full `MipMapControl` mode semantics.
- Exact alpha semantics for LOOP format 3/67 textures and threshold 1 vs 10 vs 128; interaction of alpha test and blending on model sections.
- `GlobalLight` base-state fields ("Texture filter ambient colour/scale/gamma"), category 2-4 assignment, and `Dirlight` angular/ambient effect mapping.
- Per-object fog range formulas and terrain fog palette/ramp; shared viewport fog-enable word.
- Terrain two-layer vertex mask weights, additive/multiplicative pass order, lightmap tile lookup/UV and whether model lightmaps are used; layer-2 blending and heightmap details.
- Sky cloud projection constants, dome rotation source, sky-layer ordering, and "Fog Amount"/"Fog Color" task ownership.
- Exact draw-order tie-breaks, deferred command sort-key composition, dynamic section cull state/winding, and transparency sort key.
- Terrain control-tree level limit discrepancy (16 vs 17), visit limit, far cutoff and sector fade interaction.
- Model LOD threshold values from retail `LODSettings`/model data for the map viewer's default distance.
- Bevy colour-space/sRGB path and whether shared custom material render phases are required for exact pass ordering.

## 12. Clean-room note

All findings above describe behaviour and constants from the reference binary, public format readers and structural asset inspection. No reconstructed source, decompiler output, binary addresses, proprietary asset payloads or local environment paths are reproduced here.
