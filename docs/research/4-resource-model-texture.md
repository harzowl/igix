# Research 4: Resource, model and texture formats for `location0/level1`

Question: which containers, models and textures must a Rust viewer decode to load the static world of `location0/level1`, and what are their exact layouts and edge cases?

Source tags used below:

- **corpus**: direct measurements across the retail `pc/` asset corpus (94 ILFF `.res`/`.fnt` files, 604 MEF models, 3 MTP packages, 14 terrain atlases, 7,411 LOOP payloads in archives plus standalone `.tex` files).
- **public-reader**: pinned public revision `harzowl/project_igi-decomp` @ `c5782c9` (`docs/recovery/analysis-notes.md` and `tools/readers/`).
- **reco**: companion C decompilation reconstruction notes for field semantics and engine lookup behavior; treated as supporting evidence, with confidence noted in the notes.
- **pending**: unpublished mission-slice work (not on the pinned public revision). These items are leading hypotheses unless a corpus or public-reader tag confirms them.

All multi-byte integers are little-endian unless stated otherwise. Offsets are relative to the containing structure.

## 1. Answer in brief

A viewer that shows the static world of `location0/level1` needs this decode chain:

1. **ILFF resource archives** (`.res`, root form `IRES`) to resolve `LOCAL:models/*.mef` and `LOCAL:textures/*.tex` payloads.
2. **MTP packages** (`level1.mtp`, `location0.mtp`) to map each model instance name to its ordered material texture list.
3. **MEF models** embedded in archive `BODY` chunks. Geometry is in inner ILFF containers with byte-reversed tags (`MESH`, `RD3D`, `VRTX`, `REND`); formats 0 and 3 cover rigid static objects, format 1 is skinned.
4. **LOOP v11 textures** for models and sky (`format 2`, `format 3`, `format 67`), and **LOOP v9 terrain atlas** blocks for terrain textures.
5. **Metadata inputs**: `mission.qvm` supplies level/common paths; `objects.qvm` supplies placed model names and the sky-layer texture path; standalone `terrain.tex`, `sky_layer1.tex`, `sky_layer2.tex`; optional `*.dat` text mirrors confirm the MTP mapping.

Model packages reference 393 textures for `level1.mtp` and 274 for `location0.mtp`; all resolve from `missions/location0/level1/textures/level1.res` or `missions/location0/common/textures/location0.res` **[corpus]**.

## 2. ILFF containers (`.res`, `.fnt`)

### 2.1 Root header

Measured across all 94 `.res`/`.fnt` files **[corpus]**, consistent with the public ILFF reader **[public-reader]** and the companion chunk-access reconstruction **[reco]**:

| Offset | Type | Meaning |
|---|---|---|
| `+0x00` | `char[4]` | Magic `ILFF`. |
| `+0x04` | `u32` | Root size in bytes; includes the 20-byte header. Equals file length in all 94 files. |
| `+0x08` | `u32` | Alignment, a power of two. `4` in 93 files; `32` in `common/textures/common.res`. |
| `+0x0c` | `u32` | Reserved, `0` in all files. |
| `+0x10` | `char[4]` | Form type: `IRES` (all 92 `.res`) or `FONT` (2 `.fnt`). |

The first child chunk begins at `align_up(0x14, root_alignment)`: `0x14` when alignment is 4 and `0x20` when alignment is 32. In the alignment-32 archive the gap `+0x14..+0x1f` is twelve zero bytes; the public reader skips zero extension dwords and preserves them in its segment map **[public-reader]**.

### 2.2 Chunk header and payload alignment

| Offset | Type | Meaning |
|---|---|---|
| `+0x00` | `char[4]` | Tag stored as plain ASCII (`NAME`, `BODY`, `CSTR`, `PATH`, `FNTH`, `ANMF`, `TRAN`, `TEXH`). |
| `+0x04` | `u32` | Payload size in bytes. |
| `+0x08` | `u32` | Chunk alignment; `4` for all 45,459 chunks measured **[corpus]**. Called marker/alignment in public notes; reconstructed accessors validate it as a power of two **[reco]**. |
| `+0x0c` | `u32` | Next-sibling offset relative to this chunk's start; `0` terminates the chain. |
| payload | bytes | Starts at `container_base + align_up(chunk_relative_offset + 0x10, chunk_alignment)`. |

`next_offset` points to the next chunk start and includes 0-3 padding bytes after the payload to reach a 4-byte boundary; padding is not part of payload size **[corpus]**. Payload bytes and unknown chunks must be preserved byte-for-byte **[public-reader]**.

### 2.3 Resource archive structure and corpus inventory

- Resource archives store repeated `NAME` then value-chunk pairs. Value tags observed corpus-wide: `BODY` (39,848), `CSTR` (5,582), `PATH` (19) **[corpus]**.
- `NAME` payload is a NUL-terminated logical path; trailing NULs are discarded. Names often carry a device prefix such as `LOCAL:`; mission archives use full `LOCAL:models/<stem>.mef` and `LOCAL:textures/<stem>.tex` names **[corpus]**.
- `BODY` carries binary payload directly; `CSTR` carries inline text (localization); `PATH` carries a semicolon-separated path list (sound/language bundle enumeration) **[corpus]**, **[reco]**.
- Mission archives contain only `NAME`/`BODY` pairs and no duplicate logical names internally **[corpus]**.
- Corpus-wide, `.fnt` roots use flat chunks `FNTH` (0x18 bytes), `ANMF` (0x1810), `TRAN` (0x200), `TEXH` (0x18), and `BODY` (0x20000 or 0x10000 bytes of font data). Embedded `.fnt` resources inside `computer.res`/`menusystem.res` are `BODY` payloads whose bytes start with a nested `ILFF`/`FONT` container **[corpus]**. Font decoding is not required for the static world.
- Corpus inventory: 92 `.res` (91 root alignment 4, 1 root alignment 32) and 2 `.fnt`; root size equals file size in every file; every chunk is 4-byte aligned **[corpus]**.

Mission-relevant archive inventory **[corpus]**:

| Archive | Bytes | Logical entries | Payload kind |
|---|---:|---:|---|
| `missions/location0/level1/models/level1.res` | 5,029,944 | 415 | 415 MEF (`ILFF`, form bytes `OCEM`) |
| `missions/location0/level1/textures/level1.res` | 6,662,688 | 393 | 393 LOOP v11 |
| `missions/location0/common/models/location0.res` | 2,923,620 | 189 | 189 MEF |
| `missions/location0/common/textures/location0.res` | 3,728,032 | 274 | 274 LOOP v11 |
| `missions/location0/level1/lightmaps/lightmaps.res` | 1,668,412 | 1,308 | `.olm` payloads starting with float `0.12` (`8fc2f53d`); optional for base albedo |
| `common/textures/common.res` | 2,343,616 | 243 | LOOP v11 (root alignment 32) |
| `common/textures/textures.res` | 237,660 | 14 | LOOP v11 |
| `common/sprites/sprites.res` | 469,112 | 16 | LOOP v9/v7 sprite containers |
| `common/sounds/sounds.res` | 15,081,765 | 334 | 333 ILSF sound payloads + 1 PATH list |
| `computer/computer.res` | 437,164 | 52 | 49 LOOP + 3 nested ILFF/FONT |
| `menusystem/menusystem.res` | 1,919,527 | 31 | 27 LOOP + 3 ILFF + 1 PATH |

Other `.res` files are localization/language archives (NAME/CSTR plus one PATH list), menu/screen archives, and mission level archives. Duplicate logical names occur inside 13 language/menu archives and across 2,760 names corpus-wide, mostly localization variants **[corpus]**.

### 2.4 Mount and lookup semantics

- **Static-world mount set**: mount `level1/models.res` and `level1/textures.res` (required), then `common/models/location0.res` and `common/textures/location0.res`; `lightmaps.res` is optional for base world rendering. Standalone assets (`level1.mtp`, `location0.mtp`, `terrain.tex`, sky layer `.tex`) are loaded directly from the filesystem because they are not archive members **[corpus]**, **[pending]**.
- **Duplicate names across mission archives**: 9 model logical names (`300_03_1..4`, `300_04_1..4`, `485_01_1`) exist in both model archives with **different bytes**; 39 texture names exist in both texture archives with **identical bytes** **[corpus]**. Resolution order therefore matters for those 9 models.
- **Precedence is an open discrepancy**: unpublished mission-slice notes use first-mount-wins (level1 mounted first, so level1 copies win and match the level1 MTP package ownership) **[pending]**. Companion engine reconstruction describes a registry searched newest-record-first after alias resolution and case normalization **[reco]**. Until confirmed against the retail runtime, treat duplicate-model precedence as pending and prefer level1 for those 9 names.
- **Path lookup**: companion reconstruction normalizes paths to upper case with `/` separators, resolves alias segments (such as `LOCAL:`) before lookup, and falls back to device/filesystem reads when no registered resource matches **[reco]**. The pinned public reader validates exact archive lookup without normalization **[public-reader]**. Names with uppercase suffix variants (for example `_SCALE7`) appear in the corpus, so a robust loader should normalize or match case-insensitively.
- **Nested forms**: companion reconstruction supports `NAME` followed by nested `ILFF`/`IRES`, `CSTR`, `PATH`, plus an optional following `DBUG` form with a `CSTR` alternate name. None of those nested forms were observed in this corpus's top-level archive chunks; only `BODY`, `CSTR`, and `PATH` occur as values **[corpus]**. Treat nested-form and `DBUG` support as unverified pending behavior.

## 3. MTP model packages

### 3.1 Container

`level1.mtp`, `location0.mtp`, and `common.mtp` are big-endian FORM/IFF containers **[corpus]**, matching public FORM parsing (8-byte chunk headers, chunk sizes big-endian, odd payloads padded to even) **[public-reader]**.

- Root: `FORM`, `u32 BE size`, form type `MTP ` (four bytes including space). `8 + size` equals file length in the observed mission packages.
- Chunks used in mission packages: `BANM`, `SNDS`, `SVOL`, `MODS`, `VNAM`, `INST`, `TEXF`, `PALF`, `GTT ` in that order; `common.mtp` omits `SVOL`.
- Payload integer fields below are little-endian despite the big-endian chunk framing **[corpus]** (also noted as possible for MTP payloads in public analysis notes **[public-reader]**).

### 3.2 Chunk layouts

- **`MODS`**: `u32 count`, then `count` NUL-terminated model stem names. `level1.mtp` has 415 names matching the 415 resources in `level1.res`; `location0.mtp` has 189 matching its archive **[corpus]**.
- **`VNAM`**: `u32 count`, then `count × u32` table entries, then `count` NUL-terminated model instance names in the same order as `MODS`. Names in the observed packages match `MODS` names in order. Payloads are NUL-padded; scanning until payload end produces spurious empty strings, so read exactly `count` names **[corpus]**.
  - The `u32` table entries equal cumulative `(4 + 4 * textureCount)` offsets across `INST` records (verified for all three package files). The table is not needed to parse `INST` sequentially and its semantic purpose is unresolved **[corpus]**; mark as open gap.
- **`INST`**: for each model in `VNAM` order: `u32 modelIndex`, `u32 textureCount`, then `textureCount × u32 materialTableIndex`. Records consume the entire chunk. In mission packages `modelIndex` equals the record index; the companion engine reconstruction resolves indices at or above `0x2000` against the first-loaded/shared package, but no such indices occur in `level1.mtp`, `location0.mtp`, or `common.mtp` **[corpus]**, **[reco]**.
- **`TEXF`**: `u32 count`, then `count` NUL-terminated texture names (no extension), zero-padded. `level1.mtp`: 393 names; `location0.mtp`: 274; `common.mtp`: 243. Read exactly `count` names to avoid trailing-empty entries **[corpus]**.
- **`GTT `**: `u32 count`, then `count` pairs `(i32 textureIndex, i32 paletteIndex)`. In all three package files `count == TEXF count`, `textureIndex == pair index` (identity), and `paletteIndex == -1` for every pair **[corpus]**. Companion reconstruction confirms this is the material index table resolving texture and palette entries **[reco]**.
- **`PALF`**: `u32 count`; zero in all mission/common packages **[corpus]**. Palette files are not needed for these packages.
- **`BANM`**: `u32 count`, then NUL-terminated animation names. `location0.mtp` lists six names (`000`, `001`, `002`, `003`, `005`, `006`) matching files under `common/anims/`; `level1.mtp` has count 0 **[corpus]**. Needed only for skinned/animation support, not rigid static geometry.
- **`SVOL`** / **`SNDS`**: `u32 count` (zero in mission packages, except `SVOL` absent from `common.mtp`) **[corpus]**.

### 3.3 Model-to-texture mapping and corpus verification

For model instance record `i` in `INST`, each material table index `t` selects `GTT[t].textureIndex`, which indexes `TEXF` to produce the model's ordered material texture names. `REND` sections later reference slots in that ordered list.

Corpus proof: `level1.dat`, `location0.dat`, and `common.dat` are machine-generated text dumps of the same mapping. Parsing the MTP derivation (MODS/VNAM/INST/GTT/TEXF) produced an exact match against the corresponding `.dat` text for all 415, 189, and 221 models **[corpus]**. The `.dat` files are convenient verification artifacts and are not required if MTP is parsed.

Level1 texture coverage **[corpus]**:

- `level1.mtp` references every one of the 393 `TEXF` names; all 393 resolve from `level1.res` (all 393 appear there) and 39 also exist in `location0.res`.
- `location0.mtp` references all 274 names and all resolve from `location0.res`.
- Level1 and location0 VNAM sets overlap on 9 model names (plus zero-padding sentinel strings); the ownership of those 9 models follows the duplicate-resolution gap in §2.4.
- Every `REND` texture slot in all 604 mission models is either `0xffff` (4 sections total) or in range of the model's MTP material list; no out-of-range references were found **[corpus]**.

## 4. MEF model geometry

### 4.1 Container and tags

Each model resource payload in a mission `.res` archive is itself an ILFF container **[corpus]**:

- Magic `ILFF`, root size equal to the `BODY` payload length, root alignment `4`, reserved `0`.
- Root form bytes are `OCEM` (the byte-reverse of `MECO`); form value is not needed for decoding.
- Chunk headers have the same 16-byte ILFF framing and alignment as outer archives, but **chunk tags are stored byte-reversed** relative to their logical ASCII names: for example stored bytes `HSEM` decode to logical `MESH`. Unpublished mission-slice notes describe this convention **[pending]**; direct corpus inspection confirms it for all 604 models **[corpus]**.
- Root form fields at `+0x10` and chunk tags must be reversed to obtain logical names; chunk sizes, alignment, and next offsets remain little-endian ILFF fields.
- All 604 models have `MESH`, `ATTA`, `MVTX`, `PORT`, `PTVX`, `PTFC`, `RD3D`, `REND`, `VRTX` **[corpus]**. Optional chunks observed: `CVTX`/`CFCE`/`CMAT`/`CSPH` (508 models), `LTMP` (355), `CMSH` (254), `NAXT` (1). A geometry-only viewer can skip all except `MESH`, `RD3D`, `VRTX`, `REND`, preserving unknowns.

### 4.2 `MESH` chunk

Every measured `MESH` payload is exactly 156 bytes (`0x9c`) **[corpus]**. Verified fields:

| Offset | Type | Meaning |
|---|---|---|
| `+0x00` | `f32` | Version; observed bit pattern `0x3dcccccd` (0.1f) in all 604 models. Reconstruction validates this value **[reco]**. |
| `+0x20` | `u32` | Geometry format: `0`, `1`, or `3` observed. |
| `+0x60` | `u32` | Triangle count = total `REND` index count / 3 (verified all 604). |
| `+0x64` | `u32` | Total `VRTX` record count (verified all 604). |
| `+0x68` | `u32` | Sum of byte sizes `VRTX + REND + RD3D` (verified all 604). |
| `+0x6c..+0x74` | `u32[3]` | Second geometry trio (likely collision/alternate mesh counts; nonzero on a subset, verified relation not decoded). |
| `+0x88..+0x98` | `u32[5]` | Zero placeholder slots in file payloads; not needed by a static loader. |

Other `MESH` fields (bytes `+0x04..+0x2f`, `+0x30..+0x5f`, `+0x78..+0x87`, `+0x7c..+0x84`) are not required for indexed rendering and remain undecoded; `+0x78` is an `f32` scale/radius-like value and `+0x30..+0x5c` contains three repeated four-float groups. Preserve raw bytes; do not infer semantics from names.

Corpus format distribution **[corpus]**:

| Format | `level1.res` | `location0.res` | Total |
|---|---:|---:|---:|
| 3 | 344 | 11 | 355 |
| 0 | 46 | 177 | 223 |
| 1 | 25 | 1 | 26 |

Unknown formats must be rejected or skipped safely. `objects.qvm`'s string table matches 85 model names from the two archives: 68 format 3, 12 format 0, and 5 format 1 (`000_01_1`, `001_01_1`, `003_01_1`, `015_01_1`, `019_01_1`) **[corpus]**. The rigid static world therefore requires formats 0 and 3; format 1 is present for human/skinned models.

### 4.3 `RD3D` counts

`RD3D` is 48 bytes for format 0 and 56 bytes for formats 1 and 3. Field positions verified across all 604 models **[corpus]**:

| Field | Format 0 | Format 1 | Format 3 |
|---|---|---|---|
| `+0x00` | `4` | `4` | `4` |
| `+0x04` | triangle count | triangle count | `1` on non-empty models, `0` on 4 empty models |
| `+0x08` | `REND` section count | `REND` section count | triangle count |
| `+0x0c` | vertex count | attachment vertex count | `REND` section count |
| `+0x10` | — | base vertex count | vertex count |
| `+0x14` | — | total vertex count (`base + attachments`) | `0` |

All count relationships (`triangles == sum(indexCount)/3`, section counts, vertex totals) matched every model with nonzero geometry **[corpus]**.

### 4.4 `VRTX` vertices

| Format | Stride | Record layout |
|---|---:|---|
| 0 | 32 bytes | `+0x00 f32 pos[3]`, `+0x0c f32 normal[3]`, `+0x18 f32 uv[2]`. |
| 3 | 40 bytes | Same 32 bytes as format 0, then `+0x20 f32[2]` extra values. |
| 1 | 40 bytes | Same first 32 bytes, then `+0x20 f32 weight`, `+0x24 u16 outputIndex`, `+0x26 u16 boneIndex`. |

- Normals are unit length in every sampled record; no anomalous normals were found across 604 models **[corpus]**.
- Format 3's trailing two floats lie in `[0.0019, 0.9981]` over all 46,945 records and look like a second UV/lightmap pair, but their meaning is not proven; a texture-mapping viewer can use `+0x18` UV and ignore/preserve the extra 8 bytes **[corpus]**, **[pending]**.
- Format 1 (`VRTX` size divisible by 40): records `0..baseVertexCount-1` are base vertices; records `base..total-1` are attachment records whose `outputIndex` is always `< baseVertexCount` and whose `boneIndex` reaches 48 in the measured corpus **[corpus]**. Base + attachments equals total in all 26 models.
- Reconstruction's skinned path transforms base vertices by bone matrices, scales by `weight`, then adds attachment positions scaled by their weight into `outputIndex` **[reco]**. A bind-pose static viewer needs skeleton data (below); otherwise loading only base vertices and ignoring attachments gives an approximation, not exact bind pose.

### 4.5 `REND` submeshes

`REND` is a packed list of sections. Header size is `0x1c` for formats 0/1 and `0x20` for format 3; triangle indices begin immediately after the header. Layout verified on 3,071 sections across 596 non-empty models **[corpus]**:

| Offset | Format 0/1 | Format 3 |
|---|---|---|
| `+0x00` | `f32[3]` opaque (section geometry/bounds-like) | `f32[3]` opaque |
| `+0x0c` | `u16` indexCount | `u16` indexCount |
| `+0x0e` | `u16` next (`2*indexCount`; `0xffff` on last section) | same |
| `+0x10` | `u16` textureSlot | `u16` textureSlot |
| `+0x12` | `u16` vertexBase | `u16` always `0` |
| `+0x14` | `u16` vertexCount | `u16` vertexBase |
| `+0x16` | opaque flag (mostly 0, occasionally 1) | `u16` vertexCount |
| `+0x18..` | opaque words (e.g. `16128`, `26112`) | opaque words |

- Step to the next section by `header_size + next` when `next != 0xffff`. Every non-last section had `next == 2 * indexCount`; every last section had `next == 0xffff` and no trailing bytes **[corpus]**.
- Indices are `u16` triangle lists (three per triangle) local to `vertexBase`. Every section's vertex span is cumulative and contiguous: section vertex counts tile exactly `0..vertexCount` (or `0..baseVertexCount` for format 1) across all 604 models, and every rebased index stays in bounds **[corpus]**.
- `textureSlot` indexes the model's MTP material list. `0xffff` means the section is untextured; 4 such sections exist in the corpus, and all other slots are in range **[corpus]**.
- The three leading floats and the remaining opaque header words are not decoded; viewers should preserve/ignore them. The pending mission loader uses `indexCount`, `next`, `textureSlot`, `vertexBase`, and `vertexCount` at the offsets above and treats `0xffff` next as the terminator **[pending]**; corpus measurements confirm those offset meanings.

### 4.6 Empty models

Ten mission models are valid with zero vertices and an empty `REND` chunk: four format-3 models (`610_03_1`, `610_04_1`, `700_08_1`, `700_19_1`) and six format-0 models (`605_08_1`, `605_09_1`, `colbox2`, `colbox3`, `colbox4`, `colbox66`) **[corpus]**. Their `MESH` counts and `RD3D` counts are zero. A loader must accept these without failing the scene.

### 4.7 Skeleton data for format 1 (interface only)

Format 1 models reference bone indices from `.iff` files under `common/anims/` (map keyed by model prefix in pending notes: model `000_01_1` -> `000.iff`, with fallback files reported) **[pending]**.

Observed `.iff` structure (`common/anims/000.iff`, 1,512,568 bytes; six files present: `000`, `001`, `002`, `003`, `005`, `006`) **[corpus]**, **[public-reader]**:

- Big-endian FORM container: `FORM BOBJ` root containing `FORM BOBH` (`BOSH`, `PLST`, `TLST`), followed by a sibling `FORM BOAL` containing `BOAN` animation forms (`BOAH`, `BOTH`, `BOTD`, `BORH`, `BORD`, `BOEH`, `BOED`).
- The `BOAL` form's declared size overruns the available bytes (by 6,588 bytes in `000.iff`); the public IFF reader documents this overrun and clamps losslessly **[public-reader]**. A loader should clamp nested forms to available file bytes.
- `PLST`: `i32 parent[]` (one per bone), root parent `-1`.
- `TLST`: one `f32[3]` local offset per bone, in the same bone order.
- `000.iff` has 33 bones; other files differ. Format 1 models in the mission corpus reference up to 48 bones.

Bind-pose rotations, the exact skeleton-to-model prefix mapping, and ground/foot offset are **pending/unverified** (unpublished mission-slice notes report identity bind rotations and a foot offset derived from the lowest bone; not independently confirmed here). For a rigid static-world viewer, format 1 can be deferred; if rendered, load `PLST`/`TLST` and apply the pending bind-pose convention only after verification.

## 5. LOOP textures

### 5.1 Version 11 header and payload (models, sky, most textures)

Measured across 7,199 archive payloads plus 2 standalone sky layers **[corpus]**; header interpretations refine the pinned public reader's provisional fields **[public-reader]**:

| Offset | Type | Meaning |
|---|---|---|
| `+0x00` | `char[4]` | `LOOP`. |
| `+0x04` | `u32` | Version `11`. |
| `+0x08` | `u32` | Format: `2` (6,767), `67` (428), `3` (4); sky_layer1 uses `3`. |
| `+0x0c` | `u32` | `0` in all observed v11 files. |
| `+0x10` | `u32` | `0` in all observed v11 files. |
| `+0x14` | `u16` | Flags/options; `5` normally (7,190), `6`/`7`/`8` on 9 `_scale6/7/8` textures. Meaning pending. |
| `+0x16` | `u16` | Width (power of two; observed 8..256). |
| `+0x18` | `u16` | Height (power of two; observed 8..256). |
| `+0x1a` | `u16` | Width duplicate (matches `+0x16` in every observed file). |
| `+0x1c` | `u16` | Height duplicate (matches `+0x18` in every observed file). |
| `+0x1e` | `u16` | Bytes per texel: `2` for format 2, `4` for formats 3/67. |
| `+0x20` | bytes | Top-level pixels, `width * height * bytes_per_texel` bytes. |

Decoding and trailing data:

- **Format 2**: 16-bit little-endian RGB555. Channel formulas used by reconstructed loaders: `r = ((v >> 10) & 31)`, `g = ((v >> 5) & 31)`, `b = v & 31`, each scaled to 8-bit **[reco]**. Bit 15 is set in about 95% of sampled pixels (100% of `sky_layer2.tex`) and is ignored by current loaders; its alpha/opaque meaning is unverified **[corpus]**, **[pending]**. No trailing bytes after `w*h*2` in any observed format-2 texture.
- **Format 3**: 4 bytes per texel in memory order `B, G, R, A` (little-endian `0xAARRGGBB`). All 4 observed archive textures are named `*_argb8888.tex`; the standalone `sky_layer1.tex` is 64x64 format 3 (16,384 pixel bytes, no trailing data). Alpha is meaningful for sky/alpha textures; current reconstruction applies binary alpha test/blending **[pending]** (confirmed only that the byte order and file length match **[corpus]**).
- **Format 67**: 4 bytes per texel in the same `B,G,R,A` order, followed by a **mipmap chain of 4-byte levels**. The extra byte count is the sum over successive halves while **both** dimensions exceed 1 (`w>1 && h>1`), using `max(1, w>>1) * max(1, h>>1) * 4` per level. This matched all 428 format-67 textures exactly, including rectangular sizes (16x64 has 1,360 extra bytes, not 1,372) **[corpus]**. The chain stops when the smaller dimension reaches 1; no 1xN or 1x1 tail is stored.
- Formats `1` (1 byte/texel) and `4`/`5` (4-byte/RGB565 variants) appear in reconstructed loaders **[reco]** but are absent from the corpus; treat them as unverified/unsupported for this mission.
- All observed v11 dimensions are powers of two and at most 256x256. No palette is present in v11 files.

Mission texture usage:

- `level1.res`: 393 textures (365 format 2, 28 format 67), sizes from 160 bytes (8x8) to 131,104 bytes (256x256 format 2) **[corpus]**.
- `location0.res`: 274 textures (all v11; format 2 and format 67) **[corpus]**.
- Common archives and other levels contain the remaining v11 formats 2/67/3; format 67 is the only texture format with embedded mips.

### 5.2 Version 2 standalone textures (flares/shadows)

Ten standalone files `common/textures/flare00..07.tex` and `shadow00..01.tex` are 8,216 bytes each **[corpus]**; the pinned public reader parses the generic 24-byte header **[public-reader]**:

- `+0x00 LOOP`, `+0x04 u32 version = 2`.
- Header fields: `+0x08 u16 0`, `+0x10 u16 128`, `+0x12 u16 64`, `+0x14 u16 64`, `+0x16 u16 2`.
- Pixels start at `+0x18`: 8,192 bytes = 64x64 RGB555 (same decode formulas as format 2; values include `0xffff`, `0x8000`, and colored pixels). These are optional effect/shadow textures, not needed for base static geometry. The exact semantic order of the `+0x10/+0x12/+0x14` fields (pitch vs width vs height) is ambiguous because only 64x64 files exist; preserve as measured **[corpus]**.

### 5.3 Version 9 terrain atlas (interface to the terrain ticket)

All 14 level `terrain/terrain.tex` files are standalone LOOP v9 containers; `level1/terrain/terrain.tex` is 590,764 bytes and shared with levels 1-6, 9, 10, 13, 14; levels 7, 8, 11, 12 use 12 blocks (393,868 bytes) **[corpus]**. Layout measured and invariant across all 14 files (the pinned public reader currently records the v9 payload region as opaque and exposes the trailer **[public-reader]**):

Header `0x34` bytes:

| Offset | Type | Value / meaning |
|---|---|---|
| `+0x00` | `char[4]` | `LOOP` |
| `+0x04` | `u32` | Version `9` |
| `+0x08`, `+0x0c` | `u32` | `0` |
| `+0x10` | `u32` | `0x00050000` in all 14 terrain files (semantics pending) |
| `+0x14`, `+0x18` | `u32` | `0` |
| `+0x1c` | `u32` | Trailer offset; equals `0x34 + blockCount*0x20 + blockCount*0x8000` |
| `+0x20` | `u32` | Block count (`18` for level1, `12` for 12-block levels) |
| `+0x24` | `u32` | `0` |
| `+0x28` | `u32` | `128` (global/default width; matches blocks) |
| `+0x2c` | `u32` | `128` (global/default height; matches blocks) |
| `+0x30` | `u32` | `2` (global/default format; matches blocks) |

Block records start at `+0x34`, stride `0x20`, count from `+0x20`:

| Record offset | Type | Meaning |
|---|---|---|
| `+0x00` | `u32` | Pixel data offset; first block is `0x34 + blockCount*0x20`, subsequent blocks increase by `0x8000` |
| `+0x04` | `u32` | Format `2` (RGB555) in all terrain blocks |
| `+0x08` | `u16` | `256` (128 * 2; pitch/row stride in bytes; semantics pending) |
| `+0x0a` | `u16` | Width `128` |
| `+0x0c` | `u16` | Height `128` |
| `+0x0e..+0x1f` | bytes | Zero in all 14 terrain files |

- Pixel payload per block: `128*128*2 = 0x8000` bytes of RGB555, decoded with the format-2 formula.
- Embedded trailer begins at `+0x1c`: `LOOP` magic, version `6`; 312 bytes in `level1/terrain/terrain.tex`. Its internal structure is not decoded and the terrain albedo loader does not need it; preserve it.
- Sprite/texture collections in `common/sprites/sprites.res` also use LOOP v9/v7 containers with similar 0x20-byte block records, but their usage is UI/sprite-specific and not required for the static world; v7 is not decoded by the pinned reader **[public-reader]**, **[corpus]**.
- LOOP v3 palettes are not present in the mission packages and need no loader path here.

## 6. Metadata required to resolve the mission

| Input | Role for static-world loading | Evidence |
|---|---|---|
| `missions/location0/level1/mission.qvm` | QVM string table supplies `missions/location0/level1` and `missions/location0/common` paths plus mission name/description keys. | Corpus string table **[corpus]**; QVM parsing is a separate ticket. |
| `missions/location0/level1/level1.mtp`, `missions/location0/common/location0.mtp` | Model name -> ordered texture list; also BANM animation names. | Corpus parsing; exact match with `.dat` dumps **[corpus]**. |
| `missions/location0/level1/objects.qvm` | Task graph supplying placed model names and FlatSky/FlatSkyLayer configuration; string table references `missions/location0/common/textures/sky_layer1.tex` and 85 known model names (68 fmt3, 12 fmt0, 5 fmt1). | Corpus string-table inspection **[corpus]**; task/placement extraction is a separate ticket. |
| `missions/location0/level1/level1.dat`, `common/location0.dat` | Machine-generated text mirror of the MTP model->texture mapping; optional verification, not needed at runtime. | Exact match for all 415/189 models **[corpus]**. |
| `missions/location0/level1/terrain/terrain.tex` | LOOP v9 atlas, 18 RGB555 128x128 blocks for level1. | Measured layout **[corpus]**. |
| `missions/location0/common/textures/sky_layer1.tex`, `sky_layer2.tex` | Sky cloud/alpha layers: v11 format 3 64x64 (16,384 bytes) and v11 format 2 64x64 (8,192 bytes). | Measured **[corpus]**; only `sky_layer1.tex` path appears in the `objects.qvm` string table, so how layer 2 is named is pending. |
| `common/anims/*.iff` | PLST/TLST skeleton bind offsets for format-1 models. | Corpus structure **[corpus]**; bind-pose convention pending **[pending]**. |
| `missions/location0/level1/terrain/terrain.{ctr,cmd,qvm,bit,hmp,lmp}` | Terrain geometry/materials controlled by other tickets; only the `terrain.tex` interface is covered here. | Corpus inventory **[corpus]**. |
| `missions/location0/level1/lightmaps/lightmaps.res` | 1,308 `.olm` lightmap payloads; optional for unlit/static albedo. | Corpus inventory **[corpus]**. |

## 7. Recommended Rust loader order

1. Parse `.res` ILFF roots using alignment-aware container/chunk offsets; build a lookup map keyed by normalized logical name and keep payloads as slices (or copy bytes).
2. Mount `level1.models.res`, `level1.textures.res`, then `location0.models.res`, `location0.textures.res` (plus optional lightmaps). Record duplicate-name decisions explicitly; see the precedence gap in §2.4.
3. Parse `level1.mtp` then `location0.mtp` as big-endian FORM containers; decode `MODS`, `VNAM`, `INST`, `TEXF`, `GTT `; build `modelName -> [textureName]`. Prefer level1 entries for the 9 overlapping model names (pending verification).
4. Parse `mission.qvm` for paths and `objects.qvm` for placements/model names/sky tasks; load each referenced MEF from the model map.
5. Parse MEF: reverse chunk tags; read `MESH` version/format, `RD3D` counts, `VRTX` records, `REND` sections; skip unknown/optional chunks. Map each section `textureSlot` to the model's ordered texture list; `0xffff` renders untextured.
6. Resolve each texture name as `LOCAL:textures/<name>.tex` in mounted texture archives; parse LOOP v11 using format 2/3/67 rules and trailing mip chain for 67. Load `sky_layer1.tex` and `sky_layer2.tex` directly from filesystem fallback.
7. Parse `terrain.tex` LOOP v9 blocks for the 18 terrain textures; feed terrain geometry/material indices from the terrain ticket.
8. For format-1 models, load `common/anims/<prefix>.iff` PLST/TLST if bind-pose rendering is in scope; otherwise treat format 1 as unsupported until skeleton binding is verified.

## 8. Supported versus unsupported cases

**Supported and corpus-validated**

- ILFF roots `IRES`/`FONT` with alignments 4 and 32, 16-byte chunk headers, 4-byte payload alignment, zero padding, `NAME`/`BODY`/`CSTR`/`PATH`, all 94 files parse cleanly.
- FORM/`MTP ` big-endian packages with even padding; mission packages decode `MODS`, `VNAM`, `INST`, `TEXF`, `GTT `, `PALF`, `BANM`, `SNDS`, `SVOL`.
- MEF nested ILFF with reversed tags; formats 0, 1, 3; 604/604 models decode count and section invariants; zero-vertex models accepted.
- LOOP v11 formats 2, 3, 67 including format-67 rectangular mip chains; LOOP v9 terrain atlas block layout; v2 standalone RGB555 textures.
- `.iff` FORM/BOBJ/BOAL parsing with overrun clamping for skeleton `PLST`/`TLST`.

**Unsupported or not needed for static world**

- MEF formats other than 0/1/3; MEF optional chunks `ATTA`, `MVTX`, `PORT`, `PTVX`, `PTFC`, `LTMP`, `CVTX`, `CFCE`, `CMAT`, `CSPH`, `CMSH`, `NAXT` are preserved but not decoded.
- MESH opaque header fields and REND leading `f32[3]`/opaque words; `RD3D` odd extra fields (format 3 `+0x04` non-empty flag value 1 is observed but unexplained; 4 empty models use 0).
- LOOP v11 formats 1/4/5 (unobserved), LOOP v7/v9 sprite collections, LOOP v3 palettes, embedded LOOP v6 terrain trailer internals.
- MTP `PALF`/palette paths (empty/count 0 in mission packages), `SNDS` sound package lists, `SVOL` package variants; `VNAM` u32 table semantics unknown.
- `.olm` lightmap payloads, fonts, localization archives, animated pose tracks (format 1 bind/animation semantics pending).

**Edge cases to code defensively**

- Root alignment 32 with 12 zero bytes before first chunk; chunk padding bytes between payload end and `next_offset`.
- Trailing zero padding in `VNAM`/`TEXF`; parse exact counts to avoid empty sentinel names.
- MEF chunk tags byte-reversed; MTP chunk sizes big-endian; LOOP/MEF numeric fields little-endian.
- Format-67 mip chain stops when the smaller dimension reaches 1 (do not generate 1xN tail); top-level pixels always start at `+0x20` for v11 and `+0x18` for v2.
- `REND` last section uses `next = 0xffff` sentinel rather than a byte length; per-section indices are local and must be rebased by `vertexBase` (fmt0/1 `+0x12`, fmt3 `+0x14`).
- Zero-vertex models and sections with `textureSlot = 0xffff`.
- Duplicate logical names across model/texture archives; 9 model duplicates have differing bytes, 39 texture duplicates are identical.

## 9. Open gaps and pending leads

1. **Duplicate-name precedence**: pending mission-slice notes use first-mount-wins; reconstructed engine registry searches newest-record-first. Confirm against retail behavior or corpus-byte comparison before fixing precedence for the 9 duplicate models.
2. **MTP `VNAM` table**: equals cumulative `(4 + 4*count)` offsets in all observed packages but is unused by the derived mapping; confirm its original purpose.
3. **MEF opaque fields**: MESH offsets `+0x30..+0x5c`, `+0x78..+0x84`, `+0x6c..+0x74`; REND leading `f32[3]` and trailing opaque words; format-3 trailing `f32[2]` (likely second/lightmap UV); format-3 `RD3D+0x04` meaning.
4. **Format-1 bind pose**: PLST/TLST hierarchy is confirmed, but bind rotations, foot offset, attachment weighting accumulation, and model-prefix-to-`.iff` mapping are pending unpublished findings; animation tracks (`BOAN`/`BOTD`/`BORD`) are not decoded.
5. **LOOP v11 flags/options** (`5` vs `6/7/8` scale-suffixed textures), alpha meaning of RGB555 bit 15, mip ordering/usage in format 67, and behavior of unobserved formats 1/4/5.
6. **LOOP v9 field semantics**: header `+0x10`, `+0x28..+0x30`, record `+0x08` pitch, and embedded LOOP v6 trailer layout; whether trailer carries lightmap/palette data needed by any non-albedo path.
7. **Sky metadata**: `objects.qvm` string table exposes only `sky_layer1.tex`; confirm how `sky_layer2.tex` and FlatSky/FlatSkyLayer UV/scroll/opacity parameters are bound (sky/terrain ticket).
8. **Coordinates/units**: raw vertex coordinates are stored as `f32` with integer-like magnitudes; the raw-to-engine scale and axis convention (`(x, z, -y)` and 1/4096 m) appear in unpublished mission-slice notes only and are unverified here.

Unpublished mission-slice notes also propose engine behavior (first/wins mounting, format-1 skinning, v11 field interpretation) that was checked against the corpus where possible; all remaining unverified parts are labeled pending above and should not be treated as fixed facts until the notes or equivalent implementation evidence are merged into the pinned public reference.
