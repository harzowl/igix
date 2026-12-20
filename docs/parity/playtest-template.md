# Playtest issue and comment template

Use this page when opening the maintainer playtest handoff issue and when posting checkpoint evidence. Keep every public record free of local paths, hostnames, GPU or display-server details and game captures.

## Issue template

Title: `Playtest S0–S8 and G0–G9: location0/level1 viewer and gameplay`

```markdown
## Build

- Commit: `<commit>`
- Package: `igix-app` (`igix` binary)
- Launch: `cargo run --release -p igix-app -- --game-dir <data-root>`
- Mission: `location0/level1`

## Preconditions

- [ ] `tools/check.sh` passed at the build commit.
- [ ] Opt-in corpus suite passed with `IGIX_CORPUS_DIR` set.
- [ ] Configuration reference and ledger closure checks passed.

## Playtest route

- [ ] S0 Launch and load summary
- [ ] S1 Spawn view
- [ ] S2 Terrain material boundary
- [ ] S3 Buildings, props and doors orbit
- [ ] S4 Alpha and transparent surfaces
- [ ] S5 Sky and horizon
- [ ] S6 High-altitude overview
- [ ] S7 Controls, HUD, focus and resize
- [ ] S8 Clean quit
- [ ] G0 Gameplay startup and definitions
- [ ] G1 Mission flow
- [ ] G2 Player control and camera
- [ ] G3 Animation and mechanisms
- [ ] G4 Combat and pickups
- [ ] G5 AI
- [ ] G6 Vehicles, trains, aircraft and guns
- [ ] G7 Effects
- [ ] G8 Audio
- [ ] G9 Representative missions

General maintainer list: check HUD legibility and separation from F3 debug, agreed controls, F2 pause/state preservation, retry/completion behavior, deterministic mission runtime, no hardcoded mission logic, clean exit and linked follow-ups for provisional fidelity gaps.

Checklist details: `docs/parity/playtest-checklist.md`.

## Mismatches

Record each mismatch as a linked `type:bug` issue with capability ID(s), checkpoint, expected/observed behavior and blocking `yes/no` flag. Link blocking mismatches here.
```

## Checkpoint comment template

Use one comment per checkpoint or coherent group. Include the evidence URL of each pass comment in `parity/confirmations.toml` when recording confirmed capabilities.

```markdown
## Playtest report

- Build: `<commit>`
- Checkpoint: `S0` or `G0` (or list the checkpoints exercised)
- Capabilities: `capability.id`, `capability.id`
- Result: `pass` or `mismatch`
- Blocking mismatch: `no` for pass; `yes` or `no` for mismatch
- Project-level observations: concise expected/observed notes; no local paths, machine, GPU, display-server or capture details.
- Linked mismatch issue: `#<issue>` when result is `mismatch`.
```

## Confirmation recording template

Only the maintainer records confirmations after a passing report. The checker validates the record and its evidence URL.

```toml
[[confirmation]]
id = "confirmation-<slug>"
capability = "<capability.id>"
by = "<maintainer-github-handle>"
date = "YYYY-MM-DD"
evidence = "https://github.com/harzowl/igix/issues/<playtest-issue>#issuecomment-<comment-id>"
note = "S<n> pass on <build-commit>; project-level result only."
```

Then set the matching ledger capability to `status = "confirmed"` and `confirmation = "confirmation-<slug>"`. Do not add a confirmation before the maintainer reports the pass.
