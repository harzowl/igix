#!/usr/bin/env sh
set -eu

root=$(git rev-parse --show-toplevel)
cd "$root"

# TODO(#14): remove once the workspace has member crates.
# A virtual workspace without packages has no Cargo targets for cargo fmt. Let
# the shared helper run every other formatter, but skip only that empty pass.
if [ -f Cargo.toml ] &&
    cargo metadata --no-deps --format-version 1 --quiet 2>/dev/null |
    grep -q '"packages":\[\]'; then
    real_cargo=$(command -v cargo)
    shim_dir=$(mktemp -d)
    trap 'rm -rf "$shim_dir"' EXIT HUP INT TERM
    cat >"$shim_dir/cargo" <<EOF
#!/usr/bin/env sh
if [ "\${1:-}" = "fmt" ]; then
    exit 0
fi
exec "$real_cargo" "\$@"
EOF
    chmod +x "$shim_dir/cargo"
    PATH="$shim_dir:$PATH" "$root/docs/agent-rules/helpers/shell/format.sh" "$@"
    exit 0
fi

exec "$root/docs/agent-rules/helpers/shell/format.sh" "$@"
