//! Measuring what came back after apps let go of memory.
//!
//! Windows does not hand it over at once. With memory compression, the normal case, it starts after
//! about a second and is done within two or three; without it, everything is written to disk first.

/// Follows the available memory until it stops rising.
pub struct Settle {
    before: u64,
    best: u64,
    cap: u64,
    /// How far it had come when it last rose noticeably, and when that was, in seconds since the start.
    mark: u64,
    rose: f32,
    /// Seconds to wait even if nothing seems to happen.
    least: f32,
}

const STEP: u64 = 8 << 20;

impl Settle {
    /// Memory of closed apps is free right away.
    pub fn after_closing(available: u64) -> Settle {
        Settle { before: available, cap: u64::MAX, best: 0, mark: 0, rose: 0.0, least: 0.5 }
    }

    pub fn after_trimming(available: u64) -> Settle {
        Settle { least: 2.2, ..Settle::after_closing(available) }
    }

    pub fn capped(mut self, bytes: u64) -> Self {
        self.cap = bytes;
        self
    }

    /// The most seen so far.
    pub fn best(&self) -> u64 {
        self.best
    }

    /// How much more there is than before, once that has settled.
    pub fn look(&mut self, seconds: f32, available: u64) -> Option<u64> {
        let now = available.saturating_sub(self.before).min(self.cap);
        if now > self.mark + STEP {
            (self.mark, self.rose) = (now, seconds);
        }
        self.best = self.best.max(now);
        let calm = seconds >= self.least && seconds - self.rose >= 0.7;
        (calm || seconds >= 6.0).then_some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs over (seconds, available MB) and returns when it settled and on what.
    fn run(mut s: Settle, seen: &[(f32, u64)]) -> Option<(f32, u64)> {
        let mut t = 0.0;
        while t < 9.0 {
            t += 0.2;
            let mb = seen.iter().rev().find(|x| x.0 <= t).map_or(seen[0].1, |x| x.1);
            if let Some(n) = s.look(t, mb << 20) {
                return Some(((t * 10.0).round() / 10.0, n >> 20));
            }
        }
        None
    }

    #[test]
    fn ignores_unrelated_memory_gains() {
        let mut s = Settle::after_trimming(1000).capped(100);
        assert_eq!(s.look(3.0, 3000), Some(100));
        assert_eq!(s.best(), 100);
    }

    #[test]
    fn waits_for_windows_to_compress() {
        // Measured on Windows 11 with 2 GB let go: nothing for most of a second, then nearly all of it.
        let seen = [(0.0, 11158), (0.3, 11167), (1.0, 11359), (1.4, 12100), (2.0, 13092), (4.0, 13090)];
        let (t, mb) = run(Settle::after_trimming(11152 << 20), &seen).unwrap();
        assert!((2.6..3.0).contains(&t) && mb == 1940, "{t} s, {mb} MB");
    }

    #[test]
    fn gives_up_in_time() {
        // Without compression it goes to disk and keeps rising for half a minute.
        let seen: Vec<(f32, u64)> = (0..90).map(|i| (i as f32 / 10.0, 11458 + i * 2)).collect();
        let (t, mb) = run(Settle::after_trimming(11458 << 20), &seen).unwrap();
        assert!((6.0..6.3).contains(&t) && mb > 110, "{t} s, {mb} MB");
        assert_eq!(run(Settle::after_trimming(500 << 20), &[(0.0, 500), (1.0, 480)]), Some((2.2, 0)));
    }

    #[test]
    fn closing_is_answered_at_once() {
        let (t, mb) = run(Settle::after_closing(1000 << 20), &[(0.0, 1000), (0.1, 1400)]).unwrap();
        assert!(t < 1.2 && mb == 400, "{t} s, {mb} MB");
    }
}
