//! Docked, gesture-driven presentation for the opt-in Shorts player.
use crate::backend::models::VideoSummary;
use gtk4::prelude::*;
use libadwaita as adw;
use adw::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, EventControllerMotion, GestureClick, Image, Label, Orientation, Overlay, Revealer, Scale};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// Animations are short-lived, use weak widget references and are replaced on
// interruption. libadwaita automatically skips them when GTK animations are off.
type AnimationSlot = Rc<RefCell<Option<adw::TimedAnimation>>>;

fn stop_animation(slot: &AnimationSlot) {
    if let Some(animation) = slot.borrow_mut().take() { animation.pause(); }
}

fn fade_to(widget: &impl IsA<gtk4::Widget>, to: f64, duration: u32, slot: &AnimationSlot) {
    stop_animation(slot);
    let widget = widget.as_ref();
    let weak = widget.downgrade();
    let target = adw::CallbackAnimationTarget::new(move |value| {
        if let Some(widget) = weak.upgrade() { widget.set_opacity(value); }
    });
    let animation = adw::TimedAnimation::new(widget, widget.opacity(), to, duration, target);
    animation.set_easing(adw::Easing::EaseOutCubic);
    *slot.borrow_mut() = Some(animation.clone());
    animation.play();
}

pub struct ShortsView {
    pub root: GtkBox,
    pub revealer: Revealer,
    pub video_slot: GtkBox,
    pub video_overlay: Overlay,
    pub close: Button,
    pub progress: Scale,
    pub duration: Rc<Cell<f64>>,
    pub scrubbing: Rc<Cell<bool>>,
    title: Label,
    channel: Label,
    metadata: GtkBox,
    status: Label,
    feedback: Image,
    playing: Cell<bool>,
    metadata_animation: AnimationSlot,
    feedback_animation: AnimationSlot,
    progress_animation: AnimationSlot,
}

impl ShortsView {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 0);
        root.add_css_class("yr-shorts-dock");
        root.set_hexpand(false);
        root.set_vexpand(true);
        root.set_visible(false);
        let revealer = Revealer::new();
        revealer.set_transition_type(gtk4::RevealerTransitionType::SlideLeft);
        revealer.set_transition_duration(240);
        revealer.set_vexpand(true);
        revealer.set_reveal_child(false);
        revealer.set_child(Some(&root));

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

        // A brief, non-interactive confirmation, not a persistent control.
        let feedback = Image::from_icon_name("media-playback-pause-symbolic");
        feedback.set_pixel_size(28);
        feedback.add_css_class("yr-shorts-feedback");
        feedback.set_halign(Align::Center);
        feedback.set_valign(Align::Center);
        feedback.set_can_target(false);
        feedback.set_opacity(0.0);
        video_overlay.add_overlay(&feedback);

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
        let close_animation: AnimationSlot = Rc::new(RefCell::new(None));
        let motion = EventControllerMotion::new();
        let hovered = Rc::new(Cell::new(false));
        {
            let close = close.clone();
            let hovered = hovered.clone();
            let animation = close_animation.clone();
            motion.connect_enter(move |_, _, _| { hovered.set(true); fade_to(&close, 1.0, 140, &animation); });
        }
        {
            let close = close.clone();
            let hovered = hovered.clone();
            let animation = close_animation.clone();
            motion.connect_leave(move |_| { hovered.set(false); if !close.has_focus() { fade_to(&close, 0.0, 140, &animation); } });
        }
        video_overlay.add_controller(motion);
        close.connect_has_focus_notify(move |button| {
            fade_to(button, if button.has_focus() || hovered.get() { 1.0 } else { 0.0 }, 140, &close_animation);
        });

        frame.set_child(Some(&video_overlay));
        root.append(&frame);
        Self { root, revealer, video_slot, video_overlay, close, progress, duration: Rc::new(Cell::new(0.0)), scrubbing, title, channel, metadata, status, feedback,
            playing: Cell::new(true), metadata_animation: Rc::new(RefCell::new(None)),
            feedback_animation: Rc::new(RefCell::new(None)), progress_animation: Rc::new(RefCell::new(None)) }
    }

    pub fn set_item(&self, video: &VideoSummary, _index: usize, _count: usize) {
        self.title.set_text(&video.title);
        self.channel.set_text(&video.channel_name);
        self.duration.set(video.duration_seconds.unwrap_or(0) as f64);
        self.scrubbing.set(false);
        self.progress.set_value(0.0);
        self.playing.set(true);
        stop_animation(&self.feedback_animation);
        self.feedback.set_opacity(0.0);
        stop_animation(&self.metadata_animation);
        // Animate only the metadata overlay, never the GL video surface.
        self.metadata.set_opacity(0.72);
        self.set_playing(true);
    }
    pub fn set_status(&self, text: &str) {
        let show = !text.is_empty() && text != "Playing";
        self.status.set_text(text);
        self.status.set_visible(show);
    }
    pub fn video_loaded(&self) {
        fade_to(&self.metadata, 1.0, 220, &self.metadata_animation);
    }
    pub fn set_playing(&self, playing: bool) {
        let changed = self.playing.replace(playing) != playing;
        if playing {
            stop_animation(&self.progress_animation);
            self.progress.set_visible(false);
            self.progress.set_opacity(1.0);
        } else if !self.progress.is_visible() {
            self.progress.set_opacity(0.0);
            self.progress.set_visible(true);
            fade_to(&self.progress, 1.0, 160, &self.progress_animation);
        }
        self.progress.set_sensitive(self.duration.get() > 0.0);
        if changed {
            self.feedback.set_icon_name(Some(if playing { "media-playback-start-symbolic" } else { "media-playback-pause-symbolic" }));
            stop_animation(&self.feedback_animation);
            self.feedback.set_opacity(1.0);
            fade_to(&self.feedback, 0.0, 420, &self.feedback_animation);
        }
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
