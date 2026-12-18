# 0001 Mission bootstrap boundary

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The map viewer must load `location0/level1` through the real mission pipeline without implementing the full gameplay VM or native task system. Flat bootstrap scripts are the only scripts the first viewer needs, and the original runtime semantics for arbitrary scripts remain partly unresolved.

## Decision

Adopt a staged hybrid boundary: a bootstrap-only Rust QVM v8 interpreter with a schema-free recording host now, followed by a typed extractor outside the VM. Expand to full VM control flow and the native QTask lifecycle in later milestones without changing the QVM format layer.

- Run `mission.qvm`, `objects.qvm` and `terrain/terrain.qvm` with the flat bootstrap instruction subset and eager pure-literal argument blocks; fail explicitly on unsupported opcodes or unknown native callbacks.
- Bind only `DefineMission`, `Task_DeclareParameters`, `Task_New`, `CreateTerrainTileMap` and `CreateTerrainMaterial`; record calls and raw task records generically and fail closed on boundary errors.
- Let explicit Rust task schemas own typed extraction, validate present declaration prefixes, preserve unknown task types and trailing args raw, and keep unconfirmed `DefineMission` fields unused.

Investigation: [issue #10](https://github.com/harzowl/igix/issues/10), resolution [comment](https://github.com/harzowl/igix/issues/10#issuecomment-7842572334).

## Alternatives

- Static flat-script scanner: smaller, but duplicates bytecode/argument decoding and cannot grow into scripted gameplay.
- Full VM plus engine task host now: closer to the original runtime, but an order of magnitude larger and blocks the viewer.

## Consequences

The first viewer stays small and fail-closed while preserving a growth seam for AI/menu scripts and gameplay tasks. The full VM, task lifecycle, sounds and gameplay scripting wait for later efforts.
