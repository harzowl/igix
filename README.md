# IGIX

IGIX is an independent, clean-room engine for **Project IGI: I'm Going In** (2000), written in Rust and hosted with Bevy. It runs from game data in a copy of the game you own. No game assets or executables are included in this repository.

## Status

Pre-alpha. The workspace contains the format, mission, world, renderer and host crates plus the `igix` executable. The viewer loads the static `location0/level1` world and provides free-fly controls and a debug HUD; maintainer playtest acceptance is still pending.

The first milestone is a map fly-around: load `location0/level1` from the retail 2000 PC release through the mission pipeline and fly through its static world in a Bevy viewer.

## Requirements

- A legally owned copy of the 2000 PC release of Project IGI to run the engine. Game data is not needed for repository checks.
- Rust 1.100.1 with `rustfmt` and `clippy`, as pinned in `rust-toolchain.toml`.
- Formatting tools used by `tools/check.sh`: `shfmt`, `prettier`, `taplo`, `nixfmt` and Python 3.
- A supported desktop and graphics driver for the viewer: Linux runs need the usual Wayland or X11 and xkbcommon libraries plus a Vulkan-capable driver.

The Nix development shell provides the pinned Rust toolchain, every formatting tool and the Linux window runtime libraries:

```sh
nix develop
```

On systems outside the Nix shell, install the pinned Rust toolchain, the required formatting tools and the desktop window libraries first.

## Running the viewer

```sh
cargo run --release -p igix-app -- --game-dir <data-root>
```

`<data-root>` is the directory containing the game's `missions/`, `common/` and related data folders. The default mission is `location0/level1`; use `--mission` or [configuration](docs/configuration.md) to change settings. See [viewer host](docs/design/viewer-host.md) for controls, exit codes and HUD details.

## Checks

Run the repository check before committing:

```sh
tools/check.sh
```

Format the repository with `tools/format.sh`.

Run the opt-in retail-corpus suite with:

```sh
IGIX_CORPUS_DIR=<data-root> cargo test --workspace -- --ignored
```

The maintainer playtest route and report templates are in [docs/parity/playtest-checklist.md](docs/parity/playtest-checklist.md) and [docs/parity/playtest-template.md](docs/parity/playtest-template.md).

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
