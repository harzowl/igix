# 0006 Map-viewer acceptance matrix

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The map destination needs a concrete definition of done that respects the maintainer-as-oracle rule, the fail-closed mission boundary and diagnostic visual comparison. Automated success alone cannot prove the viewer is usable; pixel-perfect visual gates conflict with the settled diagnostic-only visual policy.

## Decision

Acceptance for `location0/level1` requires:

- the default `tools/check.sh` gate (formatting, hygiene, shared/rust checks, synthetic/unit/property tests, parity ledger check, generated config reference check);
- the opt-in corpus suite with `IGIX_CORPUS_DIR` asserting exact level1 structural invariants and an all-14 bootstrap smoke;
- the full synthetic failure matrix at every boundary, including positive raw-task/extra-argument cases and hostile-input fuzzing;
- first-slice ledger closure (no `not-started` capabilities; every playtest-exercised capability confirmed with maintainer evidence);
- maintainer pass on the S0–S8 feature-based playtest route (launch/load, spawn view, terrain material boundary, building/prop orbit, alpha surfaces, sky/horizon, overview, controls/focus/resize, clean quit), with clean completeness gates and no open blocking mismatches;
- interactive usability as the performance gate, with no fixed numeric FPS/load/memory threshold in this first acceptance.

Visual fidelity comparison is diagnostic; mismatch issues are linked to capability/checkpoint IDs and block only when marked blocking or breaking a gate-level item. Acceptance launch is `cargo run --release -p igix-app -- --game-dir <data-root>` with default mission `location0/level1`.

Investigation: [issue #13](https://github.com/harzowl/igix/issues/13), resolution [comment](https://github.com/harzowl/igix/issues/13#issuecomment-7843419479).

## Alternatives

- Automated-only or maintainer-only gates: one drops regression or human evidence.
- Pixel-parity gate: conflicts with diagnostic visual comparison and is environment-sensitive.
- Fixed numeric performance threshold: premature and hardware-dependent before the first baseline.

## Consequences

Acceptance is a combined automated + maintainer gate. Deferred baseline features (LOD morphing, heightmap displacement, animated lighting, custom sorting/dither/gamma, other missions) are tracked outside the first-slice seed rather than silently blocking.
