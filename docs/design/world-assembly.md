# Static world assembly

`igix-world` is the Bevy-free CPU scene boundary. It consumes extracted mission records, mounts the mission archives, parses the static formats and produces one deterministic `WorldScene` for the renderer and host.

## Inputs and mounting

`load_world` runs the mission bootstrap loader and then calls `build_world`; `build_world` also accepts already-extracted `MissionData` for tools and tests. The level package stem comes from the last segment of the confirmed level path, and the common package stem comes from the parent of `common`. Four required archives mount into an `igix-assets::ResourceStore` in first-mount-wins order: level models, level textures, common models and common textures.

The level and common MTP packages are parsed before model lookup and merged first-wins, so level model mappings override shared common entries. Every placed model resolves through the mounted model archive and its ordered MTP texture list; every section texture resolves through the mounted texture archives. Missing archives, mappings, models or textures fail with a structured `WorldError` naming the logical input and pipeline stage.

## Coordinates, transforms and models

Raw positions use z-up 1/4096 m units. The engine mapping is `(rawX, rawZ, -rawY) / 4096`, and the world origin is anchored at the unique `HumanPlayer` spawn. Every placement translation and vertex position is computed in f64 before rebasing to render-local f32 relative to that origin. The camera starts at render-local zero with yaw `gamma + pi` and pitch zero.

Model-local vertices convert through the same axis mapping and scale. Normals are axis-mapped, normalized and fall back upward when zero. Format 0 and format 3 rigid models load into shared meshes with one section per REND material slot; format-1 skinned models are rejected by the rigid baseline. Each section keeps its local vertex span, rebased triangle indices, primary UV set, optional format-3 secondary UV set, optional format-3 lightmap page selector, white vertex colour, raw REND header bytes and baseline draw-state descriptor. Untextured `0xffff` slots stay unbound. Shared meshes are referenced by placements in task order with full three-angle raw Euler orientation converted into an engine quaternion and precomputed render-local bounds.

Object lightmaps load from the level `lightmaps/lightmaps.res` archive when present. Nested `Task_New` calls are recovered as a task tree from trailing unit arguments; each `LightmapInfo` task owns its parent tree, whose ref sequence walks the owner model LOD chain, magic `ATTA` attachments (non-portal then portal attachments, recursively), and model-bearing script descendants in task pre-order. Each ref maps to `<logical_id>_<ref>.olm`; magic, 60-byte header, fixed 44-byte page records and BGRA page pixels are decoded, page dimensions are validated against each model LOD's LTMP array, and LOD-0 placement bindings store page texture indices for format-3 sections. Pages upload as clamp-sampled display-space textures and section page selectors choose the matching page; missing archives leave placements unlightmapped.

## Terrain

The `.ctr` control table is composed of shared control records: children reference reusable cells, so one record can occupy several spatial locations. A breadth-first pass from cell 1 records each shared record once with its first parent state, producing 11,022 table entries including the null slot and 2,160 leaf records on level1. Each table entry stores raw and render-local centres, half-extent, bounds, active mask and geometry block index.

Terrain rendering uses a separate spatial LOD cut walked from cell 1 over the active child slots with the recovered orientation permutation and rotation composition. Each repeated reference is placed at its own spatial centre. Cells intersecting the placement bounds expanded by 400 m stop at level 15, cells in the outer 2,500 m viewer margin stop at level 12, and cells outside the outer margin are pruned. A cell emits its own `.cmd` geometry block at the selected LOD, so the cut is disjoint and includes coarse internal-node geometry instead of relying only on unique table leaves. This static cut approximates the original projected-radius LOD traversal; dynamic LOD and morphing remain deferred.

Every emitted cell decodes its `.cmd` block into raw vertices using the cell orientation, centre and level scale. Group-B vertices inherit their reference vertex's morph weight, blend positions toward it, and record a parent material when the reference material differs. The recovered morph weight is baked from distance to the spawn camera position. Normals accumulate from face cross products over the morphed positions and map into engine space. The `.bit` bitmap grid and `TextureModifier` tasks select per-vertex materials: tasks snap to centered power-of-two grids, sample four mask corners bilinearly and accept a match at `0.3`, testing modifiers in reverse registration order with material 0 as the fallback.

Validated terrain material tables keep all 32 seven-field level records and 8x8 row-major tile maps. For each material group, projection B evaluates the second scale/tile-set pair and projection A evaluates the first pair, chooses XY/YX/XZ planes from the packed vertex selector bits and stores both UV sets. Cell material groups are sorted by material index; per-vertex projection-B and projection-A grayscale masks follow the recovered weight/squared-weight parent-material crossfade formula. The first material group's selected layer is opaque and every remaining material/layer group is additive; groups whose cell weights fall outside the near/far morph thresholds emit only their active projection layer. Every cell also carries a lightmap UV when a snapped `TerrainLightMap` placement covers the cell, applied once per cell through its first material group; `.lmp` chunks become display-space textures through the 256-entry terrain palette. `HeightMap` placements and modifier placements stay in scene data; heightmap displacement and dynamic world-space LOD morphing remain deferred.

Terrain pass descriptors make base, additive and lightmap states explicit: opaque base writes depth, additive and multiplicative lightmap passes disable depth writes, and all three disable culling.

## Sky and lighting

`FlatSky` supplies the clear colour, fog amount, projected plane parameters, dome angle in radians and five colour stops. `SkyDome Snap Colours` copies opposite middle/bottom stops when set, and the scene stores the six-stop dome gradient as well as decoded cloud-layer textures. `FlatSkyLayer` tasks keep texture path, resolved texture index, scale, scroll speeds, opacity and tint in task order.

Static mission-start lighting selects the earliest time keyframe for both global and directional lights. Five terrain/object categories carry ambient, fog colour and `fog_density * 0.0005`. The `GlobalLight` base fields, keyframe sky/water colours, directional task flags and a normalized engine-space direction derived from the selected keyframe angles are retained. The terrain palette ramps from terrain ambient plus directional front colour. Animated lighting keyframes remain preserved in mission data but are not simulated.

## Provisional behavior and failure policy

`WorldScene::provisional_markers` records the assumptions that wait for maintainer playtesting: spawn anchoring and Euler signs, row-major tile lookup and modifier blending, projection-layer mask details, object lightmap ref layout and page selection, model draw states and directional/terrain lighting formulas. Deferred items are heightmap displacement, dynamic terrain/model LOD morphing, ATTA magic-object rendering, animated lighting, fixed-function dither and gamma emulation.

Malformed typed records, missing required spawn/sky context, invalid terrain table references, out-of-range modifier grids, mismatched lightmap dimensions and unsupported skinned models fail closed with `WorldError` categories, logical input names, optional offsets and a `BoundaryDiagnostic` conversion. The scene builder returns no partial world.
