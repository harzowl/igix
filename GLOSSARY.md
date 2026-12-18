# IGIX

IGIX is an independent engine for the retail 2000 PC release of Project IGI: I'm Going In, with IGI 2 support planned for a later effort. This glossary fixes the shared vocabulary used in issues, decisions and code.

## Scope and reference

**Retail 2000 PC release**:
The original 2000 PC data layout for Project IGI: I'm Going In that IGIX targets for the first map viewer.
_Avoid_: reference binary, original exe when the data layout is meant.

**Game data root**:
The user-supplied directory containing the retail `missions/`, `common/` and related data folders.
_Avoid_: asset directory, installation path.

**Reference material**:
The existing reverse-engineering checkouts and retail game data read to establish observable behavior and file formats. IGIX never copies reference source, decompiler output or game assets into the implementation or public records.
_Avoid_: reference source, decompilation.

**Pending field**:
A field preserved losslessly from retail data whose semantics are not confirmed and which is not used for decisions until oracle or playtest evidence confirms it.
_Avoid_: unknown field when the bytes are understood but their meaning is not.

**Provisional behavior**:
Behavior implemented from the best available reference evidence but not confirmed by the maintainer's retail comparison. It cannot become confirmed parity without maintainer playtesting.
_Avoid_: verified behavior, parity.

## Mission bootstrap

**Bootstrap script**:
A flat QVM v8 mission-loading script executed before gameplay; in the first slice these are `mission.qvm`, `objects.qvm` and `terrain/terrain.qvm`.
_Avoid_: mission script when gameplay scripts may be confused.

**Bootstrap-only interpreter**:
A bounded interpreter for the flat bootstrap subset with eager argument blocks and no native task lifecycle. It records calls instead of creating engine tasks.
_Avoid_: QVM VM when the full runtime is meant.

**Recording callback**:
One of the closed set of host callbacks that captures typed arguments and returns no gameplay value.
_Avoid_: native callback when only recording is meant.

**Raw task record**:
A lossless record of a `Task_New` call before typed schema projection.
_Avoid_: task object, QTask.

**Task declaration**:
A `Task_DeclareParameters` record used to validate the declared prefix of a supported task schema. It never drives decoding on its own.
_Avoid_: task schema.

**Typed extractor**:
The schema-driven projection outside the bootstrap interpreter that produces the mission manifest, static placements, terrain tables, sky and lighting records.
_Avoid_: compiler, loader.

**Bootstrap boundary error**:
A fail-closed diagnostic at the script, callback, schema or required-record boundary that aborts mission load with stage, logical input and reason.
_Avoid_: warning, partial load.

## Rendering and scene

**Static-look baseline**:
The rendering contract for terrain, models, sky, lighting, fog, colour and pass states in the first map viewer.
_Avoid_: renderer implementation.

**Legacy material**:
A custom material/shader implementing original fixed-function pass behavior, not PBR `StandardMaterial`.
_Avoid_: PBR material.

**Render-local space**:
The f32 engine coordinate space obtained by rebasing f64 raw/engine coordinates around the HumanPlayer spawn translation.
_Avoid_: world origin when the rebased viewer origin is meant.

**World crate**:
The Bevy-free crate that assembles the static world scene from mission data, assets and format data for rendering and deterministic non-GPU tests.
_Avoid_: renderer.

## Viewer

**Viewer settings schema**:
The single generated schema owning CLI flags, environment aliases, TOML keys, `--set` paths, defaults, help and generated reference.
_Avoid_: settings list.

**Generated configuration reference**:
The documentation page rendered from the viewer settings schema and checked for staleness in the normal gate.
_Avoid_: hand-written settings table.

**Viewer defaults**:
Compiled defaults for viewer-owned camera, HUD and window behavior. They can be changed through generated settings but are not claims of retail parity.
_Avoid_: game defaults.

**Fatal diagnostic**:
A structured pre-window failure report naming the stage, logical input and reason, paired with a non-zero exit.
_Avoid_: error log.

**Debug HUD**:
The F1-toggleable Bevy UI text overlay reporting load summary, camera state, frame timing and latest diagnostics.
_Avoid_: menu, overlay UI.

## Parity and acceptance

**Capability**:
One observable behavior or capability slice in the map viewer scope.
_Avoid_: function, feature when an observable claim is meant.

**Capability ledger**:
The curated `parity/ledger.toml` record of observable capabilities and their evidence status.
_Avoid_: coverage table.

**Source reference**:
A public reference to research, decision, format documentation or recorded observation supporting a capability.
_Avoid_: source path.

**Automated evidence**:
A concrete unit, property, synthetic or corpus test anchored to a documented format, decision, fixture specification or recorded observation.
_Avoid_: smoke test.

**Provisional capability**:
A capability with implementation and required automated evidence that the maintainer has not yet confirmed against retail.
_Avoid_: implemented capability.

**Confirmed capability**:
A capability the maintainer confirmed after playtesting, recorded with a confirmation record and evidence URL.
_Avoid_: verified function.

**Confirmation record**:
A maintainer-owned entry in `parity/confirmations.toml` naming the capability, maintainer, date, evidence URL and note.
_Avoid_: approval.

**Playtest report**:
A structured maintainer comment on a GitHub playtest issue/thread reporting build, checkpoint, capability IDs, pass or mismatch, and project-level observations.
_Avoid_: test log.

**Mismatch issue**:
A `type:bug` issue linked to capability and checkpoint IDs that records a maintainer-reported difference.
_Avoid_: parity bug when the difference is diagnostic only.

**Playtest checkpoint**:
One named feature-based step (S0–S8) in the maintainer's acceptance route.
_Avoid_: test case.

**Blocking mismatch**:
A mismatch issue marked blocking by the maintainer, or a failure of a gate-level completeness or functionality item.
_Avoid_: critical bug.

**Ledger closure**:
The state where no first-slice capability is `not-started` and every playtest-exercised capability is confirmed with evidence.
_Avoid_: coverage complete.

**First-slice capability**:
A capability in the seeded map-viewer ledger scope; deferred post-baseline behavior is outside that seed.
_Avoid_: phase-one feature.

## Architecture

**Format crate**:
A std-only crate owning parsing and decoding for one IGI file format or format family.
_Avoid_: parser library.

**Facade crate**:
The re-export-only `igix` crate giving applications and public consumers stable paths over subsystem crates.
_Avoid_: top-level crate.

**Host edge**:
The renderer and host crates, the only crates allowed to import Bevy or wgpu.
_Avoid_: frontend.

**First implementation tranche**:
The first crate set created under the crate graph: core, settings, six format crates, the facade and the app.
_Avoid_: milestone one.

**Dev crate**:
A development-only package such as test support or the `xtask` runner; it is not shipped as an engine library.
_Avoid_: helper crate.
