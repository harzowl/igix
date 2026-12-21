# 0003 Generated viewer settings and data validation

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The viewer needs launch paths, mission selection, camera/control defaults, HUD/debug options and window defaults without a hand-maintained list of flags, environment variables, TOML keys and documentation. Project IGI executable releases vary, so an executable hash cannot define compatibility.

## Decision

Declare every viewer setting once in an `igix-settings` schema using the shared `agent-config` crate from `repo-kit`; do not create local config-generator crates. The schema generates dedicated flags, environment aliases, `igix.toml` loading, `--set` resolution, defaults, help and `docs/configuration.md`, with precedence dedicated flag → `--set` → `IGIX_*` environment → `igix.toml` → compiled default.

`--game-dir` / `IGIX_GAME_DIR` point at the game data root; `--mission` / `IGIX_MISSION` default to `location0/level1`. Validate the data layout and files actually read; do not require or fingerprint `IGI.exe`. Load and validate settings/data/mission/world before opening the window; fatal errors print structured diagnostics and exit non-zero (`2` usage/settings, `1` data/load/runtime). Include free-fly controls, an F3-toggleable Bevy UI debug HUD hidden by default and a resizable 1280x720 VSync window; no in-app settings menu or automatic config writes.

The shared `agent-config` standard adopted in issue #16 supersedes the earlier local config-crate wording in issue #12.

Investigation: [issue #9](https://github.com/harzowl/igix/issues/9), resolution [comment](https://github.com/harzowl/igix/issues/9#issuecomment-7843079072); [issue #16](https://github.com/harzowl/igix/issues/16).

## Alternatives

- Local `igix-config` / `igix-config-derive` crates: duplicated the shared config framework now owned by `repo-kit`.
- Hand-wired flags/env/TOML/docs: drifts and violates one-home-per-fact.
- Executable fingerprint or install-root auto-detection: rejects valid variant releases and adds ambiguity.

## Consequences

Settings and generated documentation share one schema; compatibility depends on required data files. A missing or malformed input fails before any viewer window appears.
