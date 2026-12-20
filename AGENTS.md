# Agent entry point

<!-- repo-kit:start -->

## Shared agent rules

Shared rules live in `docs/repo-kit` as a pinned submodule. Read [`rules/README.md`](docs/repo-kit/rules/README.md) in order, starting with [`rule-placement.md`](docs/repo-kit/rules/general/rule-placement.md). Follow [`agent-protocol.md`](docs/repo-kit/rules/general/agent-protocol.md) on every reply, tool call or edit; it defines the grounding, verification and stop conditions.

Rules that depend on a fact unique to this repository stay in this repository. A general rule belongs in `repo-kit`: add it there in the same task, then update the pin.

Before starting work, run `docs/repo-kit/helpers/shell/repo-kit status`. If the pin is behind upstream `main`, tell the user and offer `docs/repo-kit/helpers/shell/repo-kit update`. The pre-push hook blocks a stale pin.

Run `tools/check.sh` before committing. Maintainer pull requests skip hosted check jobs unless the maintainer adds the `ci:run` label; see [`ci.md`](docs/repo-kit/rules/general/ci.md) for the hosted-check and label rules. Never bypass a hook.

## Project-specific rules

<!-- Add repository-specific rules here. Name the repository-specific fact that keeps each rule local. -->

<!-- repo-kit:end -->

## IGIX-specific rules

- IGIX targets the retail 2000 PC release of Project IGI. Game assets, executables, saves, captures and decompiler dumps never enter the repository or public records. Use synthetic fixtures or a local corpus outside the repository.
- Existing IGI recovery references and the retail game may be read to establish behavior and formats, but findings stay in our own words. Do not copy reconstructed source, decompiler identifiers or addresses, or raw output. Mark confirmed, inferred and pending facts.
- Crate names use the `igix-` prefix and the facade crate is `igix`. Bevy belongs at the host and render edge, not in format, data, world or game-logic crates. Add crates only when real code lands; do not keep empty skeleton crates.
- The maintainer is the parity oracle. AI-written tests are regression and specification evidence; only the maintainer confirms behavior after playtesting.
- IGIX's original code is licensed under GPL-3.0-or-later. See `LEGAL.md` before adding references, captures or assets.
