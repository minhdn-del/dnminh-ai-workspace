//! A pending account change never earns permission to stop a busy/unknown session.
//! Kept dependency-free so the deadline and fail-closed decisions can be tested
//! without a desktop, credentials, network or a Tauri event loop.

use std::time::Duration;

pub(super) const MAX_IDLE_WAIT: Duration = Duration::from_secs(10 * 60);
pub(super) const POLL_INTERVAL: Duration = Duration::from_secs(3);
pub(super) const PROBE_TIMEOUT: Duration = Duration::from_secs(8);

pub(super) const SESSION_BUSY: &str = "CODEX_SWITCH_SESSION_BUSY";
pub(super) const ACTIVITY_UNKNOWN: &str = "CODEX_SWITCH_ACTIVITY_UNKNOWN";
pub(super) const WAIT_TIMEOUT: &str = "CODEX_SWITCH_IDLE_TIMEOUT";

#[derive(Debug, PartialEq, Eq)]
pub(super) enum IdleDecision {
    Ready,
    Wait,
    Refuse(&'static str),
}

pub(super) fn decide(reason: Option<&str>, elapsed: Duration) -> IdleDecision {
    // A deadline only cancels the pending change. It must never force a stop.
    if elapsed >= MAX_IDLE_WAIT {
        return IdleDecision::Refuse(WAIT_TIMEOUT);
    }
    match reason {
        None => IdleDecision::Ready,
        Some("desktop_busy" | "cli_busy") => IdleDecision::Wait,
        Some(_) => IdleDecision::Refuse(ACTIVITY_UNKNOWN),
    }
}

pub(super) fn require_idle(reason: Option<&str>) -> Result<(), String> {
    match decide(reason, Duration::ZERO) {
        IdleDecision::Ready => Ok(()),
        IdleDecision::Wait => Err(SESSION_BUSY.to_owned()),
        IdleDecision::Refuse(error) => Err(error.to_owned()),
    }
}

/// A saved launch mode cannot hide another consumer of the same profile.
/// Unknown ownership takes precedence over a waitable, known busy consumer.
pub(crate) fn combine_profile_block_reasons(
    desktop: Option<&'static str>,
    cli: Option<&'static str>,
) -> Option<&'static str> {
    [desktop, cli].into_iter().flatten()
        .find(|reason| !matches!(*reason, "desktop_busy" | "cli_busy"))
        .or(desktop)
        .or(cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_turn_stays_protected_until_a_fresh_idle_observation() {
        for reason in ["desktop_busy", "cli_busy"] {
            for elapsed in [Duration::ZERO, Duration::from_secs(599)] {
                assert_eq!(decide(Some(reason), elapsed), IdleDecision::Wait);
            }
            assert_eq!(require_idle(Some(reason)), Err(SESSION_BUSY.into()));
        }
        assert_eq!(decide(None, Duration::from_secs(20)), IdleDecision::Ready);
        assert_eq!(require_idle(None), Ok(()));
    }

    #[test]
    fn timeout_cancels_even_if_the_last_observation_says_idle() {
        for reason in [None, Some("desktop_busy"), Some("cli_busy"), Some("unknown")] {
            assert_eq!(decide(reason, MAX_IDLE_WAIT), IdleDecision::Refuse(WAIT_TIMEOUT));
        }
    }

    #[test]
    fn unavailable_or_new_protocol_states_never_authorize_mutation() {
        for reason in ["desktop_activity_unknown", "cli_activity_unknown", "launch_mode_unavailable", "probe_timeout", "new_status"] {
            assert_eq!(decide(Some(reason), Duration::ZERO), IdleDecision::Refuse(ACTIVITY_UNKNOWN));
            assert_eq!(require_idle(Some(reason)), Err(ACTIVITY_UNKNOWN.into()));
        }
    }

    #[test]
    fn either_runtime_can_protect_a_shared_profile_without_a_saved_mode() {
        assert_eq!(combine_profile_block_reasons(None, None), None);
        assert_eq!(combine_profile_block_reasons(None, Some("cli_busy")), Some("cli_busy"));
        assert_eq!(combine_profile_block_reasons(Some("desktop_busy"), None), Some("desktop_busy"));
        assert_eq!(combine_profile_block_reasons(Some("desktop_busy"), Some("cli_busy")), Some("desktop_busy"));
    }

    #[test]
    fn unknown_ownership_is_reported_instead_of_waiting_on_the_other_runtime() {
        for reasons in [
            (Some("desktop_busy"), Some("cli_activity_unknown")),
            (Some("desktop_activity_unknown"), Some("cli_busy")),
        ] {
            let reason = combine_profile_block_reasons(reasons.0, reasons.1);
            assert_eq!(decide(reason, Duration::ZERO), IdleDecision::Refuse(ACTIVITY_UNKNOWN));
        }
    }
}
