# Deferred: GPUI prototype for Rusty

**Status: Backburner.** Return to this only after addressing the current external MPV / ModernZ `yt-dlp` process and playlist memory-growth investigation. This is a proposed experiment, not an approved migration.

## Why explore it?

The user likes Quiet.md's visual polish, responsiveness, fluid animation and sub-200 MB reported memory use on their laptop, although its startup takes tens of seconds. Quiet.md uses GPUI. A notes application and a video application are different workloads, so neither its memory use nor startup time predicts Rusty's results. GPUI is pre-1.0 and its APIs can change.

## Phase 1: Separate browsing prototype

Build a standalone GPUI test app alongside, not in place of, the existing GTK4/Libadwaita app. Do not read or change the user's Rusty settings, playlists, history or other data.

- Mock Rusty's sidebar, search bar and scrollable grid of thumbnail cards with local sample data and images; optionally filter the samples through search.
- Keep Rusty's warm Kalam identity while exploring the clean, responsive feel the user likes in Quiet.md. Include restrained hover/transition animation, responsive resizing and touchpad scrolling.
- Run on the user's Arch Linux / SwayFX Wayland laptop; see `docs/hardware-profile.md` for the hardware context.
- Compare first/cold and repeat/warm startup, idle memory, memory after scrolling, responsiveness, resizing and the subjective feel against current Rusty under as comparable a workload as practical. Record the measurement method and distinguish RSS/PSS; do not treat results as a full-app benchmark.
- Ask the user whether the look and feel justify proceeding; no migration unless they approve.

## Phase 2: Embedded video feasibility, only if Phase 1 is promising

In a separate experiment, play one local video within a GPUI panel with an overlay and basic click/scroll interaction. Evaluate native Wayland, hardware decoding, CPU, memory, smoothness, resize and lifecycle handling on the user's machine. Avoid assuming GPU acceleration or an efficient zero-copy path without evidence. Do not change or replace the existing Shorts player.

## Decision

Only after both experiments, discuss whether a staged UI port is worthwhile. Reuse the existing Rust backend and data where feasible, preserve the external MPV option and all existing features, and keep the working app available. A new UI framework alone is not expected to solve external MPV configuration/scripts or memory growth.

## Current priority and next step

The user observed external MPV RSS rising from roughly 270 MiB to 486 MiB after changing videos. With `mpv --no-config`, it was about 280 MiB after 7–8 changes, and the brief `yt-dlp` process disappeared. An independent read-only inspection identified ModernZ's `download_button=yes` file-size lookup as a likely source of `yt-dlp`; other memory causes remain unproven. The user has **not yet made the suggested configuration changes**. Resume discussion/testing there first, making one reversible change at a time. Rusty explicitly passes `--hwdec=auto-safe` when its hardware-decoding setting is enabled, even with `--no-config`.
