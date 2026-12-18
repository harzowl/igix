# IGIX

IGIX is an independent, clean-room engine for **Project IGI: I'm Going In** (2000), written in Rust and hosted with Bevy. It runs from game data in a copy of the game you own. No game assets or executables are included in this repository.

## Status

Pre-alpha. The repository contains the project rules, bootstrap tooling and an empty Rust workspace manifest. There is no playable build yet.

The first milestone is a map fly-around: load `location0/level1` from the retail 2000 PC release through the mission pipeline and fly through its static world in a Bevy viewer.

## Requirements

- A legally owned copy of the 2000 PC release of Project IGI to run the engine. Game data is not needed for repository checks.
- Rust 1.100.1 with `rustfmt` and `clippy`, as pinned in `rust-toolchain.toml`.
- Formatting tools used by `tools/check.sh`: `shfmt`, `prettier`, `taplo`, `nixfmt` and Python 3.

The Nix development shell provides the pinned Rust toolchain and every formatting tool:

```sh
nix develop
```

On systems outside the Nix shell, install the pinned Rust toolchain and the required formatting tools first.

## Checks

Run the repository check before committing:

```sh
tools/check.sh
```

Format the repository with `tools/format.sh`.

## Repository layout

- `Cargo.toml` and `rust-toolchain.toml` hold the workspace manifest and pinned Rust toolchain. Crates arrive as real code lands.
- `flake.nix` provides the development shell.
- `tools/` holds the format, parity and check entry points.
- `docs/` holds the glossary, architecture decisions, crate graph and parity guide.
- `docs/agent-rules/` is the pinned shared agent-rules submodule.
- `AGENTS.md` is the agent entry point; `LEGAL.md` records the legal position.

## Contributing

Read `AGENTS.md` and the shared rules under `docs/agent-rules/rules/` before changing the repository. Work happens on issue-linked branches; see `docs/agent-rules/rules/general/git.md`.

## Legal

IGIX is not affiliated with or endorsed by Innerloop Studios, Eidos Interactive or any other rights holder. Original IGIX code is licensed under GPL-3.0-or-later; see `LICENSE` and `LEGAL.md`.
