//! Pure aggregation of observations from the local desktop activity probes.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DesktopActivity {
    Idle,
    Busy,
    Unknown,
}

/// Separate root processes can run separate app-servers. Every root must be
/// confirmed idle before replacing their shared profile credentials.
pub(crate) fn aggregate_desktop_roots(observations: &[DesktopActivity]) -> DesktopActivity {
    use DesktopActivity::{Busy, Idle, Unknown};
    if observations.contains(&Busy) {
        Busy
    } else if observations.iter().all(|state| *state == Idle) {
        Idle
    } else {
        Unknown
    }
}

/// Views in one root interrogate the same local app-server, so one successful
/// all-thread query is sufficient unless another view explicitly sees work.
pub(crate) fn aggregate_app_server_views(observations: &[DesktopActivity]) -> DesktopActivity {
    use DesktopActivity::{Busy, Idle, Unknown};
    if observations.contains(&Busy) {
        Busy
    } else if observations.contains(&Idle) {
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
    fn a_confirmed_empty_root_snapshot_is_idle() {
        assert_eq!(aggregate_desktop_roots(&[]), Idle);
    }

    #[test]
    fn every_separate_root_must_be_observed_idle() {
        assert_eq!(aggregate_desktop_roots(&[Idle, Idle]), Idle);
        assert_eq!(aggregate_desktop_roots(&[Idle, Unknown]), Unknown);
        assert_eq!(aggregate_desktop_roots(&[Unknown]), Unknown);
    }

    #[test]
    fn any_busy_root_prevents_switching_even_if_other_roots_are_unknown() {
        assert_eq!(aggregate_desktop_roots(&[Idle, Busy, Unknown]), Busy);
    }

    #[test]
    fn a_root_without_an_answering_view_is_unknown() {
        assert_eq!(aggregate_app_server_views(&[]), Unknown);
        assert_eq!(aggregate_app_server_views(&[Unknown, Unknown]), Unknown);
    }

    #[test]
    fn one_complete_view_can_answer_for_its_local_app_server() {
        assert_eq!(aggregate_app_server_views(&[Unknown, Idle]), Idle);
    }

    #[test]
    fn busy_view_wins_over_an_earlier_idle_observation() {
        assert_eq!(aggregate_app_server_views(&[Idle, Busy, Unknown]), Busy);
    }
}
