#!/usr/bin/env bash
# Headless compositor exercises the native-display attach and GL teardown, not
# real GPU/VAAPI interop. Weston and Mesa software rendering are CI-only.
set -euo pipefail
export XDG_RUNTIME_DIR
XDG_RUNTIME_DIR=$(mktemp -d)
chmod 700 "$XDG_RUNTIME_DIR"
weston --backend=headless-backend.so --use-gl --socket=rusty-test --idle-time=0 >"$XDG_RUNTIME_DIR/weston.log" 2>&1 &
pid=$!
cleanup() { kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; rm -rf "$XDG_RUNTIME_DIR"; }
trap cleanup EXIT
if ! python3 - "$XDG_RUNTIME_DIR/rusty-test" "$pid" <<'PY'
import os, sys, time
for _ in range(200):
    if os.path.exists(sys.argv[1]):
        sys.exit(0)
    try:
        os.kill(int(sys.argv[2]), 0)
    except ProcessLookupError:
        break
    time.sleep(0.05)
sys.exit(1)
PY
then
    cat "$XDG_RUNTIME_DIR/weston.log"
    exit 1
fi
export WAYLAND_DISPLAY=rusty-test GDK_BACKEND=wayland GTK_A11Y=none GSK_RENDERER=gl LIBGL_ALWAYS_SOFTWARE=1
export YOUTUBE_RUSTY_WAYLAND_DISPLAY=1 YR_TEST_EXPECT_DISPLAY=attached YR_TEST_GDB=1
python3 tests/playback_comparison.py
