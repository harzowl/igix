#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

python3 docs/repo-kit/helpers/python/template_sync.py sync --check --root . --kit-root docs/repo-kit
