# YouTube Rusty (`youtube-rusty`)

A fast, lightweight desktop YouTube app for Linux, built with **Rust**, **GTK4**, **Libadwaita**, **RustyPipe**, and **MPV** — with zero Python or `yt-dlp` dependency.

## Features
- **Instant Direct Playback (No `yt-dlp`)**: Resolves direct video and audio streams natively in Rust (`--ytdl=no`), preferring lightweight codecs (`H.264` / `VP9` over `AV1`) so videos open quickly even on modest hardware.
- **Desktop Mouse Controls**:
  - **Single-click** any card to select/highlight it (`Enter` plays the selected card).
  - **Double-click** any card to play immediately in `mpv`.
  - **Right-click** any card to open the Video Details popup (quality selector, Queue, Playlist +, Watch later, Copy link, Download).
- **Complete Search Experience**:
  - Live YouTube search suggestions while typing + saved Search History (remove individual items or clear all).
  - Filter by **All**, **Videos**, **Channels**, or **Playlists**, plus upload date, duration, and sort order.
  - Paste any YouTube video, channel, or playlist link directly into the search bar to open it right away.
- **Playlists & Subscriptions**:
  - Create playlists, save your current playing queue, save YouTube playlists, rename/delete playlists, reorder tracks, and **Play all** or **Shuffle** from the left sidebar.
  - Subscribe to channels from search results or channel pages and browse their latest uploads in **Subscriptions**.
- **Bandwidth-Friendly Infinite Scroll**: Clean hidden scrollbars with automatic loading only when scrolling near the bottom of a list.
- **Pure-Rust Downloads**: Save videos and audio directly to your `Downloads` folder (`ffmpeg` optional for lossless HD remuxing).
- **Customizable Look**: Warm Kalam dark theme by default, with Light/System mode and Terracotta, Forest, Plum, and Teal accent colors in Preferences.

## Install Requirements

### Arch Linux
```bash
sudo pacman -S rust cargo gtk4 libadwaita mpv mesa libglvnd pkgconf
```
*(Optional: install `ffmpeg` if you want 720p/1080p downloads combined automatically.)*

## How to Run
```bash
cargo run --release
```

## Controls & Shortcuts
- **Single-click card**: Highlight / select
- **Double-click** or **`Enter`**: Play in MPV
- **Right-click card**: Open video details & options
- **`/`** or **`Ctrl + F`**: Jump to the search bar
- **`Up` / `Down`**: Move through search history & live suggestions
- **`Esc`**: Close dropdowns or leave the search bar
- **`Alt + Left`**: Go back
- **`Space`**: Pause or resume when the player card is selected

## Experimental standalone external MPV (Linux)

In **Preferences → Playback**, enable **Keep MPV playing after closing Rusty**,
then start a new external playback session. When you close Rusty, MPV continues
playing the queue it has already received and exits at the end of that queue.
If a queue is still being handed to MPV, Rusty asks you to wait before closing.
The default is off; disabling it restores the usual behavior on the next external
session. In-window Shorts are unaffected.

While Rusty's window is open, its existing resolver and in-memory cache handle
MPV's requests. On close, Rusty hands resolution over to MPV, which starts a
short-lived instance of Rusty's resolver executable for each subsequent YouTube
video or quality switch; no Rusty window or permanent resolver process is needed.
This uses RustyPipe, not yt-dlp, but it means additional processes and temporary
memory use during resolution, and switching videos may take longer because the
in-memory stream cache is not retained between helpers. Keep the Rusty executable
available at the same path until playback ends. You may continue using MPV's own
controls and scripts. Once Rusty closes, it cannot update history or controls,
and reopening Rusty does not reconnect to the existing MPV.

For remote playlists, Rusty normally fetches more pages as playback advances.
After it closes, **only items already transferred to MPV can play**; later pages
are not fetched. Adding, removing or changing the queue from Rusty immediately
before closing may not finish transferring. Keep Rusty open if you need the full
remote playlist or live queue editing. The experiment doesn't guarantee every
MPV script or custom player command is compatible. Its temporary session files
are removed on normal MPV exit; a crash or forced kill can leave them under
`$XDG_RUNTIME_DIR` (or `/tmp`); an interrupted resolver may also leave a
private temporary cache directory under `/tmp`.

### Measure the temporary resolver

After `cargo build --release`, run `python3 tests/measure_standalone_resolver.py`
and enter a public video URL. Share only the summary block, not the terminal's
input echo. The one-shot report measures resolver peak RSS/PSS and elapsed time;
it does not measure MPV, the full app, or playback smoothness. Results vary with
network, cache and video, and sampling can miss short peaks.

## Performance diagnostics

Optional terminal measurements for troubleshooting are described in [docs/diagnostics.md](docs/diagnostics.md).

## Shorts playback

On Linux, Shorts play in Rusty's window by default. In **Preferences → Playback**,
turn off **Play Shorts in Rusty** to use external MPV instead. The change takes
effect when selecting a video or manually changing to another Short; it does
not interrupt the current Short. Existing settings, history and playlists are
preserved. Ordinary videos still open in external MPV.

The default build needs libmpv and OpenGL/EGL development libraries (on Debian or
Ubuntu: `libmpv-dev`, `libegl-dev`, `libgl-dev`, in addition to GTK4 and
Libadwaita development packages). At runtime, libmpv and working OpenGL are
required. An external-only build is available with
`cargo run --release --no-default-features`; its in-window setting is disabled.

Explicit Shorts queues play in a portrait panel to the right of browsing, or
fill the content area on narrow windows. The floating player card is hidden
while Shorts are open. Shorts loop until you scroll down/up over the video (or
swipe up/down on a touchscreen); click or tap to pause or resume. While paused,
drag the bottom progress bar to seek. The close button appears on hover; with
video focused, Space pauses, Up/Down change Shorts, and Escape closes the panel.
Click the channel's photo or name to browse its Shorts; on narrow windows this
closes the player to make room. Each touchpad scroll gesture moves one Short
with a vertical transition; the next video can still need time to load.
Transitions follow GTK's system animation preference. If a normal video is added
to a Shorts queue, the queue switches to external MPV. Reported initialization
or playback errors also fall back to external MPV.

### Experimental native Wayland acceleration

**Preferences → Playback → Experimental native Wayland video** is off by default.
On compatible hardware it may improve in-window Shorts performance; turn it on
and select the next Short to try it. It requires Wayland and hardware decoding.
**Risk:** this path improved one Intel machine, but crashed in libva-wayland
on a headless software-rendering setup. Common software renderers are guarded,
but other driver/compositor combinations can crash or hang Rusty; native
crashes cannot be caught by the fallback. Save other work before trying it.
Turn the setting off to return to the potentially slower, safer rendering path.
The `YOUTUBE_RUSTY_WAYLAND_DISPLAY=1` environment variable also forces this
experiment for Shorts and the separate comparison test; remove it to disable the
experiment via the setting. Neither path guarantees hardware decoding or
zero-copy.

### Experimental general in-window player

The older general-video prototype remains available via
`YOUTUBE_RUSTY_EMBEDDED_PLAYER=1 cargo run --release`. To use it for ordinary
videos, first turn off **Play Shorts in Rusty**. The Shorts preference still
takes precedence: when off, Shorts use external MPV even with this variable set.
This prototype lacks full external-MPV parity and does not load user MPV config
or scripts. Remove the variable to use external MPV for ordinary videos.

### One-shot playback comparison

With the optional in-window player dependencies installed, close any running
Rusty or MPV playback and start the **separate test**, not the regular app:

```fish
cargo run --release --features embedded-player -- --player-test
```

To **experiment** with passing GTK's native Wayland display to libmpv in
this test only, use this instead (Fish syntax):

```fish
env YOUTUBE_RUSTY_WAYLAND_DISPLAY=1 cargo run --release --features embedded-player -- --player-test
```

This is unproven and may crash with some drivers or compositors: a headless
software-rendering CI session crashed inside libva-wayland during testing.
The separate test process now avoids this path on common software GL renderers,
but this safeguard cannot guarantee safety on hardware. Close other work first. If it causes
trouble, omit the variable and restart. It doesn't change saved data or the
normal external player. The summary reports `wayland_display=attached` if the
parameter was accepted, `disabled` if not requested, or a fallback reason
such as `not_wayland`, `software_gl_fallback`, or `attach_failed_fallback`.
Acceptance does **not** prove hardware decoding, zero-copy, or improved
performance. On non-Wayland GTK backends, recognized software renderers, or
an ordinary initialization error, the test falls back to the old render path;
it cannot recover from a native driver crash. The variable also enables the
native path for in-window Shorts described above; it
does not affect the older general in-window player or external MPV.

Choose either a local video file (preferably longer than 20 seconds) or a
YouTube video, then choose which player runs first. The test plays the same
source for up to 20 seconds in each player; keep both test windows visible and
don't interact with them. YouTube is resolved **once**, using a 360p target,
and both players reuse the selected streams. Resolution time is printed
separately. For a better comparison, repeat with the reverse order; filesystem
and network caches, expired URLs, other apps and thermal effects can affect it. The test's sampling and GTK
main-loop polling also introduce some overhead.

Only copy the block between `RUSTY PLAYER TEST BEGIN` and `END`: the terminal
normally echoes your input, which can include a private path or URL. The
summary itself uses fixed labels and does not print paths, video IDs or titles.
Other terminal messages from Cargo, GTK, drivers or the operating system are
outside this guarantee; review everything before sharing. No settings or saved
videos are modified. The temporary test directory is removed on normal exit;
forced termination can leave it behind under the system temporary directory.

The test deliberately disables user MPV configuration and scripts for both
players, uses `hwdec=auto-safe` and 25% volume, and runs a **minimal test host**,
not Rusty's full browsing UI. It therefore doesn't measure normal user scripts,
full-app memory or browsing responsiveness. `load_ms` includes player setup
until MPV reports file loaded; it is **not** a first-visible-frame measurement.
CPU percentage is relative to one logical core. PSS apportions shared memory
but excludes GPU allocations and other processes, and may be unavailable due
to permissions. MPV reports the active hardware decoder, but that alone does not
prove zero-copy rendering. Drop counters are differences over the sample period,
not a complete picture of smoothness. Missing readings are `unavailable`;
`ended_early` and other non-`ok` statuses make comparisons unreliable.
