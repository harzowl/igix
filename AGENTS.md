# Agent entry point

<!-- repo-kit:start -->

## Shared agent rules

Shared rules live in `docs/repo-kit` as a pinned submodule. Read [`rules/README.md`](docs/repo-kit/rules/README.md) in order, starting with [`rule-placement.md`](docs/repo-kit/rules/general/rule-placement.md). Follow [`agent-protocol.md`](docs/repo-kit/rules/general/agent-protocol.md) on every reply, tool call or edit; it defines the grounding, verification and stop conditions.

Rules that depend on a fact unique to this repository stay in this repository. A general rule belongs in `repo-kit`: add it there in the same task, then update the pin.

Before starting work, run `docs/repo-kit/helpers/shell/repo-kit status`. If the pin is behind upstream `main`, tell the user and offer `docs/repo-kit/helpers/shell/repo-kit update`. The pre-push hook blocks a stale pin.

Run `tools/check.sh` before committing. The pre-commit hook formats staged files and runs the fast staged check; the pre-push hook runs the full static check and workspace tests. Shared workflow skills are exposed through `.opencode/opencode.json` from `docs/repo-kit/skills`. Maintainer pull requests skip hosted check jobs unless the maintainer adds the `ci:run` label; see [`ci.md`](docs/repo-kit/rules/general/ci.md) for the hosted-check and label rules. Never bypass a hook.

## Project-specific rules

<!-- Add repository-specific rules here. Name the repository-specific fact that keeps each rule local. -->

<!-- repo-kit:end -->

## IGIX-specific rules

- IGIX targets the retail 2000 PC release of Project IGI. Game assets, executables, saves, captures and decompiler dumps never enter the repository or public records. Use synthetic fixtures or a local corpus outside the repository.
- Existing IGI recovery references and the retail game may be read to establish behavior and formats, but findings stay in our own words. Do not copy reconstructed source, decompiler identifiers or addresses, or raw output. Mark confirmed, inferred and pending facts.
- Crate existence follows first real code: add a crate only when its first parser, type, contract or integration code lands. Do not keep helper-only crates or empty skeleton crates; this stays a review judgment alongside the shared non-empty crate check.
- Package naming, facade layout, dependency direction, Bevy/wgpu ownership and metadata inheritance are enforced by the shared workspace checks configured in [`xtask.toml`](xtask.toml); see the [repo-kit workspace rules](docs/repo-kit/rules/rust/workspace.md) and [`docs/design/crate-graph.md`](docs/design/crate-graph.md).
- The maintainer is the parity oracle. AI-written tests are regression and specification evidence; only the maintainer confirms behavior after playtesting.
- Keep IGIX clean-room and its original code licensed under GPL-3.0-or-later. See [`LEGAL.md`](LEGAL.md) before adding references, captures or assets.
