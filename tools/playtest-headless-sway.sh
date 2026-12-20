#!/usr/bin/env bash
# Headless Sway preflight for the release build. Usage: tools/playtest-headless-sway.sh <game-dir> [mission]
set -euo pipefail
if [ "$#" -lt 1 ]; then
    echo "usage: $0 <game-dir> [mission]" >&2
    exit 2
fi
GAME_DIR=$1
MISSION=${2:-location0/level1}
SWAY_BIN=${SWAY_BIN:-sway}
SECONDS_TO_RUN=${IGIX_HEADLESS_SECONDS:-15}
RUN_DIR=$(mktemp -d "${TMPDIR:-/tmp}/igix-sway-run.XXXXXX")
CONF=$(mktemp "${TMPDIR:-/tmp}/igix-sway-conf.XXXXXX")
printf 'output * bg #000000 solid_color\n' >"$CONF"
cleanup() {
    if [ -n "${SWAY_PID:-}" ]; then
        kill "$SWAY_PID" 2>/dev/null || true
        wait "$SWAY_PID" 2>/dev/null || true
    fi
    rm -rf "$RUN_DIR" "$CONF"
}
trap cleanup EXIT
export XDG_RUNTIME_DIR="$RUN_DIR"
export WLR_BACKENDS=headless
export WLR_LIBINPUT_NO_DEVICES=1
export WLR_RENDERER="${WLR_RENDERER:-gles2}"
export WLR_HEADLESS_OUTPUTS=1
unset DISPLAY WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE
"$SWAY_BIN" --unsupported-gpu -c "$CONF" >"$RUN_DIR/sway.log" 2>&1 &
SWAY_PID=$!
for _ in $(seq 1 100); do
    if ls "$RUN_DIR"/wayland-* >/dev/null 2>&1; then break; fi
    if ! kill -0 "$SWAY_PID" 2>/dev/null; then
        echo "headless sway exited" >&2
        cat "$RUN_DIR/sway.log" >&2; exit 1
    fi
    sleep 0.1
done
SOCK=$(ls "$RUN_DIR"/wayland-* 2>/dev/null | head -1 | xargs -r basename)
if [ -z "$SOCK" ]; then
    echo "headless sway created no wayland socket" >&2
    cat "$RUN_DIR/sway.log" >&2; exit 1
fi
export WAYLAND_DISPLAY="$SOCK"
set +e
timeout "${SECONDS_TO_RUN}s" ./target/release/igix --game-dir "$GAME_DIR" --mission "$MISSION" >"$RUN_DIR/app.log" 2>&1
APP_EXIT=$?
set -e
cat "$RUN_DIR/app.log"
echo "HEADLESS_SWAY mission=$MISSION renderer=$WLR_RENDERER app_exit=$APP_EXIT"
if [ "$APP_EXIT" -eq 124 ]; then exit 0; fi
exit "$APP_EXIT"
