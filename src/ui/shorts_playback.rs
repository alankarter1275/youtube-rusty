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
