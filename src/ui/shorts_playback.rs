//! Pure routing and end-of-queue decisions for the opt-in Shorts prototype.
#[derive(Debug, PartialEq, Eq)]
pub enum NextAction { Advance, WaitForPage, Finish }

pub fn use_embedded(shorts_opt_in: bool, legacy_opt_in: bool, is_shorts: bool, fallback: bool) -> bool {
    !fallback && if shorts_opt_in { is_shorts } else { legacy_opt_in }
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
    }
    #[test]
    fn eof_does_not_skip_or_loop_the_queue() {
        assert_eq!(after_eof(true, true), NextAction::Advance);
        assert_eq!(after_eof(false, true), NextAction::WaitForPage);
        assert_eq!(after_eof(false, false), NextAction::Finish);
    }
}

/// Coalesce continuous touchpad motion into one change until the user pauses.
#[derive(Default)]
pub struct ScrollGate {
    last_ms: Option<u64>,
    accumulated: f64,
    locked: bool,
}
impl ScrollGate {
    pub fn push(&mut self, delta: f64, now_ms: u64) -> Option<i8> {
        if !delta.is_finite() || delta == 0.0 { return None; }
        if self.last_ms.map_or(true, |last| now_ms.saturating_sub(last) > 250) {
            self.accumulated = 0.0;
            self.locked = false;
        }
        self.last_ms = Some(now_ms);
        if self.locked { return None; }
        if self.accumulated.signum() != delta.signum() { self.accumulated = 0.0; }
        self.accumulated += delta;
        if self.accumulated.abs() < 0.6 { return None; }
        self.locked = true;
        Some(if self.accumulated > 0.0 { 1 } else { -1 })
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::ScrollGate;
    #[test]
    fn scroll_coalesces_momentum_and_resets_after_pause() {
        let mut gate = ScrollGate::default();
        assert_eq!(gate.push(0.3, 0), None);
        assert_eq!(gate.push(0.35, 30), Some(1));
        assert_eq!(gate.push(3.0, 100), None);
        assert_eq!(gate.push(1.0, 300), None);
        assert_eq!(gate.push(-1.0, 600), Some(-1));
        assert_eq!(gate.push(f64::NAN, 1000), None);
    }
}
