#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

tools/format.sh --check
python3 docs/agent-rules/helpers/python/hygiene.py --config hygiene.toml
python3 -m unittest discover -s tools/parity/tests -t .
python3 -m tools.parity.check
python3 -m tools.parity.check --closure
python3 docs/agent-rules/helpers/cpp/statement_spacing.py --root .
python3 docs/agent-rules/helpers/cpp/documentation.py --root .
python3 docs/agent-rules/helpers/cpp/style_check.py --root .

if [ -x tools/check-rust.sh ]; then
    tools/check-rust.sh
fi
