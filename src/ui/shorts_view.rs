//! Docked, gesture-driven presentation for the opt-in Shorts player.
use crate::backend::models::VideoSummary;
use gtk4::prelude::*;
use libadwaita as adw;
use adw::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, EventControllerMotion, Fixed, GestureClick, Image, Label, Orientation, Overlay, Picture, Revealer, Scale};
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
    slide_animation: AnimationSlot,
    slide_layer: Fixed,
    outgoing_paintable: gtk4::WidgetPaintable,
    slide_running: Rc<Cell<bool>>,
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
        revealer.set_transition_duration(360);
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

        // Holds a single captured outgoing frame and a lightweight incoming
        // loading card. It never owns a second video decoder or GLArea.
        let slide_layer = Fixed::new();
        slide_layer.set_hexpand(true);
        slide_layer.set_vexpand(true);
        slide_layer.set_halign(Align::Fill);
        slide_layer.set_valign(Align::Fill);
        slide_layer.set_can_target(false);
        slide_layer.set_overflow(gtk4::Overflow::Hidden);
        slide_layer.set_visible(false);
        video_overlay.add_overlay(&slide_layer);

        // Retain the last rendered node even between GTK frame invalidation
        // and the next draw; constructing a paintable during a scroll can
        // otherwise observe an empty/black frame.
        let outgoing_paintable = gtk4::WidgetPaintable::new(Some(&video_overlay));
        frame.set_child(Some(&video_overlay));
        root.append(&frame);
        Self { root, revealer, video_slot, video_overlay, close, progress, duration: Rc::new(Cell::new(0.0)), scrubbing, title, channel, metadata, status, feedback,
            playing: Cell::new(true), metadata_animation: Rc::new(RefCell::new(None)),
            feedback_animation: Rc::new(RefCell::new(None)), progress_animation: Rc::new(RefCell::new(None)),
            slide_animation: Rc::new(RefCell::new(None)), slide_layer, outgoing_paintable, slide_running: Rc::new(Cell::new(false)) }
    }

    pub fn transition_active(&self) -> bool { self.slide_running.get() }
    #[cfg(test)]
    pub fn feedback_opacity(&self) -> f64 { self.feedback.opacity() }
    #[cfg(test)]
    pub fn outgoing_offset(&self) -> Option<f64> {
        self.slide_layer.first_child().map(|child| self.slide_layer.child_position(&child).1)
    }

    pub fn cancel_transition(&self) {
        stop_animation(&self.slide_animation);
        self.slide_running.set(false);
        self.slide_layer.set_visible(false);
        while let Some(child) = self.slide_layer.first_child() { self.slide_layer.remove(&child); }
    }

    /// Capture just one rendered frame before the old GLArea is retired.
    /// Failure or disabled animations simply falls back to an immediate switch.
    pub fn capture_outgoing(&self) -> Option<gtk4::gdk::Texture> {
        if !self.video_overlay.is_mapped() || self.video_overlay.width() <= 1 || self.video_overlay.height() <= 1
            || !gtk4::Settings::default().map(|s| s.property::<bool>("gtk-enable-animations")).unwrap_or(false) {
            return None;
        }
        let renderer = self.video_overlay.native()?.renderer()?;
        let snapshot = gtk4::Snapshot::new();
        self.outgoing_paintable.snapshot(&snapshot, self.video_overlay.width() as f64, self.video_overlay.height() as f64);
        let node = snapshot.to_node()?;
        let rect = gtk4::graphene::Rect::new(0.0, 0.0, self.video_overlay.width() as f32, self.video_overlay.height() as f32);
        Some(renderer.render_texture(&node, Some(&rect)))
    }

    pub fn slide_to(&self, outgoing: gtk4::gdk::Texture, incoming: &VideoSummary, direction: i8) {
        self.cancel_transition();
        let picture = Picture::for_paintable(&outgoing);
        picture.set_can_shrink(true);
        picture.set_content_fit(gtk4::ContentFit::Fill);
        let placeholder = Overlay::new();
        placeholder.add_css_class("yr-shorts-transition-placeholder");
        let status = Label::new(Some("Loading video…"));
        status.add_css_class("yr-shorts-overlay-status");
        status.set_halign(Align::Center);
        status.set_valign(Align::Center);
        placeholder.set_child(Some(&status));
        let meta = GtkBox::new(Orientation::Vertical, 3);
        meta.add_css_class("yr-shorts-overlay-meta");
        meta.set_valign(Align::End);
        let channel = Label::new(Some(&incoming.channel_name));
        channel.add_css_class("yr-shorts-overlay-channel");
        channel.set_xalign(0.0);
        channel.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let title = Label::new(Some(&incoming.title));
        title.add_css_class("yr-shorts-overlay-title");
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.set_lines(2);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        meta.append(&channel);
        meta.append(&title);
        placeholder.add_overlay(&meta);
        self.slide_layer.put(&picture, 0.0, 0.0);
        self.slide_layer.put(&placeholder, 0.0, 0.0);
        self.slide_layer.set_visible(true);
        self.slide_running.set(true);
        let layer = self.slide_layer.downgrade();
        let picture_weak = picture.downgrade();
        let placeholder_weak = placeholder.downgrade();
        let dir = if direction >= 0 { 1.0 } else { -1.0 };
        let target = adw::CallbackAnimationTarget::new(move |value| {
            let (Some(layer), Some(picture), Some(placeholder)) = (layer.upgrade(), picture_weak.upgrade(), placeholder_weak.upgrade()) else { return };
            let width = layer.width().max(1);
            let height = layer.height().max(1);
            picture.set_size_request(width, height);
            placeholder.set_size_request(width, height);
            layer.move_(&picture, 0.0, -dir * height as f64 * value);
            layer.move_(&placeholder, 0.0, dir * height as f64 * (1.0 - value));
        });
        // The overlay is already mapped; a freshly shown layer may not map
        // until the next frame, which would otherwise skip the animation.
        let animation = adw::TimedAnimation::new(&self.video_overlay, 0.0, 1.0, 320, target);
        animation.set_easing(adw::Easing::EaseOutCubic);
        // Keep the arrived loading card in place until the next GLArea is
        // installed, avoiding a flash of the old frame during player setup.
        let running = self.slide_running.clone();
        animation.connect_done(move |_| running.set(false));
        *self.slide_animation.borrow_mut() = Some(animation.clone());
        animation.play();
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
            self.feedback.set_opacity(0.0);
            let feedback = self.feedback.downgrade();
            let target = adw::CallbackAnimationTarget::new(move |value| {
                if let Some(feedback) = feedback.upgrade() {
                    // 100ms in, 350ms held, 350ms out.
                    let alpha = if value < 0.125 { value / 0.125 }
                        else if value < 0.5625 { 1.0 }
                        else { (1.0 - value) / 0.4375 };
                    feedback.set_opacity(alpha.clamp(0.0, 1.0));
                }
            });
            let animation = adw::TimedAnimation::new(&self.video_overlay, 0.0, 1.0, 800, target);
            animation.set_easing(adw::Easing::Linear);
            *self.feedback_animation.borrow_mut() = Some(animation.clone());
            animation.play();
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
