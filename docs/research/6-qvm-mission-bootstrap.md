# QVM v8 mission bootstrap and script boundary

Ticket: #6, "Research QVM v8 mission bootstrap and script boundary".

## Answer

Build a small Rust QVM v8 parser plus a bootstrap-only interpreter and a recording
script host. Run `mission.qvm`, `objects.qvm`, `terrain.qvm` (and later `sounds.qvm`)
through it, capture the native calls as typed values, then decode the mission
definition and static scene with a schema-driven extractor outside the VM.

This is the smallest faithful path for the viewer:

- The VM executes only the flat bootstrap scripts with constant argument blocks.
  It does not create engine tasks, register task types, invoke lifecycle callbacks
  or model gameplay.
- The host implements five recording callbacks for the first slice:
  `DefineMission`, `Task_DeclareParameters`, `Task_New`, `CreateTerrainTileMap`
  and `CreateTerrainMaterial`.
- A static extractor turns recorded calls into mission metadata, static object
  placements, terrain material/tile data, modifiers, heightmaps and sky tasks.
- Native task construction, full VM control flow, task relationships, audio,
  input profiles, AI graphs and mission logic wait for gameplay.

A pure static scanner is smaller only as a throwaway probe. It duplicates
bytecode and argument decoding and hides drift when a script changes shape. The
minimal VM is roughly the same size and is already validated by the public QVM
reader and VM, so it is the better boundary.

## Evidence and confidence

- `[public-reader]`: the pinned public recovery revision
  `harzowl/project_igi-decomp@c5782c9` documents the QVM v8 header and opcode
  table in `docs/recovery/analysis-notes.md`, parses and disassembles all 997
  `.qvm` files with `tools/readers/qvm.py`, and ships a stack VM with native
  binding in `src/io/qvm.cpp`.
- `[corpus]`: script measurements taken from the read-only retail PC corpus with
  the public QVM reader. Counts and structural facts only, no asset payloads.
- `[recon]`: C decompilation reconstruction modules for script callbacks and
  task parameter semantics (`src/script/level_script.c`, `src/gameplay/mission.c`,
  `src/gameplay/reconstructed_callbacks_3.c`, `src/system/parameter_types.c`,
  `src/physics/reconstructed_callbacks_2.c`, `src/audio/sound_task_callbacks.c`,
  `src/render/render_task_types.c`). These are nonmatching reconstructions; names
  are inferred and some details remain medium confidence.
- `[pending]`: unpublished local mission-slice work and notes that are not on the
  pinned public main. They are leads only and are labelled as such below.

## QVM v8 container

- 60-byte little-endian header, then tables and code. Magic `LOOP`, version `8`,
  and header field 2 is `5` in all observed files; the loader requires version 8
  and field 2 greater than 4.
- Header fields 3-6 describe identifier table 1 (table offset, data offset,
  table byte length, data byte length). Fields 7-10 describe string table 2 in
  the same form. Fields 11-12 are code offset and size. Fields 13-14 are default
  stack/global words; they are zero in the observed corpus and the loader falls
  back to `0x800` and `0x100` words.
- Each table is a `u32` offset array into a NUL-terminated Latin-1 data block.
  Table 1 holds symbol/identifier names (commands, constants, enum names); table
  2 holds string literals.
- Code bytes end at file end in observed startup scripts (`code_offset + code_size
  == file_length`). There is no checksum, relocation table or trailer.
- Loader validation: magic, version, field 2, all section ranges inside the file,
  tables 4-byte aligned, each offset inside its data block, each string NUL
  terminated. The Rust parser should keep the same checks and reject instead of
  reading past a section boundary.

## Opcode inventory and VM behavior

The opcode space is bytes `0x00`-`0x2f` (48 names). The public opcode table is the
authority; the interpreter reads one opcode byte at PC and dispatches.

| Range | Opcodes | Viewer relevance |
|---|---|---|
| halt / stack | `00` BRK, `01` NOP, `12` POP | BRK ends a block and returns the top value; POP discards CALL results |
| constants | `02` PUSH, `03` PUSHB, `04` PUSHW, `05` PUSHF, `06` PUSHA | immediate int8/int16/int32, float32 and address-like value |
| literal/indexed names | `07` PUSHS, `0b` PUSHI, `08`-`0a` PUSHSI/B/W, `0c`-`0e` PUSHII/B/W | inline NUL name or table index; S = string literal, I = identifier/symbol |
| small constants | `0f` PUSH0, `10` PUSH1, `11` PUSHM | push `0`, `1`, `-1` |
| control flow | `13` RET, `14` BRA, `15` BF, `16` BT, `17` JSR | BRA/BF/BT are 5-byte relative branches to `pc + 5 + rel`; RET/JSR are parsed, unused in corpus, and left on the illegal/unimplemented handler by the reconstructed dispatch |
| call | `18` CALL | `[u32 nargs][u32 arg_block_address]*nargs` |
| arithmetic/logic | `19`-`29` ADD/SUB/MUL/DIV/SHL/SHR/AND/OR/XOR/LAND/LOR/EQ/NE/LT/LE/GT/GE | binary ops on int/float, bool for logical/compare |
| assign/unary/block | `2a` ASSIGN, `2b`-`2e` PLUS/MINUS/INV/NOT, `2f` BLK | unary MINUS is used for negative literals; ASSIGN writes script variables; BLK skips `5 + length` bytes |

VM rules the bootstrap implementation must preserve:

- Values carry a type: int32, float32, string and function/identifier symbol.
  `TRUE` and `FALSE` are identifier-table symbols used as boolean expressions and
  coerced to 1/0 in numeric fields. `PUSHF` reads raw little-endian float32 bits.
- Entry is PC 0. At top level BRK ends execution. Each CALL argument block is also
  evaluated as its own block and its BRK supplied value is the argument.
- `CALL` pops the function symbol, evaluates arguments, invokes the bound native,
  then pushes the result. Unknown native symbols must fail with path, PC and name.
- The original interpreter evaluates each compiled argument lazily when a callback
  reads it through `ReadScriptIntToken`/`RealToken`/`StringToken`, saving and
  restoring PC and stack per read. The public recovery VM evaluates all argument
  blocks eagerly. This is equivalent for the bootstrap scripts because every
  argument block is a pure literal expression; do not rely on the equivalence for
  scripts with side-effecting argument blocks.
- Stack underflow/overflow, bad branch targets, truncated operands, out-of-range
  string/identifier indices, division by zero, invalid assign targets and unknown
  opcodes are errors, not zero values. Public recovery maps these to explicit
  status codes and messages.
- Branches are signed 32-bit displacements from the next instruction. BF jumps on
  false and BT on true. CALL argument table size is bounded; reject huge `nargs`
  and argument addresses outside code.
- The recovered original loader defaults stack/globals; the recovery VM uses
  dynamically sized stacks/maps. For the viewer, a bounded value stack and bounded
  call/block depth are enough; record an explicit error on limit.

### Opcodes needed by bootstrap scripts

`[corpus]` All 14 `mission.qvm`, `objects.qvm`, `terrain.qvm` and `sounds.qvm`
files are version 8 and parse. Across those bootstrap files:

- `mission.qvm`: `BRA`, `BRK`, `CALL`, `POP`, `PUSH1`, `PUSHB`, `PUSHIIB`,
  `PUSHSIB`.
- `objects.qvm`: the same plus `PUSH0`, `PUSHW`, `PUSHF`, `PUSHSIW`, `MINUS`.
- `terrain.qvm`: `BRA`, `BRK`, `CALL`, `POP`, `PUSH0`, `PUSH1`, `PUSHB`,
  `PUSHIIB`.
- `sounds.qvm`: `mission` subset plus `PUSH0`, `PUSHF`, `MINUS`.

No bootstrap file uses a backward branch, `BF`, `BT`, `ASSIGN`, arithmetic other
than unary `MINUS`, `RET` or `JSR`. Each top-level call is followed by `BRA` over
its argument blocks and a `POP` discarding the return value. Across the wider
corpus, AI/menu scripts do use `BF`, comparisons, arithmetic and `ASSIGN`; those
scripts are outside the viewer bootstrap.

## Bootstrap script and callback inventory

`[corpus]` Counts across the 14 `location0/level*` missions and for `level1`:

| Script | Calls across 14 missions | Calls in level1 | Callback names |
|---|---:|---:|---|
| `mission.qvm` | 14 | 1 | `DefineMission` |
| `objects.qvm` | 22,719 `Task_New` + 791 `Task_DeclareParameters` | 1,360 + 56 | `Task_New`, `Task_DeclareParameters` |
| `terrain/terrain.qvm` | 197 (`89` material, `108` tile map) | 14 (`6` + `8`) | `CreateTerrainMaterial`, `CreateTerrainTileMap` |
| `sounds/sounds.qvm` | 408 (`361` sound, `47` group) | 27 (`23` + `4`) | `DefineSound`, `DefineGroup` |

Level 1 `objects.qvm` records 1,360 tasks across 59 task types (83 types across
all 14 levels). The mission bootstrap host for the viewer only needs the first
three scripts; sounds are not needed for static rendering.

### `mission.qvm` and `DefineMission`

One call per mission with 11 arguments. `[recon]` `DefineMission` allocates a
mission slot keyed by mission id and rejects duplicate ids; up to 24 mission slots
are available. The rendered argument fields are:

| Arg | Observed content | Status |
|---:|---|---|
| 0 | mission id int | confirmed key; menu chain starts at mission 1 |
| 1 | name localization key string | confirmed; stored in mission name field, used by mission selection text |
| 2 | description localization key string | confirmed; used by mission text box with localization |
| 3 | empty string in all 14 missions | unknown field; pending |
| 4 | next mission id int, `-1` at the end | confirmed next-id chain from status-screen slot |
| 5 | level resource path, e.g. `missions/location0/level1` | confirmed field; mount path |
| 6 | common resource path, e.g. `missions/location0/common` | confirmed field; mount path |
| 7 | repeated level path in all 14 missions | role pending; likely duplicate/alternate path |
| 8 | location directory name (`location0`) | inferred from values; consumer pending |
| 9 | level directory name (`level1`) | inferred from values; consumer pending |
| 10 | mission picture resource, e.g. `mission1.spr` | confirmed; mission picture box uses this slot field |

Localization is an ILFF resource (`language/english/missions.res`, fallback
`language/USA/missions.res`). `[corpus]` Its chunks are reversed-tag `EMAN`/`RTSC`
pairs corresponding to `NAME`/`CSTR`. Keys include the locale prefix
(`LOCAL:english/...`). The viewer resolves args 1 and 2 by looking up the locale
prefix plus the key and falls back clearly when a locale or key is absent.

For `--mission`, the viewer can enumerate mission scripts under the missions
directory according to the original loader's recursive discovery of lowercase
`mission.qvm` files, or resolve a requested level path directly. Use args 5/6/8/9
from the manifest rather than hardcoding `location0/level1`, after verifying the
field-8/9 semantics against the oracle.

### `objects.qvm`, `Task_DeclareParameters` and `Task_New`

`Task_DeclareParameters` (56 calls in level1) has one type name followed by
`(field name, type name)` pairs. `[recon]` The runtime handler ignores its
arguments and returns an empty result; native task classes own the authoritative
parameter lists. The calls are still useful metadata because they describe the
same field order for the viewer-critical types. `[corpus]` Level 1 declarations
explain the leading argument fields of the static and sky task types below;
several types carry extra trailing values beyond the declared fields.

Primitive parameter expansion in QVM argument lists:

- `ObjectPos` and `Real64x3` consume three script numbers (x, y, z) and are
  converted to doubles by the script reader; because compiled arguments are
  `PUSHF`, the values carried in QVM are 32-bit floats widened to doubles.
- `Real32x9` consumes three script numbers treated as Euler angles in radians and
  expands to a 3x3 rotation (Z, Y, X rotation helpers in the reconstruction).
  It is not one 9-number argument list and not just one yaw.
- `Real32x3`/`RGB` consume three values; `Real32`, `Int32`, `Int16`, `Angle`,
  `Degrees`, `bool8`, strings and enum strings consume one value each.
- `String16`/`String32`/`String256` are bounded strings; `VarString` is a dynamic
  string. Bools appear as `TRUE`/`FALSE` identifier symbols.

`Task_New` (1,360 calls in level1) starts with `(taskId int, typeName string,
scriptName string)` followed by the flattened type fields. `[recon]` A task id
of `-1`/negative is anonymous; a non-negative id registers the task in the
4096-entry level task table and a duplicate is fatal. The original handler creates
a task under the `Task_New` owner, invokes the type's parameter-read callbacks,
runs begin/task callbacks, ignores excess trailing arguments as integer tokens,
and returns the consumed-token count rather than a runtime handle. Scripts discard
that result with `POP`. The viewer records instead of instantiating tasks.

Observed trailing arguments and child relationships are an open point. Some
tasks carry arguments beyond their declared schema, and the exact nesting/child
mechanism is not established by the pinned public reader. An unpublished local
mission-slice reconstruction assigns sequential runtime ids and resolves nested
`Gun`/`HumanAI`/`PatrolPath` references through integer arguments; treat that as
a pending lead, not a confirmed contract. The static viewer does not need those
relationships.

Task types carrying static placement or scene data in level 1:

| Type | Count | Declared fields and argument layout |
|---|---:|---|
| `Building` | 26 | Position 3, Orientation 3 angles, Model 1; total 10 args (id/type/name + 7) |
| `EditRigidObj` | 380 | Position 3, Orientation 3, Model 1, two RGB triples (3+3); total 16 args at minimum |
| `Door` | 23 | Position 3, stop X/Y/slider 3, Orientation 3, Model 1, angle/time/pick/lock/expressions/sounds; total 23 args |
| `HumanPlayer` | 1 | Position 3, Gamma 1, Model 1, Team 1; observed 15 args with 6 trailing values |
| `FlatSky` | 1 | Fog 1, Z 1, Distance 1, Fog RGB 3, snap bool 1, angle degrees 1, five RGB triples; 26 declared args, 28 observed |
| `FlatSkyLayer` | 2 | texture path 1, scale 1, X speed 1, Y speed 1, alpha 1, RGB 3; total 11 args |
| `TextureModifier` | 9 | Position 3, level 1, material 1, bitmap 1, size 1, edit bool 1; total 11 args |
| `HeightMap` | 3 | Position 3, level 1, size 1, edit bool 1, bitmap 1, two smoothing ints; total 12 args |
| `TerrainLightMap` | 268 | Position 3, level/size/texture index 3, generated bool 1; 10 args, some longer records |
| `LevelFlow` | 1 | Position 3, Orientation 3, start time 1, complete/failed expressions 2, timer bool 1, max time 1; total 14 args |
| `GlobalLight` / `Dirlight` | 1 / 1 | lighting parameters and sun direction |
| `GlobalLightKeyframe` / `DirlightKeyframe` | 2 / 2 | keyframed lighting/color records |
| `LightmapInfo` | 22 | lightmap generation settings and filename |
| `AIGraph` / `PatrolPath` / `PatrolPathCommand` | 11 / 37 / 141 | gameplay graph data; not needed for static viewer |
| `HumanSoldier` | 29 | actors; excluded from first static viewer (cutscene placements included) |

Other model-bearing level 1 types exist (`Train` 23, `Heli` 2, `Car` 1,
`ExplodeObject` 6, `Wire` 3, `Fence` 1, `SCamera` 5, `Terminal` 3, `AlarmControl`
1, `Switch` 6). The raw records are captured by the same recorder; typed support
can be added as the viewer decides whether these dynamic scene pieces belong to
the static look. `HumanSoldier` and `HumanPlayer` are not needed as rendered
actors, but the `HumanPlayer` placement gives the initial camera/spawn.

Level 1 orientation data matters for fidelity: all 26 Buildings have the first
two Euler angles zero, while 11 of 380 `EditRigidObj` instances have a nonzero
first or second angle. Decode the full Euler rotation rather than using only the
third angle as yaw; the unpublished mission-slice note that treated one angle as
yaw is a pending simplification.

### `terrain.qvm` and terrain callbacks

`CreateTerrainTileMap` (8 calls in level1, 108 across corpus) has 65 arguments:
tile-set index `0..7` followed by 64 tile indices in 8x8 order. `[recon]` The
handler stores one byte per tile; `[corpus]` values reference the 18 terrain
texture blocks in `terrain.tex`.

`CreateTerrainMaterial` (6 calls in level1, 89 across corpus) has 226 arguments:
material index `0..5`, one stored int field (observed `1`), then 32 level records
of 7 fields. `[recon]` The handler stores each level as seven fields: int, float,
float, float multiplied by 0.5, int, float multiplied by 0.5, int. The unpublished
local mission slice reads the last four as X scale, primary tile set, Y scale and
secondary tile set; fields 0-2 remain unmapped in public evidence. Use the full
7-field records in the Rust model so later terrain blending work does not need a
reparse.

Terrain geometry and pixel data are not in QVM: `.ctr`/`.cmd` control-tree
geometry, `.bit` bitmaps, `.hmp` heightmaps, `.tex` terrain blocks and `.dat`/`.mpt`
metadata are separate readers. QVM supplies the tile set/material tables and the
modifier tasks.

### `sounds.qvm` (defer)

`DefineSound` (13 arguments) and `DefineGroup` resolve sound definitions and
groups. `[recon]` `DefineSound` stores name/file, position, volume/range fields,
indices and flags in the sound-definition task; the viewer needs none of this for
static rendering. Keep it out of the first host or record raw calls without a
typed decoder.

## Data the viewer needs and what can wait

First slice data obtained from the bootstrap boundary:

- Mission manifest: id, localized name/description keys, next id, level and
  common resource paths, picture resource, plus mission ids for `--mission`.
- Static placement records: type, script name, explicit id, model name, raw world
  position and full orientation/rotation for Buildings, rigid props, doors and
  any other model-bearing type admitted by viewer scope.
- Player spawn/camera seed: `HumanPlayer` position, gamma, model and team.
- Terrain tables: 8 tile maps and 6 materials x 32 level records from
  `terrain.qvm`; `TextureModifier` and `HeightMap` task records from
  `objects.qvm`.
- Sky: `FlatSky` and `FlatSkyLayer` task records, texture path, scroll/scale/
  opacity/tint values, dome angle and color triplets.
- Retain all `Task_New` records for later typed decoding, lighting tasks included,
  without interpreting gameplay semantics.

Pending/needs confirmation before relying on these values:

- Raw world coordinate scale and axis conversion, origin anchoring to the player
  spawn, and model local-to-world axis/facing convention. The unpublished local
  mission slice reports raw units of 1/4096 and a specific raw-to-engine formula;
  validate it against independent evidence and the maintainer's playtest.
- Sky color-stop ordering from the five `FlatSky` triplets, the relationship
  between the single `FlatSky` and the two `FlatSkyLayer` tasks, and the dome/
  cloud projection formulas. In level 1 the `FlatSky` trailing arguments are zero
  and both layers point at the same sky texture path; the unpublished local slice
  falls back to scanning for layer tasks. Treat as pending.
- Terrain material fields 0-2, layer-2 blending, heightmap displacement and
  lightmap semantics. `LightmapInfo`, `TerrainLightMap`, global/directional light
  and keyframes are present in the task graph and may affect the faithful static
  look; parse them now, tune rendering later.

Can wait for gameplay:

- Full VM control flow and state: `BF`/`BT` loops, comparisons, arithmetic,
  `ASSIGN`/script variables, return/JSR. Needed for AI/menu scripts, not the 14
  flat bootstrap scripts.
- Native QTask system: task constructors, type registries, parameter-read callbacks,
  begin/update/destroy events, render/physics hooks, pools and references.
- Task parent/child relationships, nested task arguments, AI graph/patrol paths,
  enemy/soldier state, animations, cutscenes, cameras, triggers, pickups, computers,
  mission objectives and `LevelFlow` expression evaluation.
- `sounds.qvm` and audio; `config.qvm` input/settings; `humanplayer.qvm` movement
  and weapon rules; `lod.qvm` model detail selection; weapons/ammo scripts. These
  are separate flat bootstrap scripts and are not required for a free-fly static
  viewer; keep the parser generic so they can be added later.

## Option comparison

**Minimal Rust parser + bootstrap interpreter + recorder + typed extractor.**
Work is small for parsing/decoding and moderate for the interpreter and extractor.
It runs real bootstrap scripts unchanged, covers all 14 flat mission bootstraps
with one decoder, and fails explicitly on unsupported opcodes or callbacks.
Risks are value typing/coercion and CALL argument-block fidelity; tests must cover
those. This is the recommended boundary.

**Static flat-script scanner (`PUSH*/BRK/CALL/BRA` pattern walk, no VM).**
Smallest code and fast for the current corpus, and useful as an independent probe.
It duplicates operand and argument decoding, can misparse a script whose
branch/call structure changes, lacks stack/depth validation, and does not extend
to AI scripts. Use as a spike only, not as the production boundary.

**Full VM plus engine task host and callbacks.**
Closest to the original runtime, but far larger and higher risk: task types,
physics, AI, render and audio callbacks, plus unresolved native behaviors and
dynamic state. Defer until gameplay needs it.

**Staged hybrid: bootstrap VM now, typed static extractor now, expand per
gameplay milestone.** This is the recommended implementation shape. It keeps a
small first delivery and a clean growth seam: add `BF`, arithmetic, `ASSIGN` and
more host callbacks later without changing the format layer. Keep an explicit
supported-subset contract and tests so expansion never regresses bootstrap.

Rough effort: a parser plus the flat bootstrap interpreter, recorder and static
decoder is a small-to-medium change; a full VM with all callbacks and QTask
emulation is an order of magnitude larger and should not block the fly-around.

## Failure modes and acceptance checks

Concrete guardrails for the Rust boundary:

- Reject malformed containers: bad magic/version/field 2, section ranges outside
  the file, unaligned tables, offsets outside string data, unterminated strings,
  truncated instructions, `CALL` argument tables outside code, out-of-range table
  indices, branch targets outside code, stack underflow/overflow, call/block depth
  limits and unsupported opcodes. Report script path, PC and reason.
- Bind only the known recording callbacks. Unknown callback names are errors, not
  implicit no-ops, so a new script cannot silently lose mission data. `Task_New`
  still records unknown task types as raw records; only the native-call surface is
  closed.
- Normalize values explicitly: `TRUE`/`FALSE` symbols to booleans where the schema
  expects bool; `PUSHF`/int coercion to floats/ints as the schema requires; do not
  confuse string table values with identifier symbols.
- Enforce a deterministic budget (instruction count and call depth) even on
  bootstrap scripts.
- Keep typed decoding table-driven and keep raw `Task_New` args so unsupported
  types are preserved losslessly.
- Committed tests use synthetic QVM fixtures for header, tables, all bootstrap
  opcodes, CALL argument blocks, branches, malformed files and unknown callbacks.
  An opt-in retail corpus test can check the 14 bootstrap scripts and the level 1
  structural counts (1,360 tasks, 56 declarations, 26 Buildings, 380 rigid props,
  23 Doors, 1 FlatSky, 2 FlatSkyLayers, 9 TextureModifier, 3 HeightMap, 8 tile
  maps, 6 materials), without gating hosted CI on game assets.
- Do not read local paths or environment details into tracked files or tests; the
  retail suite must take the corpus location from a documented variable/argument.

## Unresolved points

- `DefineMission` fields 3, 7, 8 and 9 have no confirmed runtime consumer yet;
  observed values are stable structural hints only.
- Task child/nesting and trailing `Task_New` argument semantics are unresolved;
  the pending local runtime-id reconstruction is not confirmed by the original
  handler behavior.
- Full Euler orientation mapping, raw-to-engine coordinate/origin conversion and
  model facing convention need confirmation against the original behavior and
  playtest.
- Terrain material fields 0-2, layer-2 material blending, `.hmp` displacement and
  lightmap/global-light task semantics are not yet decoded.
- `FlatSky` to `FlatSkyLayer` association, six-stop color remap, cloud projection
  and scroll formulas remain pending verification.
- Original VM error/stack-capacity details differ from the recovery VM in places
  (dynamic stacks/globals vs header defaults); the exact original `RET`/`JSR`
  behavior is unclaimed, though neither appears in bootstrap scripts.
- `--mission` compatibility beyond the 14 `location0` missions is unspecified.

## Sources

- Public pinned reader and recovery notes: `harzowl/project_igi-decomp@c5782c9`,
  `docs/recovery/analysis-notes.md`, `docs/recovery/provenance.md`,
  `tools/readers/qvm.py`, `tools/readers/qsc.py`, `src/io/qvm.cpp`,
  `src/io/script.cpp`.
- Corpus measurements: the 14 `pc/missions/location0/level*/mission.qvm`,
  `objects.qvm`, `terrain/terrain.qvm`, `sounds/sounds.qvm`, and
  `language/english/missions.res` files, measured with the public QVM and ILFF
  readers.
- C decompilation reconstruction modules: `src/script/level_script.c`,
  `src/script/qvm_loader.c`, `src/script/qvm_runtime.c`, `src/script/qvm_vm_ops.c`,
  `src/script/qvm_task_types.c`, `src/gameplay/mission.c`,
  `src/gameplay/reconstructed_callbacks_3.c`, `src/system/parameter_types.c`,
  `src/physics/reconstructed_callbacks_2.c`, `src/audio/sound_task_callbacks.c`,
  `src/render/render_task_types.c`, and `docs/modules/qvm.md` / `qtask.md` /
  `gameplay.md` / `physics.md`.
- Pending local leads: unpublished mission-slice notes and mission extraction
  observations, explicitly marked pending above.
