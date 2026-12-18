# 0004 Observable-capability parity ledger

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The map viewer covers many observable capabilities but not the thousands of executable functions needed for full gameplay parity. The maintainer is the oracle; AI-written tests are regression and specification evidence, not proof of parity. A heavyweight per-function ledger would slow the first viewer without matching its scope.

## Decision

Use a curated observable-capability ledger in `parity/ledger.toml` with a separate maintainer-owned `parity/confirmations.toml` and an offline stdlib Python checker in the default gate.

- Statuses are `not-started`, `provisional` and `confirmed`; capabilities are sliced finely and confirmed capabilities revert to provisional on a maintainer-reported mismatch.
- Each capability records id, title, area, status, summary, public `source_refs`, implementation paths, tiered anchored test references (`unit`, `property`, `synthetic`, `corpus`) and provisional gap notes; confirmed records require a matching confirmation record with maintainer, date, evidence URL and note.
- Synthetic fixtures are committed and run everywhere; retail-corpus tests are ignored by default and opt in through `IGIX_CORPUS_DIR`, failing clearly when missing. Visual comparison stays diagnostic.
- Maintainers report playtests as structured GitHub comments; mismatches become `type:bug` issues linked to capability and checkpoint IDs. Agents never confirm capabilities or edit confirmations without maintainer playtest evidence.

Investigation: [issue #8](https://github.com/harzowl/igix/issues/8), resolution [comment](https://github.com/harzowl/igix/issues/8#issuecomment-7842862989).

## Alternatives

- Per-function ledger from day one: much larger and mismatched with the observable-scope decision.
- Issue-tracker-only tracking: no local gate or machine-checkable confirmation.
- Inline confirmations: weaker separation between agent-edited ledger and maintainer confirmation.

## Consequences

Coverage is visible and checked locally; confirmation remains maintainer-owned. The Python checker runs without network, game assets or GitHub tokens; optional online evidence audit can come later.
