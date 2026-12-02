# Private libmpv wrapper patches

Rusty's opt-in Linux in-window player uses private copies of:

- `mpv-engine` v0.2.1 (https://github.com/ophymx/mpv-engine/tree/v0.2.1),
  MIT OR Apache-2.0, license texts in `mpv-engine/`.
- `rsmpv` v0.2.1 (https://github.com/ophymx/rsmpv/tree/v0.2.1),
  MIT OR Apache-2.0, license texts in `rsmpv/`.

They are scoped to Rusty's current OpenGL usage; these manifests deliberately
omit unrelated optional exported-frame and example dependencies. The only
functional patches add a documented, unsafe Wayland-display parameter to the
OpenGL render constructor. Rusty keeps the owning GTK display alive and frees
the render context while its GL context is current. This exists because those
upstream versions do not yet expose MPV_RENDER_PARAM_WL_DISPLAY. Prefer an
upstream-supported equivalent and remove these private copies when feasible.
`rsmpv-sys` remains the unmodified crates.io package under its ISC license.
