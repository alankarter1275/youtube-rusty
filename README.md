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
sudo pacman -S rust cargo gtk4 libadwaita mpv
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

## Performance diagnostics

Optional terminal measurements for troubleshooting are described in [docs/diagnostics.md](docs/diagnostics.md).

## Experimental in-window player (Linux)

The existing external MPV player remains the default. Quit any running Rusty
instance first. An opt-in prototype can show video in Rusty's main window using
libmpv and GTK's GLArea:

```fish
# Arch: mpv, gtk4, libadwaita, Rust and Mesa/EGL development files must be installed.
env YOUTUBE_RUSTY_EMBEDDED_PLAYER=1 cargo run --release --features embedded-player
```

Leave out the environment variable (or the feature) to use the external player.
The prototype supports play/pause and queue navigation via Rusty's player card,
plus 10-second seek buttons. At the end of a video, use Next to continue; it does
not yet provide MPV scripts/quality-menu, automatic queue advance or full parity.
It uses Rusty's configured default/per-video quality and hardware-decoding switch.
It does not load the user's mpv config or scripts. GL/EGL and libmpv development
libraries are needed at build time; libmpv and a working OpenGL setup are needed
at runtime. Hardware decoding and efficient GPU interop are not guaranteed: in
particular the default prototype does not pass the native Wayland display to
libmpv, so Intel systems may use a copy-back or software path. If initialization fails,
restart without the opt-in variable to return to the regular player. This does
not change or delete settings, playlists, history or saved videos.

### Experimental Shorts in the main window

On Linux, close Rusty and launch this **separate opt-in** prototype:

```fish
env YOUTUBE_RUSTY_SHORTS_PLAYER=1 YOUTUBE_RUSTY_WAYLAND_DISPLAY=1 cargo run --release --features embedded-player
```

Explicit Shorts queues play in a portrait panel to the right of the browsing
area, or fill the content area on narrow windows. Ordinary videos remain in
external MPV and the floating player card is hidden while Shorts are open.
Shorts loop until you scroll down/up over the video (or swipe up/down on a
touchscreen); click or tap the video to pause or resume. While paused, drag the
progress bar at the bottom to seek. The close button appears on hover; with
video focused, Space pauses, Up/Down change Shorts, and Escape closes the panel.
Click the channel's photo or name to browse its Shorts; on narrow windows this
closes the player to make room. The dock slides in beside the browsing area. Each touchpad scroll gesture moves
one Short with a vertical transition; the next video can still need time to load.
Transitions follow GTK's system animation preference.
Selecting a normal video stops the Short and opens external MPV. If an
ordinary video is added to a Shorts queue, the queue switches to external MPV
rather than guessing its type. The prototype falls back to external MPV after
a reported initialization or playback error; turning off the variables returns
to the default external player. It does not delete user data; normal history
settings still apply.

**Risk:** the native Wayland option is experimental. It improved one Intel
machine, but crashed in libva-wayland on a headless software-rendering CI
setup. Common software renderers are guarded, not all driver/compositor
combinations. A native crash or graphics hang cannot be caught by Rusty, and
could close the app; save other work before trying. Omit
`YOUTUBE_RUSTY_WAYLAND_DISPLAY=1` to use the older, potentially slower embedded
rendering path. External MPV continues to be available by omitting the Shorts
variable, and user settings, history and playlists are not deleted.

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
native path in the explicitly opted-in Shorts prototype described above; it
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
