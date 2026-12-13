//! An unreadable desktop target must not disappear from the idle decision.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DesktopActivity {
    Idle,
    Busy,
    Unknown,
}

pub(super) fn combine(observations: &[DesktopActivity]) -> DesktopActivity {
    use DesktopActivity::{Busy, Idle, Unknown};
    if observations.contains(&Busy) {
        Busy
    } else if !observations.is_empty() && observations.iter().all(|state| *state == Idle) {
        Idle
    } else {
        Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DesktopActivity::{Busy, Idle, Unknown};

    #[test]
    fn every_known_window_must_be_idle() {
        assert_eq!(combine(&[Idle]), Idle);
        assert_eq!(combine(&[Idle, Idle]), Idle);
        assert_eq!(combine(&[Idle, Unknown]), Unknown);
        assert_eq!(combine(&[Unknown, Idle]), Unknown);
    }

    #[test]
    fn an_active_window_wins_over_idle_or_incomplete_observations() {
        assert_eq!(combine(&[Idle, Busy]), Busy);
        assert_eq!(combine(&[Unknown, Busy, Idle]), Busy);
    }

    #[test]
    fn missing_debug_targets_do_not_prove_idle() {
        assert_eq!(combine(&[]), Unknown);
        assert_eq!(combine(&[Unknown]), Unknown);
    }
}
