#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

python3 docs/repo-kit/helpers/python/artifact_policy.py --root . --config artifact_policy.toml
