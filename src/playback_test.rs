//! Explicit one-shot playback comparison. Never logs source identifiers or paths.
//! The two runs use a minimal GTK test window, not Rusty's full browsing UI.
use crate::backend::engine::Engine;
use crate::backend::models::looks_like_youtube_url;
use crate::player::mpv::{Quality, ResolvedPlayback};
use crate::player::mpv_ipc::extract_youtube_id;
use crate::ui::embedded_player::{EmbeddedEvent, EmbeddedPlayer};
use gtk4::prelude::*;
use gtk4::{glib, Window};
use serde_json::{json, Value};
use std::io::{self, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_SECONDS: u64 = 20;
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);

struct PrivateDir(PathBuf);
impl PrivateDir {
    fn new() -> Result<Self, &'static str> {
        let base = std::env::temp_dir();
        for attempt in 0..20u64 {
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
            let path = base.join(format!("rusty-player-test-{}-{stamp}-{attempt}", std::process::id()));
            match std::fs::DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err("Cannot create a private temporary directory."),
            }
        }
        Err("Cannot create a private temporary directory.")
    }
}
impl Drop for PrivateDir {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn prompt(text: &str) -> Result<String, &'static str> {
    print!("{text}");
    io::stdout().flush().map_err(|_| "Cannot write to terminal.")?;
    let mut s = String::new();
    if io::stdin().read_line(&mut s).map_err(|_| "Cannot read from terminal.")? == 0 {
        return Err("No input received.");
    }
    Ok(s.trim().to_string())
}

fn safe_id(input: &str) -> Option<String> {
    if !looks_like_youtube_url(input) { return None; }
    let id = extract_youtube_id(input)?;
    if id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') { Some(id) } else { None }
}

fn local_stream(input: &str) -> Result<ResolvedPlayback, &'static str> {
    let path = std::fs::canonicalize(input).map_err(|_| "Local video cannot be opened.")?;
    if !path.is_file() { return Err("Choose a local video file, not a directory."); }
    let path = path.to_str().ok_or("The local path is not valid UTF-8.")?;
    Ok(ResolvedPlayback { primary_url: path.into(), audio_url: None, user_agent: "RustyPlayerTest".into(),
        referer: String::new(), is_audio_only: false, duration_secs: None, title: String::new(), ytdl_json: None })
}

#[derive(Default, Clone, Copy)]
struct Sample { rss: Option<u64>, pss: Option<u64>, ticks: Option<u64> }
fn named_number(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name != key { return None; }
        value.split_whitespace().next()?.parse().ok()
    })
}
fn cpu_ticks(stat: &str) -> Option<u64> {
    let fields: Vec<_> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some(fields.get(11)?.parse::<u64>().ok()?.saturating_add(fields.get(12)?.parse::<u64>().ok()?))
}
fn sample(pid: u32) -> Sample {
    let root = format!("/proc/{pid}");
    let status = std::fs::read_to_string(format!("{root}/status")).unwrap_or_default();
    let stat = std::fs::read_to_string(format!("{root}/stat")).unwrap_or_default();
    let smaps = std::fs::read_to_string(format!("{root}/smaps_rollup")).unwrap_or_default();
    Sample { rss: named_number(&status, "VmRSS"), pss: named_number(&smaps, "Pss"), ticks: cpu_ticks(&stat) }
}
extern "C" { fn sysconf(name: std::os::raw::c_int) -> std::os::raw::c_long; }
fn tick_rate() -> Option<f64> {
    // Linux/glibc and Linux/musl both define _SC_CLK_TCK as 2.
    let value = unsafe { sysconf(2) };
    (value > 0).then_some(value as f64)
}
#[derive(Default)]
struct Aggregate {
    first: Option<(Instant, Sample)>, last: Option<(Instant, Sample)>,
    rss_sum: u128, rss_count: u64, pss_sum: u128, pss_count: u64,
}
impl Aggregate {
    fn add(&mut self, sample: Sample) {
        let now = Instant::now();
        if self.first.is_none() { self.first = Some((now, sample)); }
        self.last = Some((now, sample));
        if let Some(n) = sample.rss { self.rss_sum += n as u128; self.rss_count += 1; }
        if let Some(n) = sample.pss { self.pss_sum += n as u128; self.pss_count += 1; }
    }
    fn cpu(&self) -> Option<f64> {
        let ((start, first), (end, last)) = (self.first?, self.last?);
        let elapsed = end.duration_since(start).as_secs_f64();
        if elapsed <= 0.0 { return None; }
        Some(last.ticks?.checked_sub(first.ticks?)? as f64 * 100.0 / (tick_rate()? * elapsed))
    }
    fn rss(&self) -> Option<u64> { (self.rss_count > 0).then(|| (self.rss_sum / self.rss_count as u128) as u64) }
    fn pss(&self) -> Option<u64> { (self.pss_count > 0).then(|| (self.pss_sum / self.pss_count as u128) as u64) }
}
fn fmt_num(v: Option<u64>) -> String { v.map(|v| v.to_string()).unwrap_or_else(|| "unavailable".into()) }
fn fmt_cpu(v: Option<f64>) -> String { v.map(|v| format!("{v:.1}")).unwrap_or_else(|| "unavailable".into()) }
// Only fixed, known playback labels are printable; arbitrary stream data is not.
fn codec_name(v: Option<String>) -> String {
    match v.as_deref() {
        None | Some("") => "unavailable",
        Some("h264") => "h264", Some("hevc") => "hevc", Some("vp9") => "vp9",
        Some("vp8") => "vp8", Some("av1") => "av1", Some("mpeg4") => "mpeg4",
        Some("mpeg2video") => "mpeg2video", Some("mjpeg") => "mjpeg", Some("theora") => "theora",
        _ => "other",
    }.into()
}
fn hwdec_name(v: Option<String>) -> String {
    match v.as_deref() {
        None | Some("") => "unavailable", Some("no") => "no", Some("vaapi") => "vaapi",
        Some("vaapi-copy") => "vaapi-copy", Some("vdpau") => "vdpau", Some("vdpau-copy") => "vdpau-copy",
        Some("vulkan") => "vulkan", Some("vulkan-copy") => "vulkan-copy", Some("nvdec") => "nvdec",
        Some("nvdec-copy") => "nvdec-copy", Some("cuda") => "cuda", Some("cuda-copy") => "cuda-copy",
        Some("drm") => "drm", Some("drm-copy") => "drm-copy", _ => "other",
    }.into()
}
#[derive(Default)]
struct Report {
    status: &'static str,
    load_ms: Option<u64>, measured_ms: u64,
    width: Option<u64>, height: Option<u64>, codec: String, hwdec: String,
    decoder_drop: Option<u64>, render_drop: Option<u64>,
    native_display: &'static str,
    host: Aggregate, child: Option<Aggregate>,
}
impl Report {
    fn print(&self, name: &str) {
        println!("mode={name} status={} load_ms={} measured_ms={} resolution={}x{} codec={} hwdec_current={} decoder_drops_delta={} vo_drops_delta={}",
            self.status, fmt_num(self.load_ms), self.measured_ms, fmt_num(self.width), fmt_num(self.height),
            self.codec, self.hwdec, fmt_num(self.decoder_drop), fmt_num(self.render_drop));
        if name == "embedded" { println!("mode=embedded wayland_display={}", self.native_display); }
        println!("mode={name} process=test_host cpu_one_core_pct={} rss_mean_kib={} pss_mean_kib={} rss_samples={} pss_samples={}",
            fmt_cpu(self.host.cpu()), fmt_num(self.host.rss()), fmt_num(self.host.pss()), self.host.rss_count, self.host.pss_count);
        if let Some(child) = &self.child {
            println!("mode={name} process=external_mpv cpu_one_core_pct={} rss_mean_kib={} pss_mean_kib={} rss_samples={} pss_samples={}",
                fmt_cpu(child.cpu()), fmt_num(child.rss()), fmt_num(child.pss()), child.rss_count, child.pss_count);
        }
    }
}
fn nonnegative(v: Option<i64>) -> Option<u64> { v.and_then(|v| u64::try_from(v).ok()) }
fn delta(start: Option<i64>, end: Option<i64>) -> Option<u64> { nonnegative(end?.checked_sub(start?)) }
fn context_drain() {
    let context = glib::MainContext::default();
    // Bound work so continuous video updates cannot starve the timing loop.
    for _ in 0..100 { if !context.pending() { break; } context.iteration(false); }
}

fn embedded(stream: &ResolvedPlayback, seconds: u64, null_audio: bool) -> Result<Report, &'static str> {
    let start = Instant::now();
    let (tx, rx) = async_channel::unbounded();
    let player = EmbeddedPlayer::new_with_audio(true, tx, null_audio, crate::ui::embedded_player::native_wayland_env_requested(), false).map_err(|_| "embedded_init_failed")?;
    player.test_volume(25.0);
    let window = Window::new();
    window.set_title(Some("Rusty playback test — in-window"));
    window.set_default_size(500, 320);
    window.set_child(Some(&player.root));
    player.root.set_visible(true);
    window.present();
    if player.load(stream).is_err() {
        player.stop(); window.close(); context_drain();
        return Err("embedded_load_failed");
    }
    let deadline = Instant::now() + LOAD_TIMEOUT;
    let mut report = Report { status: "load_timeout", codec: "unavailable".into(), hwdec: "unavailable".into(), ..Report::default() };
    let mut loaded = None;
    while Instant::now() < deadline {
        context_drain();
        while let Ok(event) = rx.try_recv() {
            match event {
                EmbeddedEvent::Loaded => loaded = Some(Instant::now()),
                EmbeddedEvent::Error(_) => report.status = "playback_error",
                EmbeddedEvent::Ended if loaded.is_none() => report.status = "ended_early",
                _ => {}
            }
        }
        if loaded.is_some() || report.status != "load_timeout" || !window.is_visible() { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    if let Some(loaded) = loaded {
        report.load_ms = Some(start.elapsed().as_millis().min(u64::MAX as u128) as u64);
        report.width = nonnegative(player.test_property_i64("video-params/w"));
        report.height = nonnegative(player.test_property_i64("video-params/h"));
        report.codec = codec_name(player.test_property_string("video-codec"));
        report.hwdec = hwdec_name(player.test_property_string("hwdec-current"));
        let start_drop = player.test_property_i64("frame-drop-count");
        let start_vo_drop = player.test_property_i64("vo-drop-frame-count");
        let mut next_sample = Instant::now();
        report.status = "ok";
        while loaded.elapsed() < Duration::from_secs(seconds) {
            context_drain();
            while let Ok(event) = rx.try_recv() {
                match event {
                    EmbeddedEvent::Ended => report.status = "ended_early",
                    EmbeddedEvent::Error(_) => report.status = "playback_error",
                    _ => {}
                }
            }
            if !window.is_visible() { report.status = "window_closed"; }
            if report.status != "ok" { break; }
            if Instant::now() >= next_sample {
                report.host.add(sample(std::process::id()));
                next_sample = Instant::now() + Duration::from_secs(1);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        report.host.add(sample(std::process::id()));
        report.measured_ms = loaded.elapsed().as_millis().min(u64::MAX as u128) as u64;
        report.width = nonnegative(player.test_property_i64("video-params/w")).or(report.width);
        report.height = nonnegative(player.test_property_i64("video-params/h")).or(report.height);
        if let Some(codec) = player.test_property_string("video-codec") { report.codec = codec_name(Some(codec)); }
        if let Some(hwdec) = player.test_property_string("hwdec-current") { report.hwdec = hwdec_name(Some(hwdec)); }
        report.decoder_drop = delta(start_drop, player.test_property_i64("frame-drop-count"));
        report.render_drop = delta(start_vo_drop, player.test_property_i64("vo-drop-frame-count"));
        if report.width.unwrap_or(0) == 0 || report.height.unwrap_or(0) == 0 { report.status = "no_video_confirmed"; }
    }
    report.native_display = player.test_native_display_status();
    player.stop();
    window.close();
    context_drain();
    Ok(report)
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); }
}
struct Ipc {
    writer: UnixStream, reader: UnixStream, pending: Vec<u8>, next: u64, loaded: bool, ended: bool,
}
impl Ipc {
    fn connect(path: &std::path::Path, child: &mut Child) -> Result<Self, &'static str> {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            if let Ok(stream) = UnixStream::connect(path) {
                stream.set_read_timeout(Some(Duration::from_millis(80))).map_err(|_| "ipc_setup_failed")?;
                let writer = stream.try_clone().map_err(|_| "ipc_setup_failed")?;
                return Ok(Self { writer, reader: stream, pending: Vec::new(), next: 0, loaded: false, ended: false });
            }
            if child.try_wait().map_err(|_| "external_start_failed")?.is_some() { return Err("external_start_failed"); }
            if Instant::now() >= until { return Err("external_ipc_timeout"); }
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    fn poll(&mut self) -> Option<Value> {
        if !self.pending.contains(&b'\n') {
            let mut bytes = [0u8; 4096];
            match self.reader.read(&mut bytes) {
                Ok(0) | Err(_) => return None,
                Ok(n) => self.pending.extend_from_slice(&bytes[..n]),
            }
        }
        // A corrupted or hostile IPC stream cannot grow this buffer without bound.
        if self.pending.len() > 1024 * 1024 { self.pending.clear(); return None; }
        let end = self.pending.iter().position(|&b| b == b'\n')?;
        let line: Vec<_> = self.pending.drain(..=end).collect();
        let v = serde_json::from_slice::<Value>(&line).ok()?;
        match v.get("event").and_then(Value::as_str) {
            Some("file-loaded") => self.loaded = true,
            Some("end-file") => self.ended = true,
            _ => {}
        }
        Some(v)
    }
    fn request(&mut self, command: Value) -> Option<Value> {
        self.next += 1;
        let id = self.next;
        let message = json!({"command": command, "request_id": id});
        if writeln!(self.writer, "{message}").is_err() { return None; }
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Some(v) = self.poll() {
                if v.get("request_id").and_then(Value::as_u64) == Some(id) {
                    return (v.get("error").and_then(Value::as_str) == Some("success")).then(|| v.get("data").cloned().unwrap_or(Value::Null));
                }
            }
        }
        None
    }
    fn property(&mut self, name: &str) -> Option<Value> { self.request(json!(["get_property", name])) }
    fn prop_i64(&mut self, name: &str) -> Option<i64> { self.property(name)?.as_i64() }
    fn prop_string(&mut self, name: &str) -> Option<String> { self.property(name)?.as_str().map(str::to_string) }
}

fn external(stream: &ResolvedPlayback, seconds: u64, null_audio: bool, dir: &PrivateDir) -> Result<Report, &'static str> {
    let start = Instant::now();
    let socket = dir.0.join("mpv.sock");
    let mut command = Command::new("mpv");
    command.args(["--no-config", "--no-terminal", "--idle=yes", "--force-window=no", "--keep-open=no", "--ytdl=no", "--hwdec=auto-safe", "--geometry=480x270", "--volume=25"])
        .arg(format!("--input-ipc-server={}", socket.display()))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if null_audio { command.arg("--ao=null"); }
    let mut child = ChildGuard(command.spawn().map_err(|_| "external_mpv_not_started")?);
    let mut ipc = Ipc::connect(&socket, &mut child.0)?;
    for (name, value) in [("user-agent", stream.user_agent.as_str()), ("referrer", stream.referer.as_str()), ("vid", "auto")] {
        if ipc.request(json!(["set_property", name, value])).is_none() { return Err("external_configuration_failed"); }
    }
    if ipc.request(json!(["loadfile", stream.to_loadfile_url(), "replace"])).is_none() { return Err("external_load_failed"); }
    let deadline = Instant::now() + LOAD_TIMEOUT;
    let mut report = Report { status: "load_timeout", codec: "unavailable".into(), hwdec: "unavailable".into(), child: Some(Aggregate::default()), ..Report::default() };
    while !ipc.loaded && !ipc.ended && Instant::now() < deadline {
        ipc.poll();
        if child.0.try_wait().map_err(|_| "external_process_failed")?.is_some() { return Err("external_process_failed"); }
    }
    if ipc.loaded {
        let loaded = Instant::now();
        report.load_ms = Some(start.elapsed().as_millis().min(u64::MAX as u128) as u64);
        report.width = nonnegative(ipc.prop_i64("video-params/w"));
        report.height = nonnegative(ipc.prop_i64("video-params/h"));
        report.codec = codec_name(ipc.prop_string("video-codec"));
        report.hwdec = hwdec_name(ipc.prop_string("hwdec-current"));
        let start_drop = ipc.prop_i64("frame-drop-count");
        let start_vo_drop = ipc.prop_i64("vo-drop-frame-count");
        let mut next_sample = Instant::now();
        report.status = "ok";
        while loaded.elapsed() < Duration::from_secs(seconds) {
            ipc.poll();
            if ipc.ended { report.status = "ended_early"; break; }
            if child.0.try_wait().map_err(|_| "external_process_failed")?.is_some() { report.status = "player_exited"; break; }
            if Instant::now() >= next_sample {
                report.host.add(sample(std::process::id()));
                if let Some(agg) = &mut report.child { agg.add(sample(child.0.id())); }
                next_sample = Instant::now() + Duration::from_secs(1);
            }
        }
        report.host.add(sample(std::process::id()));
        if let Some(agg) = &mut report.child { agg.add(sample(child.0.id())); }
        report.measured_ms = loaded.elapsed().as_millis().min(u64::MAX as u128) as u64;
        report.width = nonnegative(ipc.prop_i64("video-params/w")).or(report.width);
        report.height = nonnegative(ipc.prop_i64("video-params/h")).or(report.height);
        if let Some(codec) = ipc.prop_string("video-codec") { report.codec = codec_name(Some(codec)); }
        if let Some(hwdec) = ipc.prop_string("hwdec-current") { report.hwdec = hwdec_name(Some(hwdec)); }
        report.decoder_drop = delta(start_drop, ipc.prop_i64("frame-drop-count"));
        report.render_drop = delta(start_vo_drop, ipc.prop_i64("vo-drop-frame-count"));
        if report.width.unwrap_or(0) == 0 || report.height.unwrap_or(0) == 0 { report.status = "no_video_confirmed"; }
    } else if ipc.ended { report.status = "ended_early_or_error"; }
    drop(ipc);
    drop(child);
    let _ = std::fs::remove_file(socket);
    Ok(report)
}

pub fn run() -> Result<(), &'static str> {
    println!("Rusty player comparison: local file or YouTube video, two short playback runs.");
    println!("Input is echoed by your terminal; copy only the summary between the BEGIN/END markers.");
    println!("Close other Rusty/MPV playback first. Both runs use MPV defaults without user config or scripts, at volume 25%.");
    let kind = prompt("Source: 1 = local video file, 2 = YouTube video [1/2]: ")?;
    let dir = PrivateDir::new()?;
    let (source, stream, preparation_ms) = match kind.as_str() {
        "1" => {
            let path = prompt("Local video path (not included in summary): ")?;
            ("local", local_stream(&path)?, None)
        }
        "2" => {
            let url = prompt("YouTube video URL (not included in summary): ")?;
            let id = safe_id(&url).ok_or("Please enter a supported YouTube video URL.")?;
            let prep = Instant::now();
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|_| "Cannot create the test runtime.")?;
            let engine = Engine::new(&dir.0);
            println!("Preparing the same 360p-target stream for both runs; this may take a while…");
            let result = runtime.block_on(engine.resolve_playback_for_mpv(&id, Quality::P360, None, 0)).map_err(|_| "Could not prepare a playable video stream.")?;
            if result.is_audio_only { return Err("The selected stream has no video."); }
            ("youtube", result, Some(prep.elapsed().as_millis().min(u64::MAX as u128) as u64))
        }
        _ => return Err("Choose 1 or 2."),
    };
    let order = prompt("Which first? 1 = external MPV, 2 = in-window player [1/2]: ")?;
    if order != "1" && order != "2" { return Err("Choose 1 or 2."); }
    gtk4::init().map_err(|_| "GTK could not open the display.")?;
    let seconds = std::env::var("YR_PLAYER_TEST_SECONDS").ok().and_then(|s| s.parse::<u64>().ok()).filter(|v| (2..=60).contains(v)).unwrap_or(DEFAULT_SECONDS);
    let null_audio = std::env::var_os("YR_PLAYER_TEST_AO_NULL").as_deref() == Some(std::ffi::OsStr::new("1"));
    println!("Running both players for up to {seconds} seconds each. Keep the video windows visible and avoid interacting with them.");
    let (ext, emb) = if order == "1" {
        println!("Testing external MPV…");
        let ext = external(&stream, seconds, null_audio, &dir);
        println!("Testing in-window player…");
        (ext, embedded(&stream, seconds, null_audio))
    } else {
        println!("Testing in-window player…");
        let emb = embedded(&stream, seconds, null_audio);
        println!("Testing external MPV…");
        (external(&stream, seconds, null_audio, &dir), emb)
    };
    let session = match std::env::var("XDG_SESSION_TYPE").as_deref() { Ok("wayland") => "wayland", Ok("x11") => "x11", _ => "unknown" };
    let gsk = match std::env::var("GSK_RENDERER").as_deref() { Ok("gl") | Ok("opengl") => "gl", Ok("vulkan") => "vulkan", Ok("cairo") => "cairo", Ok(_) => "other", Err(_) => "default_unknown" };
    println!("=== RUSTY PLAYER TEST BEGIN ===");
    println!("version=1 source={source} order={} quality_target={} preparation_ms={} sample_target_s={seconds} session={session} gsk_requested={gsk} audio={} settings=no_user_config hwdec_requested=auto-safe", if order == "1" { "external_first" } else { "embedded_first" }, if source == "youtube" { "360p" } else { "file_original" }, if source == "youtube" { fmt_num(preparation_ms) } else { "not_applicable".into() }, if null_audio { "null" } else { "normal" });
    for (name, result) in [("external", ext), ("embedded", emb)] {
        match result {
            Ok(report) => report.print(name),
            Err(status) => println!("mode={name} status={status}"),
        }
    }
    println!("notes=load_ms_includes_player_setup_and_file_loaded_not_first_visible_frame cpu_pct_is_one_logical_core pss_excludes_gpu_memory test_host_is_minimal_not_full_rusty_ui mainloop_polling_and_sampling_add_overhead network_and_order_can_affect_results");
    println!("=== RUSTY PLAYER TEST END ===");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_values_are_not_summary_tokens() {
        assert_eq!(hwdec_name(Some("vaapi-copy".into())), "vaapi-copy");
        assert_eq!(hwdec_name(Some("https://example/a?secret=1".into())), "other");
        assert_eq!(codec_name(Some("myvideo".into())), "other");
        assert!(safe_id("https://www.youtube.com/watch?v=FTuiEChSEvM").is_some());
        assert!(safe_id("https://example.com/watch?v=FTuiEChSEvM").is_none());
    }
    #[test]
    fn linux_metrics_handle_missing_and_parentheses() {
        assert_eq!(named_number("VmRSS:\t123 kB\nPss: 45 kB", "Pss"), Some(45));
        assert_eq!(named_number("", "Pss"), None);
        let stat = "1 (weird) name) S 1 1 1 1 1 1 1 1 1 1 123 31 0";
        assert_eq!(cpu_ticks(stat), Some(154));
        assert_eq!(delta(Some(3), Some(7)), Some(4));
        assert_eq!(delta(Some(7), Some(3)), None);
        let mut a = Aggregate::default();
        assert_eq!(a.pss(), None);
        a.add(Sample { rss: Some(100), pss: None, ticks: None });
        a.add(Sample { rss: Some(200), pss: Some(80), ticks: None });
        assert_eq!(a.rss(), Some(150));
        assert_eq!(a.pss(), Some(80));
    }
}
