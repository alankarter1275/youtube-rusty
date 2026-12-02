"""Headless end-to-end check of both player paths and summary privacy."""
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory(prefix="rusty-private-ci-") as tmp:
    video = Path(tmp) / "private name.mkv"
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
        "color=c=red:s=160x90:r=10:d=8", "-c:v", "mpeg4", str(video),
    ], check=True)
    env = os.environ.copy()
    env["YR_PLAYER_TEST_SECONDS"] = "2"
    env["YR_PLAYER_TEST_AO_NULL"] = "1"
    env["YOUTUBE_RUSTY_WAYLAND_DISPLAY"] = os.environ.get("YOUTUBE_RUSTY_WAYLAND_DISPLAY", "0")
    expected_display = os.environ.get("YR_TEST_EXPECT_DISPLAY", "disabled")
    for order in ("1", "2"):
        command = ["target/debug/youtube-rusty", "--player-test"]
        if os.environ.get("YR_TEST_GDB") == "1":
            command = ["gdb", "--batch", "-ex", "run", "-ex", "thread apply all bt", "--args"] + command
        proc = subprocess.run(
            command,
            input=f"1\n{video}\n{order}\n", text=True, capture_output=True,
            env=env, timeout=90,
        )
        assert proc.returncode == 0, (proc.returncode, proc.stdout, proc.stderr)
        assert "=== RUSTY PLAYER TEST BEGIN ===" in proc.stdout, (proc.stdout, proc.stderr)
        assert "=== RUSTY PLAYER TEST END ===" in proc.stdout
        summary = proc.stdout.split("=== RUSTY PLAYER TEST BEGIN ===", 1)[1].split("=== RUSTY PLAYER TEST END ===", 1)[0]
        assert str(video) not in summary and "private" not in summary
        assert f"mode=embedded wayland_display={expected_display}" in summary, summary
        assert "mode=embedded status=ok" in summary, summary
        assert "mode=external status=ok" in summary, summary
        assert "resolution=160x90" in summary, summary
        assert "process=external_mpv" in summary, summary
        assert "cpu_one_core_pct=" in summary and "pss_mean_kib=" in summary
print("Both playback comparison orders, video paths, and summary privacy passed.")
