"""The resolver CLI must reject invalid input without opening a GTK application."""
import json
import os
import subprocess

from pathlib import Path

binary = Path(__file__).resolve().parent.parent / "target" / "debug" / "youtube-rusty"
env = dict(os.environ)
env.pop("DISPLAY", None)
env.pop("WAYLAND_DISPLAY", None)
result = subprocess.run([str(binary), "--mpv-resolve", "not-a-video", "360p", ""],
                        env=env, capture_output=True, text=True, timeout=10, check=True)
assert json.loads(result.stdout) == {"ok": False}, "invalid input must produce a failure payload"
