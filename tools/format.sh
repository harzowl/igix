#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
exec "$root/docs/agent-rules/helpers/shell/format.sh" "$@"
