//! Main-content presentation for the opt-in embedded Shorts player.
use crate::backend::models::{format_duration, VideoSummary};
use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Label, Orientation, ProgressBar};
use libadwaita as adw;

pub struct ShortsView {
    pub root: GtkBox,
    pub video_slot: GtkBox,
    pub back: Button,
    pub previous: Button,
    pub play_pause: Button,
    pub seek_back: Button,
    pub seek_forward: Button,
    pub next: Button,
    title: Label,
    channel: Label,
    position: Label,
    status: Label,
    progress: ProgressBar,
    time: Label,
}

impl ShortsView {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 0);
        root.add_css_class("yr-shorts-page");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = GtkBox::new(Orientation::Horizontal, 10);
        header.add_css_class("yr-shorts-header");
        let back = Button::with_label("Back to browsing");
        back.add_css_class("yr-shorts-back");
        back.set_tooltip_text(Some("Stop playback and return to browsing"));
        let heading = Label::new(Some("Shorts"));
        heading.add_css_class("yr-shorts-heading");
        heading.set_hexpand(true);
        heading.set_halign(Align::Center);
        let position = Label::new(None);
        position.add_css_class("yr-shorts-count");
        header.append(&back);
        header.append(&heading);
        header.append(&position);
        root.append(&header);

        let body = GtkBox::new(Orientation::Vertical, 0);
        body.add_css_class("yr-shorts-body");
        body.set_hexpand(true);
        body.set_vexpand(true);
        let video_slot = GtkBox::new(Orientation::Vertical, 0);
        video_slot.set_hexpand(true);
        video_slot.set_vexpand(true);
        body.append(&video_slot);

        let title = Label::new(None);
        title.add_css_class("yr-shorts-title");
        title.set_halign(Align::Start);
        title.set_xalign(0.0);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title.set_max_width_chars(45);
        let channel = Label::new(None);
        channel.add_css_class("yr-shorts-channel");
        channel.set_halign(Align::Start);
        channel.set_xalign(0.0);
        channel.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        body.append(&title);
        body.append(&channel);

        let progress = ProgressBar::new();
        progress.add_css_class("yr-shorts-progress");
        body.append(&progress);
        let meta = GtkBox::new(Orientation::Horizontal, 4);
        let status = Label::new(Some("Preparing video…"));
        status.add_css_class("yr-shorts-status");
        status.set_hexpand(true);
        status.set_halign(Align::Start);
        status.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let time = Label::new(Some("0:00 / 0:00"));
        time.add_css_class("yr-shorts-status");
        meta.append(&status);
        meta.append(&time);
        body.append(&meta);

        let controls = GtkBox::new(Orientation::Horizontal, 10);
        controls.add_css_class("yr-shorts-controls");
        controls.set_halign(Align::Center);
        let previous = Button::from_icon_name("media-skip-backward-symbolic");
        previous.set_tooltip_text(Some("Previous Short"));
        previous.add_css_class("yr-shorts-control");
        let seek_back = Button::from_icon_name("media-seek-backward-symbolic");
        seek_back.set_tooltip_text(Some("Back 10 seconds"));
        seek_back.add_css_class("yr-shorts-control");
        let play_pause = Button::from_icon_name("media-playback-pause-symbolic");
        play_pause.set_tooltip_text(Some("Play / Pause"));
        play_pause.add_css_class("yr-shorts-control");
        play_pause.add_css_class("yr-shorts-play");
        let seek_forward = Button::from_icon_name("media-seek-forward-symbolic");
        seek_forward.set_tooltip_text(Some("Forward 10 seconds"));
        seek_forward.add_css_class("yr-shorts-control");
        let next = Button::from_icon_name("media-skip-forward-symbolic");
        next.set_tooltip_text(Some("Next Short"));
        next.add_css_class("yr-shorts-control");
        controls.append(&previous);
        controls.append(&seek_back);
        controls.append(&play_pause);
        controls.append(&seek_forward);
        controls.append(&next);
        body.append(&controls);

        let clamp = adw::Clamp::builder().maximum_size(460).tightening_threshold(380)
            .hexpand(true).vexpand(true).child(&body).build();
        root.append(&clamp);
        Self { root, video_slot, back, previous, play_pause, seek_back, seek_forward, next, title, channel, position, status, progress, time }
    }

    pub fn set_item(&self, video: &VideoSummary, index: usize, count: usize) {
        self.title.set_text(&video.title);
        self.channel.set_text(&video.channel_name);
        self.set_count(index, count);
        self.set_progress(0.0, video.duration_seconds.unwrap_or(0) as f64);
        self.set_playing(true);
    }

    pub fn set_count(&self, index: usize, count: usize) {
        self.position.set_text(&format!("{} / {}", index + 1, count));
    }

    pub fn set_status(&self, text: &str) { self.status.set_text(text); }

    pub fn set_playing(&self, playing: bool) {
        self.play_pause.set_icon_name(if playing { "media-playback-pause-symbolic" } else { "media-playback-start-symbolic" });
    }

    pub fn set_progress(&self, elapsed: f64, duration: f64) {
        let elapsed = if elapsed.is_finite() { elapsed.max(0.0) } else { 0.0 };
        let duration = if duration.is_finite() { duration.max(0.0) } else { 0.0 };
        self.progress.set_fraction(if duration > 0.0 { (elapsed / duration).clamp(0.0, 1.0) } else { 0.0 });
        self.time.set_text(&format!("{} / {}", format_duration(elapsed as u64), format_duration(duration as u64)));
    }
}
