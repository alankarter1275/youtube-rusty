//! Pure routing and end-of-queue decisions for the Shorts player.
#[derive(Debug, PartialEq, Eq)]
pub enum NextAction { Advance, WaitForPage, Finish }

pub fn use_embedded(shorts_in_app: bool, legacy_opt_in: bool, is_shorts: bool, fallback: bool) -> bool {
    if fallback { return false; }
    if is_shorts { shorts_in_app } else { !shorts_in_app && legacy_opt_in }
}

pub fn after_eof(has_next: bool, page_pending: bool) -> NextAction {
    if has_next { NextAction::Advance } else if page_pending { NextAction::WaitForPage } else { NextAction::Finish }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hybrid_routes_only_explicit_shorts_and_respects_fallback() {
        assert!(use_embedded(true, false, true, false));
        assert!(!use_embedded(true, true, false, false));
        assert!(!use_embedded(true, false, true, true));
        assert!(use_embedded(false, true, false, false));
        assert!(!use_embedded(false, false, true, false));
        assert!(!use_embedded(false, true, true, false), "the Shorts preference must win even with the legacy experiment");
        assert!(!use_embedded(false, false, false, false));
    }
    #[test]
    fn eof_does_not_skip_or_loop_the_queue() {
        assert_eq!(after_eof(true, true), NextAction::Advance);
        assert_eq!(after_eof(false, true), NextAction::WaitForPage);
        assert_eq!(after_eof(false, false), NextAction::Finish);
    }
}

/// One navigation per continuous gesture, including long slow swipes. GTK's
/// begin/end signals bracket smooth scroll events; the timed fallback handles
/// discrete wheels and backends that cannot report gesture boundaries.
#[derive(Default)]
pub struct ScrollGate {
    last_ms: Option<u64>,
    accumulated: f64,
    locked: bool,
    in_gesture: bool,
}
impl ScrollGate {
    pub fn begin(&mut self) {
        self.in_gesture = true;
        self.accumulated = 0.0;
        self.locked = false;
        self.last_ms = None;
    }
    pub fn end(&mut self) {
        self.in_gesture = false;
        self.accumulated = 0.0;
        self.locked = false;
        self.last_ms = None;
    }
    pub fn push(&mut self, delta: f64, now_ms: u64, surface_units: bool) -> Option<i8> {
        if !delta.is_finite() || delta == 0.0 { return None; }
        if !self.in_gesture && self.last_ms.map_or(true, |last| now_ms.saturating_sub(last) > 250) {
            self.accumulated = 0.0;
            self.locked = false;
        }
        self.last_ms = Some(now_ms);
        if self.locked { return None; }
        if self.accumulated.signum() != delta.signum() { self.accumulated = 0.0; }
        self.accumulated += delta;
        // GDK surface units are pixels; wheel units are normalized notches.
        if self.accumulated.abs() < if surface_units { 10.0 } else { 0.6 } { return None; }
        self.locked = true;
        Some(if self.accumulated > 0.0 { 1 } else { -1 })
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::ScrollGate;
    #[test]
    fn gesture_stays_locked_even_during_a_long_pause_and_resets_on_end() {
        let mut gate = ScrollGate::default();
        gate.begin();
        assert_eq!(gate.push(4.0, 0, true), None);
        assert_eq!(gate.push(7.0, 30, true), Some(1));
        assert_eq!(gate.push(100.0, 800, true), None);
        assert_eq!(gate.push(-100.0, 1500, true), None);
        gate.end();
        gate.begin();
        assert_eq!(gate.push(-11.0, 1510, true), Some(-1));
        gate.end();
    }
    #[test]
    fn wheel_fallback_coalesces_bursts_but_allows_a_new_scroll() {
        let mut gate = ScrollGate::default();
        assert_eq!(gate.push(0.3, 0, false), None);
        assert_eq!(gate.push(0.35, 30, false), Some(1));
        assert_eq!(gate.push(3.0, 100, false), None);
        assert_eq!(gate.push(1.0, 300, false), None);
        assert_eq!(gate.push(-1.0, 600, false), Some(-1));
        assert_eq!(gate.push(f64::NAN, 1000, false), None);
    }
}
