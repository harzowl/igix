# Crate graph

This is the target workspace graph settled by [issue #12](https://github.com/harzowl/igix/issues/12), updated for the shared `agent-config` standard from [issue #16](https://github.com/harzowl/igix/issues/16). It implements [ADR 0005](../adr/0005-crate-graph-and-facade.md).

## Rules

- A crate exists when a subsystem has its own public vocabulary, its own dependency edge, or owns one middleware dependency. No helper-only crates and no empty skeleton crates.
- Package names: subsystems use `igix-<subsystem>`; formats use `igix-formats-<format>`; executables live under `apps/`; the facade is `igix`.
- Format crates may depend only on the std-only `igix-core` byte helpers and, for MEF, on `igix-formats-ilff`; they have no external dependencies. `igix-core` is std-only.
- Bevy and wgpu are confined to `igix-render` and `igix-host`. No crate outside those two imports Bevy or wgpu; raw wgpu in render needs a documented reason.
- No crate depends on `igix-host`, `apps/igix-app` or the `igix` facade. Apps depend only on the facade; library crates depend directly on each other.
- Package creation follows first real code: a crate appears in the workspace and facade when its first parser, type, contract or integration code lands. Future crates follow the same naming families and appear only when their contracts land.
- Settings use the shared `agent-config` crate from `docs/agent-rules/helpers/rust/agent-config`; IGIX owns only the application settings schema in `igix-settings`, not a local config framework.

## Target graph

| Layer         | Package                | Path                          | Role                                                                                                                                                                              | May depend on                                                                                                                                        |
| ------------- | ---------------------- | ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Foundation    | `igix-core`            | `crates/igix-core`            | Shared domain primitives: role-named units and coordinate types, identity/order primitives and boundary diagnostic vocabulary                                                     | Standard library                                                                                                                                     |
| Settings      | `igix-settings`        | `crates/igix-settings`        | IGIX executable settings schema, platform config location, required launch fields and viewer defaults                                                                             | Shared `agent-config`, `etcetera`                                                                                                                    |
| Formats       | `igix-formats-ilff`    | `crates/igix-formats-ilff`    | ILFF `.res`/`.fnt` chunk containers and archive entries                                                                                                                           | `igix-core`                                                                                                                                          |
| Formats       | `igix-formats-ilsf`    | `crates/igix-formats-ilsf`    | ILSF `.wav` sample headers, raw PCM and IMA ADPCM decoding                                                                                                                        | `igix-core`                                                                                                                                          |
| Formats       | `igix-formats-loop`    | `crates/igix-formats-loop`    | LOOP `.tex` textures, terrain atlases and `.spr` sprite/font containers                                                                                                           | `igix-core`                                                                                                                                          |
| Formats       | `igix-formats-mtp`     | `crates/igix-formats-mtp`     | FORM/MTP model-to-texture mapping packages                                                                                                                                        | `igix-core`                                                                                                                                          |
| Formats       | `igix-formats-mef`     | `crates/igix-formats-mef`     | MEF model geometry in inner ILFF containers                                                                                                                                       | `igix-core`, `igix-formats-ilff`                                                                                                                     |
| Formats       | `igix-formats-terrain` | `crates/igix-formats-terrain` | Terrain `.ctr`/`.cmd`/`.bit`/`.hmp`/`.lmp` family                                                                                                                                 | `igix-core`                                                                                                                                          |
| Formats       | `igix-formats-qvm`     | `crates/igix-formats-qvm`     | QVM v8 container, tables and instruction decoding; no execution                                                                                                                   | `igix-core`                                                                                                                                          |
| Loading       | `igix-assets`          | `crates/igix-assets`          | Retail data-root layout validation, archive mount/override ordering, logical resource lookup and shared byte access                                                               | `igix-core`, `igix-formats-ilff`                                                                                                                     |
| Script        | `igix-qvm`             | `crates/igix-qvm`             | QVM v8 bytecode VM, generic script runtime, scoped symbols, native binding registry, dynamic expression engine, recording callbacks and raw call records                          | `igix-core`, `igix-formats-qvm`                                                                                                                      |
| Task          | `igix-task`            | `crates/igix-task`            | Bevy-free typed task runtime, script task lifecycle adapter, task-scoped symbols and expression evaluation                                                                        | `igix-formats-qvm`, `igix-qvm`                                                                                                                       |
| Mission       | `igix-mission`         | `crates/igix-mission`         | Explicit task schemas, declaration-prefix validation, typed extraction of manifest/placements/terrain tables/sky/lighting, bootstrap orchestration                                | `igix-core`, `igix-assets`, `igix-formats-qvm`, `igix-qvm`                                                                                           |
| Gameplay data | `igix-gameplay`        | `crates/igix-gameplay`        | Retail weapon/ammo/player/material/weapon-config/sound definitions and typed mission gameplay task projections                                                                    | `igix-core`, `igix-assets`, `igix-formats-qvm`, `igix-qvm`, `igix-mission`, `igix-task`                                                              |
| Domain        | `igix-world`           | `crates/igix-world`           | Bevy-free static world/scene assembly: placements, terrain cells/materials, mesh sections, texture/material bindings, lighting/fog/sky parameters, raw-to-render-local transforms | `igix-core`, `igix-assets`, `igix-mission`, `igix-formats-ilff`, `igix-formats-loop`, `igix-formats-mtp`, `igix-formats-mef`, `igix-formats-terrain` |
| Host          | `igix-render`          | `crates/igix-render`          | Bevy renderer: custom legacy materials/shaders, meshes/images, terrain multi-pass, model sections, sky/clouds, collection from the world scene                                    | `igix-core`, `igix-world`, Bevy/wgpu                                                                                                                 |
| Host          | `igix-host`            | `crates/igix-host`            | Bevy host: window, schedules, input/free-fly camera, mouse capture, debug HUD, settings integration, load-before-window handoff                                                   | `igix-core`, `igix-render`, `igix-world`, `igix-settings`, Bevy                                                                                      |
| Facade        | `igix`                 | `crates/igix`                 | Stable public paths; re-exports public crates, no logic and no direct Bevy imports                                                                                                | Public crates                                                                                                                                        |
| App           | `igix-app`             | `apps/igix-app`               | Thin entry point (binary `igix`): load settings, validate/bootstrap through facade crates, launch host                                                                            | `igix` facade only                                                                                                                                   |
| Dev           | `igix-test-support`    | `crates/igix-test-support`    | Shared synthetic fixture builders and opt-in retail-corpus harness; never game assets                                                                                             | None                                                                                                                                                 |
| Dev           | `xtask`                | `xtask`                       | Shared repository checks, generated configuration-reference write/check and future project checks                                                                                 | Dev-only; `agent-rules-checks`, `igix-settings`                                                                                                      |

No dedicated `igix-diagnostics` crate is created now. Shared diagnostic vocabulary starts in `igix-core`, with host logging/diagnostics at the host edge until a real reusable subsystem justifies a crate. Python `tools/parity` is the parity-ledger checker, not a Rust crate.

## Facade layout and Bevy boundary

- `crates/igix` re-exports, as crates land: `core`, `settings`, `assets`, `qvm`, `mission`, `gameplay`, `world`, `render`, `host`, and a `formats` module with `ilff`, `loop_tex`, `mtp`, `mef`, `terrain` and `qvm`.
- The LOOP format crate is `igix-formats-loop`; the facade module is `igix::formats::loop_tex` because `loop` is a Rust keyword.
- The facade re-exports `igix-assets` as `igix::assets`, `igix-qvm` as `igix::qvm` and `igix-mission` as `igix::mission` alongside the format modules.
- The facade contains re-exports only and does not import Bevy types itself, even though re-exporting `render` and `host` makes the full facade transitively carry Bevy.
- `igix-world` is the Bevy-free CPU scene boundary; `igix-render` maps that scene into Bevy assets/materials/shaders; `igix-host` owns the window, schedules, input/camera/HUD and Bevy app startup.
- `apps/igix-app` depends only on `igix`; the app orchestrates settings loading, data validation, mission bootstrap, world build and host launch without carrying game or renderer rules.

## Dependency direction

```text
core
formats-* -> core (mef -> ilff + core)
settings -> shared agent-config
assets -> core + formats-ilff
qvm -> core + formats-qvm
task -> formats-qvm + qvm
mission -> core + assets + formats-qvm + qvm
gameplay -> core + assets + formats-qvm + qvm + mission + task
world -> core + assets + mission + formats (ilff, loop, mtp, mef, terrain)
render -> core + world + Bevy
host -> core + render + world + settings + Bevy
facade -> public crates
app -> facade
test-support, xtask -> dev only
```

No crate points back at the app. The core, format, asset, qvm, mission and world crates never import Bevy or wgpu. `igix-host` depends on `igix-render`; render does not depend on the host.

## Creation sequence

1. **First implementation tranche:** `igix-core`, `igix-settings`, all six `igix-formats-*` crates, the `igix` facade (re-exporting only created public crates) and `apps/igix-app`.
2. **Then in dependency order:** `igix-assets`, `igix-qvm`, `igix-mission`, `igix-world`, `igix-render`, `igix-host`.
3. **On first real use:** `igix-test-support` and new `xtask` commands; update facade re-exports as each public crate lands.

No empty skeleton crate is created ahead of its first real code. `xtask` already exists from the repository standard setup.

## Workspace baseline

- Shared workspace metadata: version `0.1.0`, edition `2024`, rust-version `1.100`, licence `GPL-3.0-or-later`, repository `https://github.com/harzowl/igix`.
- Workspace lints from the repository standard: deny `unsafe_code` and `missing_docs`; deny broken/private intra-doc links and unescaped backticks; deny clippy `all`, `dbg_macro`, `todo` and `unwrap_used`. No clippy `allow`/`expect` suppressions.
- Cargo profiles from issue #12: dev uses `opt-level = 2`, line-table debug info, debug assertions/overflow checks off and dependency `opt-level = 3`; release uses `codegen-units = 1`, thin LTO, `panic = "abort"` and symbol stripping.
- `xtask config-doc` writes and checks `docs/configuration.md`; the normal repository check runs the check mode.
