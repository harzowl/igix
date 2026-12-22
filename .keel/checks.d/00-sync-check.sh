#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

python3 docs/keel/helpers/python/template_sync.py sync --check --root . --kit-root docs/keel
