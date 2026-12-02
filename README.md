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
particular this prototype does not yet pass the native Wayland display to libmpv,
so Intel systems may use a copy-back or software path. If initialization fails,
restart without the opt-in variable to return to the regular player. This does
not change or delete settings, playlists, history or saved videos.
