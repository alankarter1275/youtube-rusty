//! Experimental in-window libmpv surface. The GTK thread owns all GL calls.
use crate::player::mpv::ResolvedPlayback;
use gtk4::prelude::*;
use gtk4::{glib, Align, Box as GtkBox, Button, GLArea, Label, Orientation};
use mpv_engine::{EndReason, Engine, GlRenderOptions, PlaybackEvent, PropertyFormat, PropertyValue};
use std::ffi::{c_char, c_void, CString};
use std::cell::Cell;
use glib::object::ObjectType;
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;

#[link(name = "EGL")]
extern "C" {
    fn eglGetCurrentContext() -> *mut c_void;
    fn eglGetProcAddress(name: *const c_char) -> *mut c_void;
}
#[link(name = "GL")]
extern "C" {
    fn glXGetProcAddressARB(name: *const u8) -> *mut c_void;
    fn glGetIntegerv(name: u32, value: *mut i32);
    fn glGetString(name: u32) -> *const u8;
}

// Resolve the Wayland-only GTK symbol dynamically so GTK builds without the
// Wayland backend and X11 sessions continue to work without a hard dependency.
#[link(name = "dl")]
extern "C" { fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void; }

fn wayland_display(display: &gtk4::gdk::Display) -> Result<std::ptr::NonNull<c_void>, &'static str> {
    if display.type_().name() != "GdkWaylandDisplay" { return Err("not_wayland"); }
    // SAFETY: the runtime type check above proves the GDK display is a
    // Wayland display; dlsym is checked before calling the GTK C function.
    unsafe {
        let symbol = dlsym(ptr::null_mut(), b"gdk_wayland_display_get_wl_display\0".as_ptr().cast());
        if symbol.is_null() { return Err("symbol_unavailable"); }
        let get_display: unsafe extern "C" fn(*mut gtk4::gdk::ffi::GdkDisplay) -> *mut c_void = std::mem::transmute(symbol);
        std::ptr::NonNull::new(get_display(display.as_ptr())).ok_or("display_unavailable")
    }
}

// Avoid the known libva-wayland crash with common software GL renderers.
// This is a precaution, not a guarantee that hardware drivers are safe.
fn software_gl_renderer(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["llvmpipe", "softpipe", "swrast", "software rasterizer", "swiftshader"].iter().any(|part| name.contains(part))
}

fn native_display_for_experiment(display: &gtk4::gdk::Display) -> Result<std::ptr::NonNull<c_void>, &'static str> {
    let native = wayland_display(display)?;
    // SAFETY: GLArea's context is current and GL_RENDERER is a NUL-terminated
    // GL-owned string, valid for the duration of this call.
    let renderer = unsafe {
        let value = glGetString(0x1F01); // GL_RENDERER
        if value.is_null() { return Err("renderer_unknown"); }
        std::ffi::CStr::from_ptr(value.cast()).to_string_lossy().into_owned()
    };
    if software_gl_renderer(&renderer) { return Err("software_gl_fallback"); }
    Ok(native)
}

fn gl_proc_address(name: &str) -> *mut c_void {
    let Ok(name) = CString::new(name) else { return ptr::null_mut() };
    unsafe {
        let egl = !eglGetCurrentContext().is_null();
        let first = if egl { eglGetProcAddress(name.as_ptr()) } else { glXGetProcAddressARB(name.as_ptr().cast()) };
        if !first.is_null() { first } else if egl { glXGetProcAddressARB(name.as_ptr().cast()) } else { eglGetProcAddress(name.as_ptr()) }
    }
}

#[derive(Debug)]
pub enum EmbeddedEvent {
    Loaded,
    Position(f64),
    Duration(f64),
    Pause(bool),
    Ended,
    Error(String),
}

pub(crate) fn native_wayland_env_requested() -> bool {
    std::env::var_os("YOUTUBE_RUSTY_WAYLAND_DISPLAY").as_deref() == Some(std::ffi::OsStr::new("1"))
}

pub struct EmbeddedPlayer {
    pub root: GtkBox,
    pub close: Button,
    status: Label,
    engine: Arc<Engine>,
    native_display_status: Rc<Cell<&'static str>>,
    #[cfg(test)]
    rendered_frames: Rc<std::cell::Cell<u64>>,
}

impl EmbeddedPlayer {
    pub fn new(hwdec: bool, events: async_channel::Sender<EmbeddedEvent>) -> Result<Rc<Self>, String> {
        Self::new_with_audio(hwdec, events, cfg!(test), false, false)
    }

    pub fn new_shorts(hwdec: bool, native_wayland: bool, events: async_channel::Sender<EmbeddedEvent>) -> Result<Rc<Self>, String> {
        let requested = native_wayland || native_wayland_env_requested();
        Self::new_with_audio(hwdec, events, cfg!(test), requested, true)
    }

    pub(crate) fn new_with_audio(hwdec: bool, events: async_channel::Sender<EmbeddedEvent>, null_audio: bool, native_wayland: bool, portrait: bool) -> Result<Rc<Self>, String> {
        let builder = Engine::video()
            .property("config", "no")
            .property("ytdl", "no")
            .property("idle", "yes")
            .property("keep-open", "no")
            .property("hwdec", if hwdec { "auto-safe" } else { "no" });
        // Shorts loop in mpv itself: no network re-resolve or render teardown.
        let builder = if portrait { builder.property("loop-file", "inf") } else { builder };
        // Automated tests have no sound device; normal playback uses the user's output.
        let builder = if null_audio { builder.property("ao", "null") } else { builder };
        let engine = Arc::new(builder.build().map_err(|e| format!("Could not initialize embedded player: {e}"))?);
        for (name, format) in [("time-pos", PropertyFormat::Double), ("duration", PropertyFormat::Double), ("pause", PropertyFormat::Flag)] {
            engine.observe(name, format).map_err(|e| format!("Could not observe player state: {e}"))?;
        }

        let root = GtkBox::new(Orientation::Vertical, 0);
        if portrait {
            root.set_halign(Align::Fill);
            root.set_valign(Align::Fill);
            root.set_hexpand(true);
            root.set_vexpand(true);
            root.add_css_class("yr-shorts-video");
            root.set_overflow(gtk4::Overflow::Hidden);
        } else {
            root.set_halign(Align::End);
            root.set_valign(Align::Start);
            root.set_margin_top(12);
            root.set_margin_end(12);
            root.set_width_request(480);
            root.add_css_class("yr-embedded-player");
        }
        root.set_visible(false);
        let header = GtkBox::new(Orientation::Horizontal, 8);
        header.set_margin_start(10);
        header.set_margin_end(6);
        header.set_margin_top(4);
        header.set_margin_bottom(4);
        let status = Label::new(Some("In-window player · experimental"));
        status.set_hexpand(true);
        status.set_halign(Align::Start);
        status.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let back = Button::from_icon_name("media-seek-backward-symbolic");
        back.set_tooltip_text(Some("Back 10 seconds"));
        back.add_css_class("flat");
        let forward = Button::from_icon_name("media-seek-forward-symbolic");
        forward.set_tooltip_text(Some("Forward 10 seconds"));
        forward.add_css_class("flat");
        {
            let engine = engine.clone();
            back.connect_clicked(move |_| { let _ = engine.seek_relative(-10.0); });
        }
        {
            let engine = engine.clone();
            forward.connect_clicked(move |_| { let _ = engine.seek_relative(10.0); });
        }
        let close = Button::from_icon_name("window-close-symbolic");
        close.set_tooltip_text(Some("Stop and close player"));
        close.add_css_class("flat");
        header.append(&status);
        header.append(&back);
        header.append(&forward);
        header.append(&close);
        if !portrait { root.append(&header); }
        let area = GLArea::new();
        area.set_hexpand(true);
        area.set_vexpand(portrait);
        area.set_auto_render(false);
        if portrait {
            area.add_css_class("yr-shorts-screen");
            area.set_overflow(gtk4::Overflow::Hidden);
            root.append(&area);
        } else {
            area.set_size_request(480, 270);
            root.append(&area);
        }

        // Bounded notifications coalesce frames and never touch GTK from mpv threads.
        let native_display_status = Rc::new(Cell::new("not_attempted"));
        let (frames_tx, frames_rx) = async_channel::bounded::<()>(1);
        let (wake_tx, wake_rx) = async_channel::bounded::<()>(1);
        engine.set_wakeup_callback(move || { let _ = wake_tx.try_send(()); });
        {
            let engine = engine.clone();
            let events = events.clone();
            let native_display_status = native_display_status.clone();
            // A strong GDK display reference is held by the signal closure for
            // at least as long as the GLArea and its render context exist.
            let display = area.display();
            area.connect_realize(move |area| {
                area.make_current();
                if let Some(err) = area.error() {
                    let _ = events.try_send(EmbeddedEvent::Error(format!("OpenGL unavailable: {err}")));
                    return;
                }
                let requested = native_wayland && hwdec;
                let native = if requested {
                    match native_display_for_experiment(&display) {
                        Ok(display) => Some(display),
                        Err(reason) => { native_display_status.set(reason); None }
                    }
                } else { native_display_status.set("disabled"); None };
                let attach = |native: Option<std::ptr::NonNull<c_void>>| {
                    let frames = frames_tx.clone();
                    let options = GlRenderOptions::default();
                    // SAFETY: `display` is held strongly until after unrealize
                    // detaches mpv; GTK's display belongs to this GLArea.
                    let options = if let Some(native) = native { unsafe { options.wayland_display(native) } } else { options };
                    // SAFETY: GTK made this GLArea's context current; render
                    // and teardown use the same context on the GTK thread.
                    unsafe { engine.attach_gl_render(Box::new(gl_proc_address), options, move || { let _ = frames.try_send(()); }) }
                };
                let mut result = attach(native);
                if native.is_some() {
                    if result.is_ok() { native_display_status.set("attached"); }
                    else {
                        native_display_status.set("attach_failed_fallback");
                        result = attach(None);
                    }
                }
                if let Err(err) = result {
                    let _ = events.try_send(EmbeddedEvent::Error(format!("Could not initialize video rendering: {err}")));
                }
            });
        }

        #[cfg(test)]
        let rendered_frames = Rc::new(std::cell::Cell::new(0u64));
        {
            let engine = engine.clone();
            let events = events.clone();
            #[cfg(test)]
            let rendered_frames = rendered_frames.clone();
            area.connect_render(move |area, _| {
                if engine.attached_render().is_none() { return glib::Propagation::Stop; }
                let mut fbo = 0;
                // GTK has made the area's GL context and framebuffer current.
                unsafe { glGetIntegerv(0x8CA6, &mut fbo); } // GL_DRAW_FRAMEBUFFER_BINDING
                let scale = area.scale_factor();
                match engine.render_gl(fbo, area.width() * scale, area.height() * scale, true) {
                    Err(err) => { let _ = events.try_send(EmbeddedEvent::Error(format!("Video rendering failed: {err}"))); }
                    Ok(()) => {
                        #[cfg(test)]
                        rendered_frames.set(rendered_frames.get() + 1);
                    }
                }
                glib::Propagation::Stop
            });
        }
        {
            let engine = engine.clone();
            area.connect_unrealize(move |area| {
                area.make_current();
                engine.detach_render();
            });
        }
        let weak_area = area.downgrade();
        glib::spawn_future_local(async move {
            while frames_rx.recv().await.is_ok() {
                let Some(area) = weak_area.upgrade() else { break };
                area.queue_render();
            }
        });
        let weak_engine = Arc::downgrade(&engine);
        glib::spawn_future_local(async move {
            while wake_rx.recv().await.is_ok() {
                let Some(engine) = weak_engine.upgrade() else { break };
                for event in engine.pump_events() {
                    let event = match event {
                        PlaybackEvent::Loaded => Some(EmbeddedEvent::Loaded),
                        PlaybackEvent::Ended { reason: EndReason::Eof } => Some(EmbeddedEvent::Ended),
                        PlaybackEvent::Failed { .. } => Some(EmbeddedEvent::Error("The in-window player could not play this stream.".into())),
                        PlaybackEvent::PropertyChanged { name, value, .. } => match (name.as_str(), value) {
                            ("time-pos", PropertyValue::Double(v)) => Some(EmbeddedEvent::Position(v)),
                            ("duration", PropertyValue::Double(v)) => Some(EmbeddedEvent::Duration(v)),
                            ("pause", PropertyValue::Flag(v)) => Some(EmbeddedEvent::Pause(v)),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(event) = event { let _ = events.send(event).await; }
                }
            }
        });
        Ok(Rc::new(Self { root, close, status, engine, native_display_status,
            #[cfg(test)] rendered_frames,
        }))
    }

    pub(crate) fn test_native_display_status(&self) -> &'static str { self.native_display_status.get() }
    pub(crate) fn test_property_string(&self, name: &str) -> Option<String> {
        self.engine.get_property::<String>(name).ok()
    }
    pub(crate) fn test_property_i64(&self, name: &str) -> Option<i64> {
        self.engine.get_property::<i64>(name).ok()
    }
    pub(crate) fn test_volume(&self, volume: f64) {
        let _ = self.engine.set_volume(volume);
    }

    pub fn set_status(&self, text: &str) { self.status.set_text(text); }
    pub fn stop(&self) { let _ = self.engine.stop(); self.root.set_visible(false); }
    pub fn toggle_pause(&self) { let _ = self.engine.set_paused(!self.engine.is_paused()); }
    pub fn is_paused(&self) -> bool { self.engine.is_paused() }
    pub fn seek_absolute(&self, seconds: f64) { let _ = self.engine.seek_absolute(seconds); }
    pub fn set_hwdec(&self, enabled: bool) { let _ = self.engine.set_property("hwdec", if enabled { "auto-safe" } else { "no" }); }
    pub fn load(&self, stream: &ResolvedPlayback) -> Result<(), String> {
        // Reapply per-item headers and video selection; never retain the last item's values.
        for (key, value) in [("user-agent", stream.user_agent.as_str()), ("referrer", stream.referer.as_str()), ("vid", if stream.is_audio_only { "no" } else { "auto" })] {
            self.engine.set_property(key, value).map_err(|e| format!("Could not configure embedded player: {e}"))?;
        }
        self.engine.set_paused(false).map_err(|e| e.to_string())?;
        self.engine.load_when_ready(&stream.to_loadfile_url()).map_err(|e| format!("Could not load stream: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn common_software_renderers_are_detected() {
        assert!(software_gl_renderer("llvmpipe (LLVM 15.0, 256 bits)"));
        assert!(software_gl_renderer("Mesa Software Rasterizer"));
        assert!(!software_gl_renderer("Mesa Intel(R) UHD Graphics 605"));
    }

    #[test]
    #[ignore = "requires Xvfb, GL, ffmpeg and libmpv"]
    fn embedded_player_renders_and_tears_down_local_video() {
        gtk4::init().unwrap();
        let path = std::env::temp_dir().join(format!("rusty-embed-{}.mkv", std::process::id()));
        let status = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=red:s=160x90:r=10:d=3", "-c:v", "mpeg4"])
            .arg(&path).status().expect("ffmpeg must be installed");
        assert!(status.success());
        let audio_path = path.with_extension("wav");
        let status = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=8000:duration=3"])
            .arg(&audio_path).status().expect("ffmpeg must be installed");
        assert!(status.success());
        let (tx, rx) = async_channel::unbounded();
        let player = EmbeddedPlayer::new(false, tx).unwrap();
        let window = gtk4::Window::new();
        window.set_default_size(500, 320);
        window.set_child(Some(&player.root));
        player.root.set_visible(true);
        window.present();
        let stream = ResolvedPlayback { primary_url: path.to_string_lossy().into_owned(), audio_url: Some(audio_path.to_string_lossy().into_owned()),
            user_agent: "test".into(), referer: String::new(), is_audio_only: false,
            duration_secs: Some(3), title: "local test".into(), ytdl_json: None };
        player.load(&stream).unwrap();
        let context = glib::MainContext::default();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut loaded = false;
        while Instant::now() < deadline && !(loaded && player.rendered_frames.get() > 0) {
            while context.pending() { context.iteration(false); }
            while let Ok(event) = rx.try_recv() {
                match event {
                    EmbeddedEvent::Loaded => loaded = true,
                    EmbeddedEvent::Error(error) => panic!("embedded playback: {error}"),
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(loaded, "local video must load");
        assert!(player.rendered_frames.get() > 0, "GLArea must render frames");
        assert!(player.engine.get_property::<i64>("width").unwrap_or(0) > 0, "video must decode");
        assert!(player.engine.get_property::<i64>("track-list/count").unwrap_or(0) >= 2, "separate audio and video must both load");
        player.toggle_pause();
        player.stop();
        window.close();
        while context.pending() { context.iteration(false); }
        assert!(player.engine.attached_render().is_none(), "render context must detach before engine teardown");
        drop(player);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(audio_path);
    }
    #[test]
    #[ignore = "requires Xvfb, GL, ffmpeg and libmpv"]
    fn shorts_players_can_replace_and_teardown_without_stale_eof() {
        gtk4::init().unwrap();
        let path = std::env::temp_dir().join(format!("rusty-shorts-{}.mkv", std::process::id()));
        assert!(std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=blue:s=90x160:r=10:d=5", "-c:v", "mpeg4"])
            .arg(&path).status().unwrap().success());
        let stream = ResolvedPlayback { primary_url: path.to_string_lossy().into_owned(), audio_url: None,
            user_agent: "test".into(), referer: String::new(), is_audio_only: false,
            duration_secs: Some(5), title: "local short".into(), ytdl_json: None };
        let window = gtk4::Window::new();
        window.set_default_size(500, 600);
        let overlay = gtk4::Overlay::new();
        window.set_child(Some(&overlay));
        window.present();
        let context = glib::MainContext::default();
        for item in 0..2 {
            let (tx, rx) = async_channel::unbounded();
            let player = EmbeddedPlayer::new_shorts(false, false, tx).unwrap();
            assert!(player.root.has_css_class("yr-shorts-video"));
            overlay.add_overlay(&player.root);
            player.root.set_visible(true);
            player.load(&stream).unwrap();
            let deadline = Instant::now() + Duration::from_secs(20);
            let (mut loaded, mut ended, mut reached_end, mut looped) = (false, false, false, false);
            while Instant::now() < deadline && !(loaded && player.rendered_frames.get() > 0 && (item == 0 || looped)) {
                while context.pending() { context.iteration(false); }
                while let Ok(event) = rx.try_recv() {
                    match event {
                        EmbeddedEvent::Loaded => loaded = true,
                        EmbeddedEvent::Ended => ended = true,
                        EmbeddedEvent::Position(pos) if item == 1 => {
                            if pos > 3.0 { reached_end = true; }
                            if reached_end && pos < 1.0 { looped = true; }
                        }
                        EmbeddedEvent::Error(error) => panic!("short playback: {error}"),
                        _ => {}
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(loaded && player.rendered_frames.get() > 0);
            assert!(!ended, "Shorts should loop without delivering EOF");
            if item == 1 { assert!(looped, "the second Short must loop"); }
            player.stop();
            overlay.remove_overlay(&player.root);
            while context.pending() { context.iteration(false); }
            assert!(player.engine.attached_render().is_none(), "old GL context must detach before replacement");
        }
        window.close();
        while context.pending() { context.iteration(false); }
        let _ = std::fs::remove_file(path);
    }

}
