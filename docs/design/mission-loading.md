# Mission loading pipeline

The mission-loading boundary is split into three crates so format parsing, bounded script execution and typed scene data stay independently testable.

## Data root and assets (`igix-assets`)

`DataRoot::open` validates a readable directory with a `missions/` child and never requires or fingerprints `IGI.exe`. Relative reads reject absolute paths, backslashes, colons, empty segments and dot traversal.

`ResourceStore` mounts ILFF `.res` archives in caller order with first-mount-wins precedence. Logical names normalize to uppercase forward-slash form, exact names win over unique basename fallback, and every returned payload is an `Arc<[u8]>` shared immutable buffer. Loose files resolve under the data root through the same path validation.

## Bootstrap script runtime (`igix-qvm`)

`ScriptRuntime` executes decoded QVM v8 scripts with the full bytecode instruction set, deterministic instruction/depth/stack budgets, persistent global and task-local symbol scopes and a native binding registry. Native handlers receive lazy argument cursors; unknown callbacks and symbols fail closed with script path and PC.

Mission script runtimes can share one global symbol table handle (`ScriptGlobals`) while keeping task-local scopes private; flow tasks and AI scripts use this to expose `<type>_<task id>` symbols such as `CutScene_1203.nTick` without silently defaulting unknown symbols to zero. Script-visible task names default to `<type>_<task id>`. Mission bootstrap scripts register script-named native bindings (`DefineMission`, `Task_DeclareParameters`, `Task_New`, `CreateTerrainTileMap`, `CreateTerrainMaterial`) that evaluate lazy arguments in order and update incremental mission-state builders directly; `DefineMagicObj` uses the same native-handler model for magic-object loading. Callbacks return `Value::Unit`; `POP` discards it, while using a unit as a callable target or numeric operand fails closed. Nested callback unit returns that appear as raw trailing task arguments remain lossless and are rejected only when a typed schema field requires a value. The generic recording-callback binding remains available as a runtime facility for diagnostics and compatibility helpers.

## Typed extraction (`igix-mission`)

`load_mission` runs `mission.qvm` through the native bootstrap runtime, reads confirmed level/common paths from its `DefineMission` handler, then runs `objects.qvm` and `terrain/terrain.qvm` from the confirmed level path with the same runtime and builder before finalizing `MissionData`. `parse_mission_manifest` runs the same `DefineMission` binding over in-memory mission script bytes for host mission discovery; `MissionData::extract` remains a compatibility helper that feeds recorded call values through the same builder dispatch.

- `MissionManifest` decodes confirmed fields and keeps pending fields 3, 7, 8 and 9 as raw `Value` values that are never used for path resolution or discovery. The symbolic `MISSION_NEXT_MISSION_UNDEFINED` next-mission identifier maps to `-1`; unknown identifiers still fail.
- Explicit Rust schemas own field prefix layouts for supported task types. Present `Task_DeclareParameters` records must match the ordered schema field names and type names exactly; a missing declaration does not block decoding. Flattened widths treat `ObjectPos`, `RGB`, `Real32x9`, `Real32x3` and `Real64x3` as three values and all other declared types as one.
- Typed projections cover `Building`, `EditRigidObj`, `Door`, `HumanPlayer`, `Fence`, `Wire`, `Switch`, `Terminal`, `ExplodeObject`, `SCamera`, `Generator`, `AlarmControl`, `AlarmLight`, `Cabinet`, `Elevator`, `GenericPickup`, `GenericTBA`, `PlaceExplosiveTBA`, `Radio`, `RotatingObject`, `SCameraControl`, `Siren`, `StationaryGun`, `AIStationaryGunHolder`, `HumanSoldier`, `HumanSoldierFemale`, `HumanSoldierRPG`, `Car`, `Heli`, `Plane`, `Train`, `PatrolPath`, `PatrolPathCommand`, `HumanAI`, `SplineObj`, `SplineObjWaypoint`, `FlatSky`, `FlatSkyLayer`, `TextureModifier`, `HeightMap`, `DiscardTerrain`, `TerrainLightMap`, `GlobalLight`, `Dirlight`, `GlobalLightKeyframe`, `DirlightKeyframe` and `LightmapInfo`. Dynamic model records retain vehicle thrust/speed, rotating-object angular velocity/acceleration, turret scan limits, train throttle/max-speed values, character skeleton/stand-clip bindings, patrol commands and AI graph identifiers. `DiscardTerrain` preserves the raw position and terrain level used to cut underground-access holes in the static terrain mesh.
- Every `Task_New` is retained limitlessly in `MissionData::raw_tasks`; typed records store their `raw_task_index`. Unknown task types and trailing arguments stay lossless and non-fatal.
- `CreateTerrainTileMap` and `CreateTerrainMaterial` callbacks populate `TerrainTables`; tile-set and material indices are range-checked and duplicate table slots fail. Material level records retain all seven fields with documented half-scaling applied to the two scale fields.
- `load_magic_object_config` runs the optional global `magicobj/magicobj.qvm` through the generic script runtime with a native `DefineMagicObj` handler and builds definitions with part name, model stem, task-type identifier or string, and trailing parameters preserved losslessly. A missing config script yields an empty list; a present malformed record fails with the normal mission diagnostic categories.

Failures carry a mission error kind, logical script/resource input, optional PC/offset and reason, and convert to the shared `BoundaryDiagnostic` stage vocabulary.
