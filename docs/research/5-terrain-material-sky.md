# Research 5: IGI terrain, materials and sky representation

## Scope and sources

This report covers the static terrain, terrain materials, sky and static placement conventions needed to draw `missions/location0/level1` (`Trainyard`) faithfully.
Container framing for ILFF, MEF, MTP and LOOP belongs to ticket 4; Bevy and renderer mapping belongs to the renderer ticket. This report records the data contract and the decoding rules between them.

Pinned references come from ticket 3:

- Primary clean-room reference: `harzowl/project_igi-decomp@c5782c93e8ac126290165953975b6fd37f98ca9f`.
- Secondary behavioral cross-check: `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff`.
- Retail corpus: measured read-only from the retail data tree, not committed and not quoted as payloads.
- Unpublished local mission-slice work is treated as a pending lead and is labelled **pending local** wherever it adds detail beyond the pinned references.

Status words: **confirmed** means direct corpus measurement or pinned primary reader evidence; **inferred** means secondary recovery behavior with partial verification; **pending** means unpublished local work or an unresolved check; **stale** means a pinned note conflicts with direct measurement.

## Level1 input inventory and overrides

Direct corpus measurements for `missions/location0/level1`:

| Input | Size (bytes) | Role |
| --- | ---: | --- |
| `terrain/terrain.ctr` | 352,704 | 11,022 terrain control cells of 32 bytes |
| `terrain/terrain.cmd` | 508,696 | Packed terrain geometry blocks |
| `terrain/terrain.bit` | 71,552 | 256-entry bitmap-grid table plus bit masks |
| `terrain/terrain.hmp` | 52,995 | 256-entry height-grid table plus 8-bit samples |
| `terrain/terrain.lmp` | 461,360 | 268 indexed lightmap chunks |
| `terrain/terrain.tex` | 590,764 | 18 terrain texture blocks (LOOP v9) |
| `terrain/terrain.qvm` | 12,733 | `CreateTerrainMaterial` and `CreateTerrainTileMap` calls |
| `lightmaps/lightmaps.res` | 1,668,412 | 1,308 `obj#####_#####.olm` object lightmap entries |
| `level1.mtp` | 26,528 | 415 model names, 393 texture names, 393 GTT pairs, INST table |

Shared `missions/location0/common` provides `textures/sky_layer1.tex` (16,416 bytes), `textures/sky_layer2.tex` (8,224 bytes), `location0.mtp`, `models/location0.res` and `textures/location0.res`.

`mission.qvm` calls `DefineMission` with level path `missions/location0/level1` and common path `missions/location0/common`.
`objects.qvm` contains the static world inputs plus gameplay tasks.
Relevant direct task counts: `FlatSky` 1, `FlatSkyLayer` 2, `TextureModifier` 9, `HeightMap` 3, `TerrainLightMap` 268, `EditRigidObj` 380, `Building` 26, `Door` 23, `HumanPlayer` 1, `HumanSoldier` 29, `AIGraph` 11 and `PatrolPath` 37.

Level-specific overrides:

- All terrain files and `terrain.qvm` live under `level1/terrain`; there is no shared terrain fallback.
- Mission archives mount first-mount-wins, so `level1/models/level1.res` and `level1/textures/level1.res` override duplicate logical names in common `location0.res`.
- `level1.mtp` is parsed before `common/location0.mtp`; the first model-to-texture mapping seen for a model name is kept.
- Both `FlatSkyLayer` tasks reference `missions/location0/common/textures/sky_layer1.tex` by full logical path. Common `sky_layer2.tex` exists but is unused by `level1`.
- Terrain lightmaps for level1 are in `terrain.lmp`; `lightmaps.res` holds a separate object-lightmap resource set.

## Coordinates, units and static placement

- Raw task and terrain coordinates are z-up. One metre is 4096 raw units, so 1 raw unit is 1/4096 m.
- The recovered raw-to-engine axis mapping is `(rawX, rawZ, -rawY)` after subtracting an origin; engine Y is up. Equivalently raw X maps to engine X, raw Z to engine Y, and raw Y to negative engine Z.
- The origin is a free translation. The recovered mission runtime anchors it to the `HumanPlayer` spawn raw position: `(24,578,514, -55,852,816, 174,421,680)` and spawn yaw argument `3.095987` radians. Raw magnitudes reach about 1e8, so keep raw intermediate maths in 64-bit integers or double and rebase early for float rendering.
- Raw yaw is a row-major rotation about the raw Z (up) axis. Static object yaw maps directly to engine yaw about Y. Human and camera heading needs `rawYaw + pi`, because the human model forward is local raw +Y which becomes engine local -Z.
- Model local coordinates use the same axis mapping and 1/4096 scale to convert to metres. The `level1.mtp` INST/GTT/TEXF data maps models to texture lists; it does not contain world placements.
- World placements and yaw come from `objects.qvm` `Task_New` tasks: `EditRigidObj`, `Building`, `Door`, `HumanPlayer` and `HumanSoldier`. The pending local mission loader reads position from task arguments 3..5, yaw from argument 8 (`Door`: 11), and model name from argument 9 (`Door`: 12); human model/yaw are arguments 7/6. Treat exact task argument indices as **pending** until checked against each task declaration.

The axis/unit conventions above are **inferred** from recovered runtime behavior; raw spawn values and task existence are **confirmed** directly from `objects.qvm` and `mission.qvm`.

## Terrain control tree and geometry

### Control tree (`terrain.ctr`)

`terrain.ctr` is 11,022 records of 32 bytes.
Record layout:

- `+0x00`: eight little-endian `u16` child cell indices.
- `+0x10`: eight rotation bytes, each using 3 bits (0..7).
- `+0x18`: active-child bit mask byte.
- `+0x1C`: little-endian `u32` byte offset into `terrain.cmd`.

Cell 0 is all zero and unused. Cell 1 is the root. All cells 1..11021 are reachable from the root.

Direct traversal measurements:

- Maximum tree depth is 17; levels 0..17 contain 1, 4, 4, 4, 4, 4, 8, 18, 66, 132, 467, 788, 1182, 1622, 1985, 2293 and 2160 cells respectively.
- All depth-17 cells are leaves (mask 0). Depth-16 cells have active masks and children at depth 17.
- 8,861 cells have a non-zero active mask.
- There are 5,005 distinct geometry blocks referenced (including offset 0), shared by many cells.

Each cell covers a cube centred at its computed raw position with half-extent `2^(30 - level)` raw units.
The root is centred at raw `(0,0,0)`; a child centre is the parent centre plus or minus `2^(29 - level)` raw units on each axis according to the child's spatial side.
The tree stores children in an orientation-dependent slot order: a 64-entry permutation over 3-bit orientation and the x/y/z low side bits maps a spatial octant to a stored child slot, and a cell's stored 3-bit rotation combines with the parent orientation to produce the child orientation.
The exact permutation table and rotation composition are recovered in the secondary reference and must be ported without copying its code; mark them **inferred** until cross-checked on child bounding boxes.

Traversal in the recovered renderers descends while the active mask is non-zero, the level is below a cutoff and the projected cell radius exceeds a threshold (about 100 pixels), otherwise it draws that cell's geometry as a coarse LOD.
The pinned secondary renderer stops descending at level 16; the pending local mission slice descends to depth 17 and the corpus contains leaf geometry at depth 17. Treat the exact render cutoff as **pending** and validate visually against the retail look.

### Geometry (`terrain.cmd`)

Geometry is addressed by byte offset from the `.ctr` cell; offset 0 is a valid geometry block used by the root (the root record stores 0). Cell 0 is the only null cell. Blocks are variable length and shared across cells.

Block header at the geometry offset:

- `+0x00`: little-endian signed `i16` triangle count.
- `+0x02`: signed `i16` vertex array byte offset from block start plus 8.
- `+0x04`: signed `i16` group-A vertex count.
- `+0x06`: signed `i16` group-B vertex count.
- `+0x08`: `triangleCount` little-endian `u32` triangle words.
- `+0x08 + vertexOffset`: `(groupA + groupB)` little-endian `u32` packed vertices.

In `level1` all 5,005 blocks parse: vertex offset always equals `4 * triangleCount`, total 55,224 triangles, 61,940 vertices and 38,399 group-B vertices.
Each triangle word uses bytes 0, 1 and 2 as three vertex indices; the high byte is always `0xE0` or `0xF0` in this level and has unknown meaning; both recoveries ignore it.

Packed vertex fields:

- Bits 26..31: 6-bit X, minus 24.
- Bits 20..25: 6-bit Y, minus 24.
- Bits 14..19: 6-bit Z, minus 24.
- Bits 0..5 of group-B vertices: index of a group-A reference vertex; all 38,399 references are in range.
- Bits 6..7 and 8..9: planar UV selector bits used by the two material projections according to the pending local reconstruction.

Cell geometry units: scale is `(2^30 >> level) / 24` raw units per packed unit, equivalent to `2^(27 - level) / 3` raw units.
Vertex positions are cell centre plus the oriented packed delta for X/Y and the packed delta for Z; the 6-bit range minus 24 maps approximately to the cell's half-extent.
Orientation rotates/reflects the packed X/Y using the 3-bit cell orientation before adding the cell centre.

Group-A and group-B vertices support different LOD/morph behaviour in the recovered cell builder; for a faithful viewer, decode both groups and their reference indices rather than treating group B as ordinary vertices.

## Terrain textures and material tables

### Terrain textures (`terrain.tex`)

`terrain.tex` is a LOOP v9 container with 18 blocks.
The header declares block count 18 at `+0x20`, 128×128 dimensions, format 2 (RGB555, 2 bytes per pixel) and a 312-byte embedded LOOP v6 trailer at `0x90274` after all pixel data.
Each block record is 32 bytes from `+0x34`; the first record has pixel offset `0x274`, format 2 and 128×128 size.
18 × 128 × 128 × 2 = 589,824 bytes; `0x274 + 589,824 = 590,452`, plus the 312-byte trailer equals the 590,764-byte file.
Decode each as opaque RGB555. Terrain tile indices in `terrain.qvm` address blocks 0..17.

### Material script (`terrain.qvm`)

Direct disassembly shows six `CreateTerrainMaterial` calls (each 226 arguments) and eight `CreateTerrainTileMap` calls (each 65 arguments).
The calls are part of the level-specific terrain script; the primary pinned reader validates the QVM container but leaves these semantics pending.

`CreateTerrainMaterial` argument layout inferred from the secondary handler reconstruction and cross-checked against observed argument counts:

- Argument 0: material index (0..31 table capacity).
- Argument 1: integer field (level1 value 1 for every material).
- Arguments 2..225: 32 levels × 7 fields.
- Per-level fields: field 0 integer flag (1/TRUE in level1), fields 1 and 2 real values, field 3 real scaled by 0.5, field 4 integer tile set, field 5 real scaled by 0.5, field 6 integer tile set.

Level1 values:

- Six materials are defined (indices 0..5). Every material level has both scaled real fields equal to 1.0 (script value 2.0 × 0.5) and fields 1/2 equal to 2.0/0.0.
- Material 0 tile sets vary with level: levels 0..7 use tile set 0 for both projections; level 8 uses 0/1; levels 9..10 use 1/1; level 11 uses 1/2; levels 12..31 use 2/2.
- Materials 1..5 use tile sets 3, 4, 5, 6 and 7 respectively for both projections at all 32 levels.
- The engine table capacity is 32 materials × 32 levels; level1 uses 6.

The field roles above are **inferred** from the secondary script-command handler; the argument values and counts are **confirmed** from direct `terrain.qvm` measurement.

`CreateTerrainTileMap` argument layout: argument 0 is tile-set index (0..63 capacity); arguments 1..64 are 64 texture indices for an 8×8 tile map.
Level1 defines 8 tile sets:

- Map 0: all 0.
- Map 1: values 1..2.
- Map 2: values 3..6.
- Map 3: values 7..10.
- Map 4: all 11.
- Map 5: values 12..13.
- Map 6: values 14..15.
- Map 7: values 16..17.

### Material evaluation

A material level table entry is 0x1C bytes inside a 0x04 header plus 32 entries.
The recovered field offsets are: `+0x0C` scale X, `+0x10` tile set X, `+0x14` scale Y, `+0x18` tile set Y; the first 4 bytes of an entry are the script integer flag followed by two floats whose meaning is unresolved.

Two material projections are evaluated:

- Projection X: scale X, tile set X, shift `(23 - level) & 31`.
- Projection Y: scale Y, tile set Y, shift `(22 - level) & 31`.

For each projection at a raw world position `(X, Y)`:

1. Compute rounded `scale * X` and `scale * Y` and arithmetic-shift right by the projection shift to get integer coordinates.
2. Tile column is `(coordX & 0x7FF) >> 8`; tile row is `(coordY & 0x7FF) >> 8`.
3. Look up the tile index in the 8×8 tile map using low 3 bits of row and column.
4. Base UV is `((coord & 0xFF) + 1) / 256` for U (X coordinate) and V (Y coordinate); texture 128×128 sampling repeats with this 256-step UV.

Pinned secondary indexing is row-major: `tileMap[(tileRow & 7) * 8 + (tileColumn & 7)]`. The pending local loader uses column-major `(tileColumn & 7) * 8 + (tileRow & 7)` and clamps high levels; treat row-major as the leading candidate and flag the transposition for direct visual or disassembly recheck.

The pending local reconstruction adds per-vertex selection of the UV plane from packed selector bits (XY/XZ/YZ using cell-relative coordinates) and blends both material projections by LOD morph weight. The pinned secondary reconstruction uses the 22-level projection for its single opaque pass and keeps both projections available. Both projections and the per-vertex selector bits must be decoded for retail-faithful texturing.

## Terrain modifiers and heightmaps

### Bitmap grid (`terrain.bit`) and `TextureModifier` tasks

The pinned primary reader treats `.bit` as opaque 16-byte framing only; direct measurement shows a 256-entry table of 12-byte little-endian records at the start of the file:

- `+0x00` `dataOffset` (stale in corpus; do not use for payload addressing).
- `+0x04` flags (zero in level1 entries).
- `+0x08` `count`, one of 32, 64, 128 or 256.

The payload starts at `0xC00` and each non-zero entry owns `count * count / 8` bytes of 1-bit mask data, written sequentially in table order.
For `level1`, 52 entries (ids 0..51) are non-zero with counts 32/64/128/256; `0xC00 + sum(count^2 / 8) = 71,552` matches the file size exactly.

`objects.qvm` defines 9 `TextureModifier` tasks with task names and values:

| Name | Level | Material | Bitmap id | Size |
| --- | ---: | ---: | ---: | ---: |
| Grass | 8 | 1 | 2 | 128 |
| Grass | 9 | 1 | 3 | 128 |
| Grass | 9 | 1 | 23 | 128 |
| Rock | 10 | 5 | 4 | 64 |
| Rock | 10 | 5 | 5 | 64 |
| Grass around base | 9 | 1 | 7 | 128 |
| Rock around base | 10 | 5 | 6 | 128 |
| Dirt inside base | 10 | 4 | 8 | 128 |
| Dirt inside base | 10 | 4 | 24 | 128 |

Task parameters are position (`ObjectPos`), level, material index, bitmap id, size and a trailing boolean read as false/editor flag by the pending loader.
The task parameter names above are **confirmed** from `objects.qvm` declarations; their memory mapping and sampling rules are **inferred** from the pinned secondary recovery.

Recovered modifier grid rules:

- Grid width equals the power-of-two bitmap count; `variant = max(2, log2(count) - 1)`, `scaleShift = variant - 2`, `tileShift = (30 - level) - variant`.
- Task position is snapped to a grid centre; origin is snapped centre minus `cellSize`, where `cellSize = 2^(30 - level)` raw units.
- Output scale is `(1 / 2^tileShift) * ((count - 1) / count)`.
- Mask byte index for grid cell `(x, y)` is `(y << scaleShift) + (x >> 3)`, with bit `x & 7` inside the byte (little-endian bit order).
- Cell material selection tests modifiers in a captured order stack; no match returns material 0. The pending local loader iterates modifiers in reverse registration order.
- The pinned renderer tests a single rounded bit per vertex; the gameplay/contact path also has a bilinear four-corner sample with threshold `0.3`. The pending local loader uses the bilinear test for vertex material selection, which is a difference to verify.

A modifier's material index selects entries 0..5 in the terrain material table; level1 uses materials 1 (Grass), 4 (Dirt) and 5 (Rock).

### Heightmaps (`terrain.hmp`) and `HeightMap` tasks

`terrain.hmp` uses the same 256 × 12-byte table layout; payload starts at `0xC00`, but each non-zero entry owns `(count + 1)^2` signed bytes (a `(count+1)` square grid with an extra border row/column).
For `level1`, 3 entries (ids 0, 1, 2) each have count 128, so each payload is 129 × 129 = 16,641 bytes; `0xC00 + 3 × 16,641 = 52,995` matches the file size exactly. Sample bytes range 7..121 with baseline 64.

`objects.qvm` defines 3 `HeightMap` tasks, all at level 11 with size 128, bitmap ids 0/1/2, `isEdit` false, `NORMALSMOOTH` 8 and `BLURSMOOTH` 7.
Task parameter names are **confirmed** from `objects.qvm`; the sampling formula is **inferred** from the pinned secondary recovery.

Recovered heightmap sampling/displacement:

- The heightmap output uses the same snapped-grid origin/scale mechanism as `TextureModifier`, with grid width 128 and row stride 129.
- Sample world X/Y bilinearly; clamp grid indices into `[0, gridSize-1]`.
- Displacement is `(sample - 64) * 256` raw units, i.e. 1/16 m per signed byte step, and is applied to terrain vertices at level 14 or deeper.
- Pinned secondary reconstruction applies displacement to all vertices at level ≥ 14. Pending local analysis adds level-14 group-A morph fading and group-B reference blending; treat that refinement as **pending**.

## Terrain lightmaps

`terrain.lmp` is a sequence of square 8-bit palettized chunks without a global header:

- Each chunk is a little-endian `u32` dimension followed by `dimension * dimension` bytes of palette indices.
- `level1` parses to 268 chunks consuming exactly 461,360 bytes.
- Dimension distribution: 138 × 16, 79 × 32, 40 × 64, 11 × 128.

`objects.qvm` contains 268 `TerrainLightMap` tasks (one parent carrying 267 child tasks in the script expression):
all 268 have unique `TextureIndex` values 0..267, and their `Size` distribution exactly matches the `.lmp` chunk dimensions. One task has `GeneratedWhenCreated` false; 267 are true. Task levels range 4..10.

Lightmap meaning from pinned secondary reconstruction:

- `TextureIndex` selects the `.lmp` chunk (0..267); `Size` is the chunk dimension/texel resolution; `Level` controls world cell alignment.
- The engine builds a 256-entry palette ramp (`index << 16` palette words in the recovered loader) for these indexed chunks.
- Lightmap render entries compute fixed-point placement: shift `(23 - levelShift)`, scale `1 / 2^shift`, texel scale `(256 / density) * 0.5`, and world offsets from the snapped reference position minus the cell size.
- Terrain rendering multiplies the opaque base pass by the lightmap in a third pass; lightmap UVs derive from world X/Y relative to the lightmap entry offsets, scaled by `entry.scale / 256` plus the texel offset.
- `lightmaps.res` separately contains 1,308 `.olm` entries named `obj#####_#####.olm`; this is object lightmap data, not the terrain `.lmp` chunk table.

Lightmap task placement data is **confirmed** by corpus/QVM measurement; the palette/UV/multiply semantics are **inferred** from the pinned secondary reconstruction. The current mission-slice runtime does not render terrain lightmaps; a faithful static viewer needs them.

## Sky: `FlatSky` and `FlatSkyLayer`

`objects.qvm` contains one `FlatSky` task named `TheSky` with two `FlatSkyLayer` child tasks.
Parameter names come from the QVM `Task_DeclareParameters` declarations; values come from direct disassembly of the `Task_New` calls.

### `FlatSky` task ("TheSky")

| Parameter | Level1 value |
| --- | --- |
| Fog Amount | 0.941667 |
| Z Pos | 4.0 |
| Distance | 100.0 |
| Fog Color (RGB) | (0.2, 0.288462, 0.4) ≈ (51, 74, 102) |
| SkyDome Snap Colours | true |
| SkyDome Angle | 15 degrees (0.261799 rad) |
| SkyDome Top Colour | (0.115385, 0.192308, 0.615385) ≈ (29, 49, 157) |
| SkyDome Middle Colour 1 | (0.403846, 0.596154, 0.673077) ≈ (103, 152, 172) |
| SkyDome Middle Colour 2 | same as Middle Colour 1 |
| SkyDome Bottom Colour 1 | (0.711538, 0.615385, 0.519231) ≈ (181, 157, 132) |
| SkyDome Bottom Colour 2 | same as Bottom Colour 1 |

The `Fog Color` also sets the display background/clear colour in the recovered handler.
`SkyDome Snap Colours` is true; the recovered write handler copies Middle Colour 2 from Middle 1 and Bottom Colour 2 from Bottom 1 when set. In `level1` those pairs are already equal, so snapping has no visual effect.

The sky dome uses five colour inputs to build six gradient stops: the pinned secondary `SetupSkyWaterMeshBuffers` duplicates the first input into stops 0 and 1 and stores the remaining four as stops 2..5. The pending local note names the mapping from script order c0..c4 to stops `[c0, c0, c2, c1, c4, c3]`; because level1 Middle 1/2 and Bottom 1/2 are equal, either order gives the same level1 result.

Recovered gradient evaluation (pinned secondary dome sampling and pending local screen-ray evaluation agree on the shape):

- Latitude is `asin(clamp(dirY))`; longitude phase is `atan2(-dirZ, dirX) / pi`, giving phase 0..2 around the dome.
- Longitude blend factor `delta = abs(phase - 1)` selects between adjacent stops.
- If latitude ≥ angle, use stops 0..3 and mix ratio `(latitude - angle) / (pi/2 - angle)`.
- Otherwise use stops 2..5; below `angle/2` ratio is 0, else `latitude / (angle/2) - 1`.
- Interpolate the two low/high stop pairs by longitude, then blend by `1 - ratio`, rounding/truncating to RGB bytes.

The pinned secondary reconstruction builds the dome as a spherical vertex grid; the pending local renderer evaluates the same direction function over a 32×24 screen-ray grid.
Either representation is acceptable if the direction-to-colour function matches.

### `FlatSkyLayer` tasks

Both layer tasks have identical geometry/scroll/opacity values except tint colour:

| Parameter | Layer 1 | Layer 2 |
| --- | --- | --- |
| Texture File Name | `missions/location0/common/textures/sky_layer1.tex` | `missions/location0/common/textures/sky_layer1.tex` |
| Scale | 0.000010 | 0.000010 |
| X Speed | 0.000310 | 0.000310 |
| Y Speed | 0.000060 | 0.000060 |
| Alpha/opacity | 1.0 | 1.0 |
| Color (RGB) | (0.75, 0.961538, 0.980769) ≈ (191, 245, 250) | (0.903846, 1.0, 1.0) ≈ (230, 255, 255) |

Both layers reference the same texture. `sky_layer1.tex` is LOOP v11 format 3, 64×64, 4 bytes per texel (ARGB payload at `+0x20`, 16,384 bytes); `sky_layer2.tex` is format 2, 64×64 RGB555, 8,192-byte payload and is unused by this level.

Recovered cloud-layer evaluation:

- Treat the camera direction as raw `(rawX, rawY, rawZ) = (dirX, -dirZ, dirY)`.
- `levelScaleRaw = ZPos * 4096`; `gridScaleRaw = Distance * 4096`.
- `nearDistance = gridScaleRaw - (gridScaleRaw - 409.6) * nearFactor`.
- For upward rays (`rawZ > 0`), intersect the FlatSky plane: `depthScale = levelScaleRaw / rawZ`, `worldX = depthScale * rawX`, `worldY = depthScale * rawY`.
- UV = `worldXY * layer.scale + offset`; offset is `scroll * time * 30`, wrapped to 0..1.
- Alpha near fade uses `scaledDepth = worldX*fRawX + worldY*fRawY + levelScaleRaw*fRawZ` (camera forward in raw z-up space); if `scaledDepth > 0` and `nearDistance <= scaledDepth`, alpha is `(nearDistance - nearDist*gridScale/scaledDepth) / (nearDistance - gridScale)`, clamped 0..0.999; otherwise 1. Multiply by layer opacity. Layer RGB is the vertex tint; draw texture RGB × tint with source-alpha blending over the gradient dome.
- The pinned secondary reconstruction projects a 13×2 strip grid over the viewport and interpolates UV/alpha; the pending local renderer evaluates a screen-ray grid with the same plane formula. Renderer sampling details belong to the renderer ticket.

Sky values, parameter names and texture headers are **confirmed** from the corpus; gradient and cloud formulas are **inferred** from the pinned secondary reconstruction with agreement from pending local analysis.

## Provenance records

### PRV-5-01: Level1 terrain and sky input inventory

- Status: confirmed
- Scope: `missions/location0/level1`
- Claim: The level has seven terrain files plus its own lightmaps, MTP and level-specific archives; shared sky textures live under `location0/common`.
- Evidence: direct corpus measurement; `missions/location0/level1/...`; `harzowl/project_igi-decomp@c5782c93e8ac126290165953975b6fd37f98ca9f docs/recovery/analysis-notes.md`.
- Verification: check the relative file set and sizes listed above.
- Clean-room note: sizes, counts and structural roles only; no assets or payloads.
- Recheck: corpus hash mismatch or level path change.

### PRV-5-02: Bitmap and height grid tables use a 256 × 12-byte header

- Status: confirmed (layout), inferred (field semantics)
- Scope: `terrain.bit`, `terrain.hmp`
- Claim: Both files start with 256 little-endian 12-byte records; payload begins at `0xC00`; `.bit` payload bytes are `count^2/8` and `.hmp` payload bytes are `(count+1)^2`, summed in table order.
- Evidence: direct corpus size checks; `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/physics.md`; pinned primary terrain reader preserves raw bytes and its 16-byte `.bit` framing is stale for semantic decoding.
- Measurement: level1 sums equal 71,552 and 52,995 bytes exactly.
- Verification: `0xC00 + sum(payload_bytes) == file_size`.
- Clean-room note: layout and counts only.
- Recheck: any level whose table header or payload sum differs.

### PRV-5-03: Terrain textures and sky layers are LOOP v9/v11

- Status: confirmed
- Scope: `terrain.tex`, `sky_layer1.tex`, `sky_layer2.tex`
- Claim: `terrain.tex` v9 has 18 128×128 RGB555 blocks and a 312-byte v6 trailer; the two common sky layers are v11 64×64, format 3 (4 bytes) and format 2 (2 bytes).
- Evidence: direct corpus measurement; `harzowl/project_igi-decomp@c5782c93e8ac126290165953975b6fd37f98ca9f docs/recovery/analysis-notes.md`.
- Verification: check header fields, block offsets and payload byte totals above.
- Clean-room note: header facts and counts only.
- Recheck: LOOP header parser revision or corpus hash change.

### PRV-5-04: Terrain script material and tile-map tables

- Status: confirmed (call counts/values); inferred (field roles)
- Scope: `terrain.qvm`
- Claim: Level1 calls `CreateTerrainMaterial` six times and `CreateTerrainTileMap` eight times; each material has 32 levels with 7 fields and each tile map has 64 entries; level1 uses 6 materials and 8 tile sets.
- Evidence: direct QVM disassembly and argument extraction; secondary handler reconstruction `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/physics.md`.
- Verification: disassemble `terrain.qvm` and count the 226- and 65-argument calls and value ranges above.
- Clean-room note: numeric structure only.
- Recheck: another level with different material/tile-map counts.

### PRV-5-05: Level1 sky, modifier, heightmap and lightmap task data

- Status: confirmed (task inventory, parameter names, numeric args); inferred (behavior)
- Scope: `objects.qvm`
- Claim: `TheSky` has the documented FlatSky parameters and two FlatSkyLayer children; level1 has 9 TextureModifier, 3 HeightMap and 268 TerrainLightMap tasks with the values and counts above.
- Evidence: direct QVM disassembly and task parameter declarations; secondary behavior `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/rendering.md` and `docs/modules/physics.md`.
- Verification: re-run task extraction over `objects.qvm` and compare counts and parameter tables.
- Clean-room note: no task dumps or assets.
- Recheck: any corpus/script change.

### PRV-5-06: Terrain control-tree and packed geometry format

- Status: inferred from pinned secondary behavior; cross-checked structurally on the corpus
- Scope: `terrain.ctr`, `terrain.cmd`
- Claim: 32-byte control cells form a depth-17 oriented tree rooted at cell 1; geometry blocks use a 4×`i16` header, 32-bit packed 6-bit vertices and 32-bit triangle words; scale is `(2^30 >> level)/24` raw units per packed unit.
- Evidence: `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/rendering.md` and `docs/modules/physics.md`; direct validation of all 5,005 geometry blocks in `level1`.
- Measurement: all blocks parse with valid indices; 55,224 triangles; 61,940 vertices; all group-B references valid.
- Verification: decode every cell and block; check bounds counts and tree depth.
- Clean-room note: no reconstructed table or code copied; reproduce the orientation permutation from the secondary behavior or derive from cube orientations.
- Recheck: re-verify orientation permutation and depth cutoff on additional levels or retail captures.

### PRV-5-07: Terrain material projection and tile-map order

- Status: inferred; open discrepancy
- Scope: terrain material evaluation
- Claim: two material projections use scale/tile set pairs with shifts `(23-level)` and `(22-level)`; pinned secondary indexing is row-major, while the pending local loader uses column-major and a clamped shift.
- Evidence: `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/rendering.md` and `docs/verification_ledger.md`; pending local mission-slice analysis.
- Verification: compare both index orders against retail terrain captures around a known tile-set boundary.
- Clean-room note: formulas and discrepancy only.
- Recheck: promote to confirmed after retail comparison.

### PRV-5-08: Heightmap, modifier and lightmap decoding rules

- Status: inferred; pending local refinements
- Scope: terrain modifiers, heightmaps, lightmaps
- Claim: modifiers use 1-bit masks with a derived grid scale; heightmaps sample 129×129 signed bytes with displacement `(sample-64)*256` raw units at level ≥ 14; lightmaps index the 268 `.lmp` chunks and multiply the opaque terrain pass.
- Evidence: `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/rendering.md`, `docs/modules/physics.md`, `docs/verification_ledger.md`; pending local mission-slice analysis for level-14/group-B blending.
- Verification: compare rendered terrain with and without each layer against retail frames.
- Clean-room note: rules only; no source.
- Recheck: re-measure payloads and confirm blending against retail.

### PRV-5-09: FlatSky gradient and cloud projection

- Status: inferred
- Scope: sky
- Claim: the FlatSky dome gradient uses latitude/longitude interpolation over six stops derived from five task colours; cloud layers project ray-plane UV with scroll and near-distance alpha fade; level1 uses the same cloud texture for both layers.
- Evidence: direct QVM values; `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/rendering.md` and `docs/verification_ledger.md`; pending local mission-slice renderer analysis.
- Verification: compare sky-only capture and slow camera rotation against retail.
- Clean-room note: formula summary only.
- Recheck: confirm renderer sampling grid does not affect colour/UV mapping.

### PRV-5-10: Static coordinate and yaw conventions

- Status: inferred
- Scope: static placements and terrain coordinates
- Claim: raw coordinates are z-up at 1/4096 m; engine mapping is `(rawX, rawZ, -rawY)` after an origin translation; static yaw maps directly to Y rotation while human/camera yaw adds pi.
- Evidence: `harzowl/projectigi-decomp-old@598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff docs/modules/` renderer/physics notes; direct raw spawn value measurement; pending local mission-slice analysis for spawn anchoring and task argument indices.
- Verification: check object positions against terrain height and inspect a known building/prop orientation in the viewer.
- Clean-room note: conventions only.
- Recheck: confirm per-task argument indices and yaw sign on a second level.

## Fly-around decode checklist and open gaps

Minimum for a faithful static fly-around of `location0/level1`:

1. Decode the control tree, oriented traversal, cell/triangle packed geometry and coarse/leaf LOD selection; keep group-A/B reference vertices.
2. Decode `terrain.tex` (18 RGB555 128×128 blocks) and the `terrain.qvm` material/tile-map tables; implement both material projections, row-major tile lookup and UV formula; resolve the tile-order discrepancy.
3. Decode `TextureModifier` bit masks and `HeightMap` 129×129 samples; apply material masks and level-≥14 displacement (including group-B/LOD refinement once verified).
4. Decode `terrain.lmp` lightmap chunks and the 268 terrain lightmap tasks; apply the multiplicative lightmap pass with the generated palette.
5. Decode `FlatSky` and both `FlatSkyLayer` tasks; render the six-stop gradient from direction, then the two projected tinted alpha cloud layers with scroll and near fade using `sky_layer1.tex`.
6. Convert raw placements and models with the shared axis/unit/yaw conventions and load MTP model-to-texture mappings before common overrides.

Open gaps:

- Publish or reproduce the pending local mission-slice findings before promoting terrain/sky/material formulas to confirmed.
- Resolve tile-map row/column order and high-level shift clamping between the pinned secondary and pending local implementations.
- Confirm the exact render traversal cutoff (level 16 versus depth-17 leaves), the orientation permutation table, and group-B/reference morph weighting.
- Decode and verify the 256-entry lightmap palette and lightmap UV placement against retail captures; confirm whether `.olm` object lightmaps affect static terrain or only objects.
- Verify the terrain material, modifier, heightmap and sky rules across all 14 `location0` levels and confirm whether other levels vary scale values, material counts or sky layers.
- Confirm per-task `Task_New` argument indices for static placement tasks and the exact `Door`/`EditRigidObj` yaw/model fields.
