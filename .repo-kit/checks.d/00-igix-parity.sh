#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

python3 -m unittest discover -s tools/parity/tests -t .
python3 -m tools.parity.check
python3 -m tools.parity.check --closure
