# Mission loading pipeline

- The mission-loading boundary is split into three crates.
- Format parsing, bounded script execution and typed scene data stay independently testable.

## Data root and assets (`igix-assets`)

- `DataRoot::open` validates a readable directory with a `missions/` child.
- It never requires or fingerprints `IGI.exe`.
- Relative reads reject absolute paths, backslashes, colons, empty segments and dot traversal.

- `ResourceStore` mounts ILFF `.res` archives in caller order with first-mount-wins precedence.
- Logical names normalize to uppercase forward-slash form.
- Exact names win over unique basename fallback.
- Every returned payload is an `Arc<[u8]>` shared immutable buffer.
- Loose files resolve under the data root through the same path validation.

## Bootstrap script runtime (`igix-qvm`)

- `ScriptRuntime` executes decoded QVM v8 scripts with the full bytecode instruction set.
- It enforces deterministic instruction, depth and stack budgets.
- It keeps persistent global and task-local symbol scopes.
- It has a native binding registry.
- Native handlers receive lazy argument cursors.
- Unknown callbacks and symbols fail closed with script path and PC.
- The registry seeds shared engine constants read-only before subsystem bindings are added.
- These include `TRUE`/`FALSE`, `ON`/`OFF`, warning levels and `GAME_FREQUENCY=30`.
- They also include `WORLD_METER=4096` and `MATH_PI`.

- Mission script runtimes can share one global symbol table handle (`ScriptGlobals`).
- They keep task-local scopes private.
- Flow tasks and AI scripts use this to expose `<type>_<task id>` symbols.
- One example is `CutScene_1203.nTick`.
- Unknown symbols never silently default to zero.
- Script-visible task names default to `<type>_<task id>`.
- Mission bootstrap scripts register script-named native bindings.
- Examples are `DefineMission`, `Task_DeclareParameters` and `Task_New`.
- They also include `CreateTerrainTileMap` and `CreateTerrainMaterial`.
- These bindings evaluate lazy arguments in order.
- They update incremental mission-state builders directly.
- `DefineMagicObj` uses the same native-handler model for magic-object loading.
- `ScriptRuntime::validate_calls` statically walks every decoded `CALL`.
- It requires each literal callback target to be registered before execution.
- Unexecuted branches and non-mission script families also fail closed on missing bindings.
- Callbacks return `Value::Unit`; `POP` discards it.
- Using a unit as a callable target or numeric operand fails closed.
- Nested callback unit returns as raw trailing task arguments remain lossless.
- They are rejected only when a typed schema field requires a value.
- The generic recording-callback binding remains available for diagnostics.
- It also remains available for compatibility helpers.

## Typed extraction (`igix-mission`)

- `load_mission` runs `mission.qvm` through the native bootstrap runtime.
- It reads confirmed level/common paths from its `DefineMission` handler.
- Then it runs `objects.qvm` and `terrain/terrain.qvm` from the confirmed level path.
- It uses the same runtime and builder before finalizing `MissionData`.
- `parse_mission_manifest` runs the same `DefineMission` binding over in-memory script bytes.
- It does this for host mission discovery.
- `MissionData::extract` remains a compatibility helper.
- It feeds recorded call values through the same builder dispatch.

- `MissionManifest` decodes confirmed fields.
- Pending fields 3, 7, 8 and 9 stay as raw `Value` values.
- They are never used for path resolution or discovery.
- The symbolic `MISSION_NEXT_MISSION_UNDEFINED` next-mission identifier maps to `-1`.
- Unknown identifiers still fail.
- Explicit Rust schemas own field prefix layouts for supported task types.
- Present `Task_DeclareParameters` records must match ordered schema field and type names exactly.
- A missing declaration does not block decoding.
- Flattened widths treat `ObjectPos`, `RGB`, `Real32x9`, `Real32x3` and `Real64x3` as 3.
- All other declared types count as one value.
- Typed projections cover these task types:
- `Building`, `EditRigidObj`, `Door`, `HumanPlayer`, `Fence`, `Wire`, `Switch`, `Terminal`,
- `ExplodeObject`, `SCamera`, `Generator`, `AlarmControl`, `AlarmLight`, `Cabinet`,
- `Elevator`, `GenericPickup`, `GenericTBA`, `PlaceExplosiveTBA`, `Radio`, `RotatingObject`,
- `SCameraControl`, `Siren`, `StationaryGun`, `AIStationaryGunHolder`, `HumanSoldier`,
- `HumanSoldierFemale`, `HumanSoldierRPG`, `Car`, `Heli`, `Plane`, `Train`, `PatrolPath`,
- `PatrolPathCommand`, `HumanAI`, `AIGraph`, `SplineObj`, `SplineObjWaypoint`,
- `FlatSky`, `FlatSkyLayer`, `TextureModifier`, `HeightMap`, `DiscardTerrain`,
- `TerrainLightMap`, `GlobalLight`, `Dirlight`, `GlobalLightKeyframe`, `DirlightKeyframe`,
- `LightmapInfo` is also covered.
- Child `Gun`/`GunMP5SD`/`GunDRAGUNOV`/`GunM16A2`/`GunSPAS12` tasks are projected.
- They project authored weapon ids and slots.
- Child `AddAmmo` tasks project authored ammo ids and signed reserve amounts.
- World `GunPickup`/`AmmoPickup` tasks project positions and orientations.
- They also project weapon/ammo script constants, with ammo amounts.
- Dynamic model records retain vehicle thrust/speed.
- They retain rotating-object angular velocity/acceleration.
- They retain turret scan limits and train throttle/max-speed values.
- They retain character skeleton/stand-clip bindings.
- They retain patrol commands and AI graph identifiers.
- `DiscardTerrain` preserves the raw position and terrain level.
- These cut underground-access holes in the static terrain mesh.
- After typed task extraction, `load_mission` loads referenced AI graph files.
- They are `graphs/graph<task-id>.dat` files, loaded into `MissionData::ai_graphs`.
- Tagged-field new-style and legacy fixed-layout graph streams decode the same data.
- They decode dense nodes, criteria bits and links fail-closed.
- They decode precomputed column-major route tables fail-closed.
- Missing, truncated, unknown-criteria or inconsistent graph data errors as malformed-graph.
- Every `Task_New` is retained limitlessly in `MissionData::raw_tasks`.
- Typed records store their `raw_task_index`.
- Unknown task types and trailing arguments stay lossless and non-fatal.
- `CreateTerrainTileMap` and `CreateTerrainMaterial` callbacks populate `TerrainTables`.
- Tile-set and material indices are range-checked.
- Duplicate table slots fail.
- Material level records retain all seven fields.
- Documented half-scaling applies to the two scale fields.
- `load_magic_object_config` runs optional global `magicobj/magicobj.qvm`.
- It uses the generic script runtime with a native `DefineMagicObj` handler.
- It builds definitions with part name, model stem and task-type identifier or string.
- Trailing parameters are preserved losslessly.
- `load_magic_object_script(root, logical_path)` runs an explicit definition script.
- One example is `magicobj/editormagicobj.qvm`.
- A missing config yields an empty list.
- Malformed records fail with normal mission diagnostics.
- `load_task_script(root, logical_path)` runs generic declaration/task scripts.
- Examples are `lod.qvm`, menu templates and `common/ai/settings.qvm`.
- It uses the mission runtime and returns a `ScriptTaskCatalog`.
- The catalog contains `Task_DeclareParameters` declarations and lossless raw `Task_New` records.
- It does not require a mission manifest.

- Failures carry a mission error kind, logical script/resource input and reason.
- They may carry an optional PC/offset.
- They convert to the shared `BoundaryDiagnostic` stage vocabulary.
