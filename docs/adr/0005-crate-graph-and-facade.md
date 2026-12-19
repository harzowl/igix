# 0005 Crate graph, facade and Bevy boundary

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

IGIX needs independent format, mission, world, rendering and host boundaries so Bevy does not contaminate parsing/domain code and so future tools and editor/mod work can reuse crates. The workspace also needs a small, reviewable first tranche rather than empty skeleton crates.

## Decision

Adopt a small-crate workspace with a re-export-only `igix` facade, thin `apps/igix-app` entry point, and Bevy/wgpu confined to `igix-render` and `igix-host`. Format crates are std-only (MEF may depend on ILFF); `igix-core` is std-only; `igix-world` is the Bevy-free CPU scene boundary.

The target graph has 18 packages: `igix-core`, `igix-settings` (using shared `agent-config` instead of local config crates per issue #16), six `igix-formats-*` crates, `igix-assets`, `igix-qvm`, `igix-mission`, `igix-world`, `igix-render`, `igix-host`, the `igix` facade, `apps/igix-app`, plus dev-only `igix-test-support` and `xtask`. Libraries depend directly on each other; apps depend only on the facade; no crate depends on host, app or facade.

Create packages as their first real code lands with no empty skeletons: first core, settings, six format crates, facade and app; then assets, qvm, mission, world, render and host in dependency order; test-support and xtask commands on first use. Adopt the shared `agent-rules` strict workspace lints and dev/release profiles.

Investigation: [issue #12](https://github.com/harzowl/igix/issues/12), resolution [comment](https://github.com/harzowl/igix/issues/12#issuecomment-7843289200), updated by [issue #16](https://github.com/harzowl/igix/issues/16). Full table: [crate graph](../design/crate-graph.md).

## Alternatives

- One large engine crate or Bevy-first ECS core: simpler wiring, but couples formats, world and rules to Bevy and makes deterministic tests harder.
- No facade or apps importing individual crates: fewer re-exports, but no stable public path for future consumers.
- Scaffold all crates up front: shows the graph immediately, but violates the no-empty-skeleton rule.

## Consequences

Dependencies are directional and enforced by review/checks; Bevy upgrades touch only the host edge. The graph is intentionally larger than a single crate, so crate appearance is paced by real code.
