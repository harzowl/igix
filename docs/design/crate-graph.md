# Crate graph

This is the workspace graph settled by [issue #12](https://github.com/harzowl/igix/issues/12), updated for the shared `repo-kit` configuration standard from [issue #16](https://github.com/harzowl/igix/issues/16) and the shared workspace checks from [issue #302](https://github.com/harzowl/igix/issues/302). It implements [ADR 0005](../adr/0005-crate-graph-and-facade.md).

Package naming, facade layout, structural dependency direction, Bevy/wgpu ownership and metadata inheritance are enforced by the shared workspace checks configured in [`xtask.toml`](../../xtask.toml); see [`docs/repo-kit/rules/rust/workspace.md`](../repo-kit/rules/rust/workspace.md). This page records the architectural graph and the review policy that checks cannot decide.

## Rules

- A crate exists when a subsystem has its own public vocabulary, its own dependency edge, or owns one middleware dependency. No helper-only crates and no empty skeleton crates; whether a package holds substantive production code stays a review judgment alongside the shared non-empty crate check.
- Format crates own parsing and containers only; game logic, world assembly, renderer behavior and Bevy stay out of them.
- Package creation follows first real code: a crate appears in the workspace and facade when its first parser, type, contract or integration code lands. Future crates follow the same naming families and appear only when their contracts land.
- Settings use the shared `repo-tools` configuration schema from `docs/repo-kit/helpers/rust/repo-tools`; IGIX owns only the application settings schema in `igix-settings`, not a local config framework.

## Current graph

| Layer         | Package                | Path                          | Role                                                                                                                                                                              | Normal dependencies                                                                                                                                                                                 |
| ------------- | ---------------------- | ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Foundation    | `igix-core`            | `crates/igix-core`            | Shared domain primitives: role-named units and coordinate types, identity/order primitives and boundary diagnostic vocabulary                                                     | `bon`                                                                                                                                                                                               |
| Settings      | `igix-settings`        | `crates/igix-settings`        | IGIX executable settings schema, platform config location, required launch fields and viewer defaults                                                                             | `repo-tools`, `serde`                                                                                                                                                                               |
| Formats       | `igix-formats-ilff`    | `crates/igix-formats-ilff`    | ILFF `.res`/`.fnt` chunk containers and archive entries                                                                                                                           | `igix-core`                                                                                                                                                                                         |
| Formats       | `igix-formats-ilsf`    | `crates/igix-formats-ilsf`    | ILSF `.wav` sample headers, raw PCM and IMA ADPCM decoding                                                                                                                        | `igix-core`                                                                                                                                                                                         |
| Formats       | `igix-formats-loop`    | `crates/igix-formats-loop`    | LOOP `.tex` textures, terrain atlases and `.spr` sprite/font containers                                                                                                           | `igix-core`                                                                                                                                                                                         |
| Formats       | `igix-formats-mtp`     | `crates/igix-formats-mtp`     | FORM/MTP model-to-texture mapping packages                                                                                                                                        | `igix-core`                                                                                                                                                                                         |
| Formats       | `igix-formats-mef`     | `crates/igix-formats-mef`     | MEF model geometry in inner ILFF containers                                                                                                                                       | `igix-core`, `igix-formats-ilff`                                                                                                                                                                    |
| Formats       | `igix-formats-terrain` | `crates/igix-formats-terrain` | Terrain `.ctr`/`.cmd`/`.bit`/`.hmp`/`.lmp` family                                                                                                                                 | `igix-core`                                                                                                                                                                                         |
| Formats       | `igix-formats-qvm`     | `crates/igix-formats-qvm`     | QVM v8 container, tables and instruction decoding; no execution                                                                                                                   | `igix-core`                                                                                                                                                                                         |
| Loading       | `igix-assets`          | `crates/igix-assets`          | Retail data-root layout validation, archive mount/override ordering, logical resource lookup and shared byte access                                                               | `igix-core`, `igix-formats-ilff`                                                                                                                                                                    |
| Script        | `igix-qvm`             | `crates/igix-qvm`             | QVM v8 bytecode VM, generic script runtime, scoped symbols, native binding registry, dynamic expression engine, recording callbacks and raw call records                          | `bon`, `igix-core`, `igix-formats-qvm`                                                                                                                                                              |
| Task          | `igix-task`            | `crates/igix-task`            | Bevy-free typed task runtime, script task lifecycle adapter, task-scoped symbols and expression evaluation                                                                        | `bon`, `igix-formats-qvm`, `igix-qvm`                                                                                                                                                               |
| Mission       | `igix-mission-derive`  | `crates/igix-mission-derive`  | Derive macros for typed mission declarations, extraction and task fragments                                                                                                       | `proc-macro2`, `quote`, `syn`                                                                                                                                                                       |
| Mission       | `igix-mission`         | `crates/igix-mission`         | Explicit task schemas, declaration-prefix validation, typed extraction of manifest/placements/terrain tables/sky/lighting, bootstrap orchestration                                | `bon`, `inventory`, `igix-assets`, `igix-core`, `igix-formats-qvm`, `igix-mission-derive`, `igix-qvm`                                                                                               |
| Gameplay data | `igix-gameplay`        | `crates/igix-gameplay`        | Retail weapon/ammo/player/material/weapon-config/sound definitions and typed mission gameplay task projections                                                                    | `bon`, `igix-assets`, `igix-core`, `igix-formats-ilff`, `igix-formats-ilsf`, `igix-formats-qvm`, `igix-mission`, `igix-qvm`, `igix-task`, `tracing`                                                 |
| Domain        | `igix-world`           | `crates/igix-world`           | Bevy-free static world/scene assembly: placements, terrain cells/materials, mesh sections, texture/material bindings, lighting/fog/sky parameters, raw-to-render-local transforms | `bon`, `igix-assets`, `igix-core`, `igix-formats-ilff`, `igix-formats-loop`, `igix-formats-mef`, `igix-formats-mtp`, `igix-formats-terrain`, `igix-gameplay`, `igix-mission`, `igix-qvm`, `tracing` |
| Render        | `igix-render`          | `crates/igix-render`          | Bevy renderer: custom legacy materials/shaders, meshes/images, terrain multi-pass, model sections, sky/clouds, collection from the world scene                                    | `bevy`, `bon`, `igix-core`, `igix-mission`, `igix-world`, `tracing`                                                                                                                                 |
| Host          | `igix-host`            | `crates/igix-host`            | Bevy host: window, schedules, input/free-fly camera, mouse capture, debug HUD, audio playback, settings integration, load-before-window handoff                                   | `bevy`, `bon`, `igix-core`, `igix-formats-ilsf`, `igix-gameplay`, `igix-render`, `igix-settings`, `igix-world`, `repo-tools`, `skrifa`, `tracing`, `winit`                                          |
| Facade        | `igix`                 | `crates/igix`                 | Stable public paths; re-exports public crates, no logic and no direct Bevy imports                                                                                                | Public workspace crates it re-exports (normal dependencies only)                                                                                                                                    |
| App           | `igix-app`             | `apps/igix-app`               | Thin entry point (binary `igix`): load settings, validate/bootstrap through facade crates, launch host                                                                            | `igix` among workspace packages; `repo-tools`, `tracing`                                                                                                                                            |
| Dev           | `igix-test-support`    | `crates/igix-test-support`    | Shared synthetic fixture builders and opt-in retail-corpus harness; never game assets                                                                                             | `bon`, `igix-core`                                                                                                                                                                                  |
| Dev           | `xtask`                | `xtask`                       | Shared repository checks, generated configuration-reference write/check and mission declaration spellings                                                                         | `repo-kit-checks`, `igix-mission`, `igix-settings`                                                                                                                                                  |

Dev-only edges add `igix-test-support`, format fixture use of `igix-formats-ilff`, and external test utilities (`tempfile`, `temp-env`, `serial_test`) where tests need them; they do not change the production graph.

No dedicated `igix-diagnostics` crate is created now. Shared diagnostic vocabulary starts in `igix-core`, with host logging/diagnostics at the host edge until a real reusable subsystem justifies a crate. Python `tools/parity` is the parity-ledger checker, not a Rust crate.

## Facade layout and Bevy boundary

- `crates/igix` re-exports `core`, `settings`, `assets`, `qvm`, `mission`, `gameplay`, `world`, `render`, `host`, and a `formats` module with `ilff`, `ilsf`, `loop_tex`, `mef`, `mtp`, `terrain` and `qvm`.
- The LOOP format crate is `igix-formats-loop`; the facade module is `igix::formats::loop_tex` because `loop` is a Rust keyword.
- The facade re-exports `igix-assets` as `igix::assets`, `igix-qvm` as `igix::qvm` and `igix-mission` as `igix::mission` alongside the format modules.
- The facade contains re-exports only and does not import Bevy types itself; re-exporting `render` and `host` means the full facade transitively carries Bevy while format, data, world and game-logic crates stay Bevy-free.
- `igix-world` is the Bevy-free CPU scene boundary; `igix-render` maps that scene into Bevy assets/materials/shaders; `igix-host` owns the window, schedules, input/camera/HUD and Bevy app startup.
- `apps/igix-app` depends among workspace packages only on `igix`; it also uses `repo-tools` and `tracing`. The app orchestrates settings loading, data validation, mission bootstrap, world build and host launch without carrying game or renderer rules.

## Dependency direction

```text
core -> bon
formats-* -> core (mef -> ilff + core)
settings -> repo-tools + serde
assets -> core + formats-ilff
qvm -> bon + core + formats-qvm
task -> bon + formats-qvm + qvm
mission-derive -> proc-macro2 + quote + syn (proc-macro)
mission -> bon + inventory + core + assets + formats-qvm + qvm + mission-derive
gameplay -> bon + tracing + core + assets + formats-ilff + formats-ilsf + formats-qvm + mission + qvm + task
world -> bon + tracing + core + assets + mission + formats (ilff, loop, mtp, mef, terrain) + gameplay + qvm
render -> bon + tracing + core + mission + world + Bevy
host -> bon + tracing + core + formats-ilsf + gameplay + render + world + settings + repo-tools + skrifa + winit + Bevy
facade -> public workspace crates (normal dependencies only)
app -> facade among workspace packages; repo-tools + tracing external
test-support -> bon + core (dev-only consumer role)
xtask -> repo-kit-checks + mission + settings (dev-only tool)
```

Workspace dependency policy in `xtask.toml` enforces the core structural invariants: apps depend only on the facade among workspace packages, libraries never depend on the facade, only the facade depends on `igix-host`, format crates stay on `igix-core` (with MEF also on `igix-formats-ilff`) with no external production dependencies, and Bevy/wgpu families are restricted to `igix-render` and `igix-host`. Other edges remain architectural review.

No crate points back at the app, and Bevy/wgpu stay at the render and host edge so format, data, world and game-logic crates remain Bevy-free. `igix-host` owns the Bevy app and depends on `igix-render`; render never depends on the host.

## Creation sequence

1. **First implementation tranche:** `igix-core`, `igix-settings`, the `igix-formats-*` crates, the `igix` facade (re-exporting only created public crates) and `apps/igix-app`.
2. **Then in dependency order:** `igix-assets`, `igix-qvm`, `igix-mission` (with `igix-mission-derive`), `igix-task`, `igix-gameplay`, `igix-world`, `igix-render`, `igix-host`.
3. **On first real use:** `igix-test-support` and new `xtask` commands; update facade re-exports as each public crate lands.

No empty skeleton crate is created ahead of its first real code. `xtask` already exists from the repository standard setup.

## Workspace baseline

Shared workspace lint and profile baseline, license and inherited package metadata are configured in `xtask.toml` and enforced by the shared workspace checks; see [`docs/repo-kit/rules/rust/workspace.md`](../repo-kit/rules/rust/workspace.md). Cargo profiles keep the issue #12 choices: optimized dependency builds with line-table debug info in dev, and a single-codegen-unit, thin-LTO release profile. `xtask config-doc` writes and checks `docs/configuration.md`; the normal repository check runs the check mode.
