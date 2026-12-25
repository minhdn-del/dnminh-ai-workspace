//! Budget the disruption of reclaiming idle working sets.
use super::apps::{Group, State};
use super::fmt::MB;
use super::knowledge::Role;

#[derive(Default)]
pub struct PressureGate {
    above_since: Option<u64>,
}

impl PressureGate {
    /// Short spikes are common when switching apps. The OS signal bypasses the delay.
    pub fn ready(&mut self, seconds: u64, load: u8, limit: u8, low: bool) -> bool {
        if load < limit {
            self.above_since = None;
            return false;
        }
        let start = *self.above_since.get_or_insert(seconds);
        low || seconds.saturating_sub(start) >= 15
    }
}

pub fn candidates(groups: &[Group], asked: bool) -> Vec<&Group> {
    let mut list: Vec<_> = groups
        .iter()
        .filter(|g| {
            g.can_trim(asked)
                && !matches!(g.role, Some(Role::Vpn | Role::Remote | Role::Cloud | Role::Downloader | Role::Signer | Role::Resident))
                && g.unused.is_none_or(|s| s >= if asked { 60 } else { 240 })
                && (asked || g.cpu < 0.5 && g.io < 128 * 1024)
        })
        .collect();
    list.sort_by_key(|g| {
        (
            match g.state {
                State::Idle => 0,
                State::Minimized => 1,
                _ => 2,
            },
            std::cmp::Reverse(g.memory),
        )
    });
    list
}

/// Estimated upper bound, checked again against real available memory between applications.
pub fn budget(total: u64, available: u64, limit: u8, asked: bool) -> u64 {
    let target = total.saturating_mul(103u64.saturating_sub(limit as u64)) / 100;
    let need = target.saturating_sub(available);
    if asked {
        need.clamp(512 * MB, 4096 * MB)
    } else {
        need.min(2048 * MB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_spikes_and_respects_threshold() {
        let mut p = PressureGate::default();
        assert!(!p.ready(0, 85, 80, false));
        assert!(!p.ready(13, 84, 80, false));
        assert!(!p.ready(14, 60, 80, true));
        assert!(!p.ready(16, 84, 80, false));
        assert!(p.ready(32, 84, 80, false));
        assert!(PressureGate::default().ready(0, 94, 90, true));
    }
    #[test]
    fn targets_only_the_shortfall_and_limits_work() {
        assert_eq!(budget(10000 * MB, 1900 * MB, 80, false), 400 * MB);
        assert_eq!(budget(10000 * MB, 3000 * MB, 80, false), 0);
        assert_eq!(budget(100000 * MB, 100 * MB, 80, false), 2048 * MB);
        assert_eq!(budget(10000 * MB, 3000 * MB, 80, true), 512 * MB);
    }
}
