#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/agent-rules-checks}"
cargo run --quiet --manifest-path docs/agent-rules/helpers/rust/xtask-checks/Cargo.toml -- check --root src
