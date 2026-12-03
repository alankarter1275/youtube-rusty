#!/usr/bin/env python3
"""One-shot Linux resolver measurement. Never print helper output or the supplied URL."""
import json
import os
import pathlib
import subprocess
import sys
import time
import threading


def read_memory(pid):
    values = {}
    try:
        with open(f"/proc/{pid}/smaps_rollup", encoding="utf-8") as stream:
            for line in stream:
                fields = line.split()
                if len(fields) >= 2 and fields[0] in ("Rss:", "Pss:"):
                    values[fields[0][:-1].lower()] = int(fields[1])
    except (OSError, ValueError):
        pass
    return values


def measure(executable, url, quality="360p"):
    start = time.monotonic()
    # Signed stream URLs stay in memory, never in the printed report or a file.
    proc = subprocess.Popen([str(executable), "--mpv-resolve", url, quality, ""],
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    peak_rss = peak_pss = 0
    samples = 0
    output = bytearray()
    def drain():
        while True:
            chunk = proc.stdout.read(65536)
            if not chunk:
                break
            # Continue draining even if the response is unexpectedly huge.
            if len(output) < 16 * 1024 * 1024:
                output.extend(chunk[:16 * 1024 * 1024 - len(output)])
    reader = threading.Thread(target=drain, daemon=True)
    reader.start()
    try:
        while proc.poll() is None and time.monotonic() - start < 75:
            mem = read_memory(proc.pid)
            if mem:
                samples += 1
                peak_rss = max(peak_rss, mem.get("rss", 0))
                peak_pss = max(peak_pss, mem.get("pss", 0))
            time.sleep(0.05)
        if proc.poll() is None:
            proc.kill()
            proc.wait()
            reader.join()
            status = "timeout"
        else:
            proc.wait()
            reader.join()
            try:
                result = json.loads(output)
                status = "ok" if proc.returncode == 0 and result.get("ok") is True else "resolve_failed"
            except (ValueError, AttributeError):
                status = "resolve_failed"
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
            reader.join()
        proc.stdout.close()
    elapsed_ms = round((time.monotonic() - start) * 1000)
    return status, elapsed_ms, peak_rss, peak_pss, samples


def main():
    if not sys.platform.startswith("linux"):
        print("This measurement needs Linux /proc.", file=sys.stderr)
        return 1
    executable = pathlib.Path(__file__).resolve().parent.parent / "target/release/youtube-rusty"
    if not executable.is_file():
        print("Build first with: cargo build --release", file=sys.stderr)
        return 1
    print("This measures one temporary resolver, not MPV or the full app.")
    print("Your terminal echoes the URL; only share the summary block below.")
    url = input("YouTube video URL: ").strip()
    if not url:
        print("No URL supplied.", file=sys.stderr)
        return 1
    try:
        status, elapsed_ms, rss, pss, samples = measure(executable, url)
    except OSError:
        print("Could not start the resolver.", file=sys.stderr)
        return 1
    def value(number):
        return str(number) if number else "unavailable"
    print("RUSTY STANDALONE RESOLVER BEGIN")
    print(f"status={status} elapsed_ms={elapsed_ms} rss_peak_kib={value(rss)} "
          f"pss_peak_kib={value(pss)} samples={samples} quality_target=360p")
    print("RUSTY STANDALONE RESOLVER END")
    return 0 if status == "ok" else 1


if __name__ == "__main__":
    sys.exit(main())
