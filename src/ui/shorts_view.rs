//! Docked, gesture-driven presentation for the opt-in Shorts player.
use crate::backend::models::VideoSummary;
use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, EventControllerMotion, GestureClick, Label, Orientation, Overlay, Scale};
use std::cell::Cell;
use std::rc::Rc;

pub struct ShortsView {
    pub root: GtkBox,
    pub video_slot: GtkBox,
    pub video_overlay: Overlay,
    pub close: Button,
    pub progress: Scale,
    pub duration: Rc<Cell<f64>>,
    pub scrubbing: Rc<Cell<bool>>,
    title: Label,
    channel: Label,
    status: Label,
}

impl ShortsView {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 0);
        root.add_css_class("yr-shorts-dock");
        root.set_hexpand(false);
        root.set_vexpand(true);
        root.set_visible(false);

        let frame = gtk4::AspectFrame::new(0.5, 0.5, 9.0 / 16.0, false);
        frame.set_hexpand(true);
        frame.set_vexpand(true);
        let video_overlay = Overlay::new();
        video_overlay.set_overflow(gtk4::Overflow::Hidden);
        video_overlay.add_css_class("yr-shorts-surface");
        let video_slot = GtkBox::new(Orientation::Vertical, 0);
        video_slot.set_hexpand(true);
        video_slot.set_vexpand(true);
        video_slot.set_focusable(true);
        video_slot.set_tooltip_text(Some("Click to pause or resume · scroll for another Short"));
        video_overlay.set_child(Some(&video_slot));

        let metadata = GtkBox::new(Orientation::Vertical, 3);
        metadata.add_css_class("yr-shorts-overlay-meta");
        metadata.set_halign(Align::Fill);
        metadata.set_valign(Align::End);
        metadata.set_can_target(false);
        let channel = Label::new(None);
        channel.add_css_class("yr-shorts-overlay-channel");
        channel.set_halign(Align::Start);
        channel.set_xalign(0.0);
        channel.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let title = Label::new(None);
        title.add_css_class("yr-shorts-overlay-title");
        title.set_halign(Align::Start);
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.set_lines(2);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        metadata.append(&channel);
        metadata.append(&title);
        video_overlay.add_overlay(&metadata);

        let status = Label::new(None);
        status.add_css_class("yr-shorts-overlay-status");
        status.set_halign(Align::Center);
        status.set_valign(Align::Center);
        status.set_can_target(false);
        status.set_visible(false);
        video_overlay.add_overlay(&status);

        let progress = Scale::with_range(Orientation::Horizontal, 0.0, 1.0, 0.001);
        progress.add_css_class("yr-shorts-seek");
        progress.set_draw_value(false);
        progress.set_hexpand(true);
        progress.set_halign(Align::Fill);
        progress.set_valign(Align::End);
        progress.set_tooltip_text(Some("Seek while paused"));
        progress.set_visible(false);
        video_overlay.add_overlay(&progress);
        let scrubbing = Rc::new(Cell::new(false));
        let capture = GestureClick::new();
        capture.set_propagation_phase(gtk4::PropagationPhase::Capture);
        {
            let scrubbing = scrubbing.clone();
            capture.connect_pressed(move |_, _, _, _| scrubbing.set(true));
        }
        {
            let scrubbing = scrubbing.clone();
            capture.connect_released(move |_, _, _, _| scrubbing.set(false));
        }
        {
            let scrubbing = scrubbing.clone();
            capture.connect_stopped(move |_| scrubbing.set(false));
        }
        progress.add_controller(capture);

        let close = Button::from_icon_name("window-close-symbolic");
        close.add_css_class("yr-shorts-close");
        close.set_tooltip_text(Some("Close Shorts"));
        close.set_halign(Align::End);
        close.set_valign(Align::Start);
        close.set_margin_top(10);
        close.set_margin_end(10);
        close.set_opacity(0.0);
        video_overlay.add_overlay(&close);
        let motion = EventControllerMotion::new();
        let hovered = Rc::new(Cell::new(false));
        {
            let close = close.clone();
            let hovered = hovered.clone();
            motion.connect_enter(move |_, _, _| { hovered.set(true); close.set_opacity(1.0); });
        }
        {
            let close = close.clone();
            let hovered = hovered.clone();
            motion.connect_leave(move |_| { hovered.set(false); if !close.has_focus() { close.set_opacity(0.0); } });
        }
        video_overlay.add_controller(motion);
        close.connect_has_focus_notify(move |button| { button.set_opacity(if button.has_focus() || hovered.get() { 1.0 } else { 0.0 }); });

        frame.set_child(Some(&video_overlay));
        root.append(&frame);
        Self { root, video_slot, video_overlay, close, progress, duration: Rc::new(Cell::new(0.0)), scrubbing, title, channel, status }
    }

    pub fn set_item(&self, video: &VideoSummary, _index: usize, _count: usize) {
        self.title.set_text(&video.title);
        self.channel.set_text(&video.channel_name);
        self.duration.set(video.duration_seconds.unwrap_or(0) as f64);
        self.scrubbing.set(false);
        self.progress.set_value(0.0);
        self.set_playing(true);
    }
    pub fn set_status(&self, text: &str) {
        let show = !text.is_empty() && text != "Playing";
        self.status.set_text(text);
        self.status.set_visible(show);
    }
    pub fn set_playing(&self, playing: bool) {
        self.progress.set_visible(!playing);
        self.progress.set_sensitive(self.duration.get() > 0.0);
    }
    pub fn set_progress(&self, elapsed: f64, duration: f64) {
        let duration = if duration.is_finite() { duration.max(0.0) } else { 0.0 };
        self.duration.set(duration);
        self.progress.set_sensitive(duration > 0.0);
        if !self.scrubbing.get() && duration > 0.0 && elapsed.is_finite() {
            self.progress.set_value((elapsed / duration).clamp(0.0, 1.0));
        }
    }
}
