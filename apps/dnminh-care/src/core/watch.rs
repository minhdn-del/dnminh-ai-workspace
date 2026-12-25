//! What deserves a word while the window is closed. Rare on purpose: a helper that talks too
//! much gets switched off.

use super::fmt::{DAY, GB, MB};
use super::growth::{Grower, Growth, Period};
use super::personal::{self, Owner};
use super::places::{self, Advice};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// When each thing was last mentioned, in unix seconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Said(BTreeMap<String, i64>);

impl Said {
    /// Has this been left alone for so many days?
    pub fn rested(&self, what: &str, now: i64, days: i64) -> bool {
        // A time in the future comes from a clock that was wrong.
        self.0.get(what).is_none_or(|t| now - t >= days * DAY || *t > now)
    }
    pub fn note(&mut self, what: &str, now: i64) {
        self.0.insert(what.to_owned(), now);
        self.0.retain(|_, t| now - *t < 90 * DAY);
    }
}

/// How often memory ran short while someone used the machine: day number, minutes in use and
/// minutes short, for the last two weeks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pressure(Vec<(i64, u32, u32)>);

impl Pressure {
    /// Percent in use from where Windows has to squeeze apps to carry on.
    pub const SHORT: u8 = 90;

    /// One minute with someone at the machine.
    pub fn note(&mut self, day: i64, load: u8) {
        let short = (load >= Self::SHORT) as u32;
        match self.0.last_mut() {
            Some(d) if d.0 == day => (d.1, d.2) = (d.1 + 1, d.2 + short),
            _ => self.0.push((day, 1, short)),
        }
        self.0.retain(|d| (0..14).contains(&(day - d.0)));
    }

    /// Percent of the last week's use spent short of memory, once ten hours give something to go by.
    pub fn share(&self, today: i64) -> Option<u8> {
        let week = self.0.iter().filter(|d| (0..7).contains(&(today - d.0)));
        let (used, short) = week.fold((0u32, 0u32), |a, d| (a.0 + d.1, a.1 + d.2));
        (used >= 600).then(|| (short as f32 * 100.0 / used as f32).round() as u8)
    }
}

/// Is so little room left that Windows and programs start to suffer?
pub fn is_nearly_full(free: u64, total: u64) -> bool {
    total >= 20 * GB && (free < 5 * GB || free * 20 < total && free < 25 * GB)
}

/// Does it fill up without anyone deciding so? What people save or install does not count.
fn by_itself(w: &Grower) -> bool {
    let low = w.path.to_lowercase();
    let data = [r"\appdata\", r"\programdata\"].iter().any(|p| low.contains(p))
        || low.split('\\').any(|p| p.starts_with('.'))
        || matches!(places::describe(&w.path).advice, Advice::Cache | Advice::Mixed | Advice::Disk);
    data && matches!(personal::owner(&w.path), Owner::App | Owner::Cache) && w.bytes - w.delta >= 100 * MB
}

/// The program data that swelled most, if it is enough to mention and was not mentioned lately.
pub fn swelling(g: &Growth, free: impl Fn(char) -> u64, said: &Said, hidden: &[String], now: i64) -> Option<(Grower, Period)> {
    for (p, least) in [(Period::Day, 4 * GB), (Period::Week, 10 * GB)] {
        // Guesses from creation dates are good enough to look at, not to interrupt anyone.
        if !g.covers(p) {
            continue;
        }
        let hit = g.report(p, 20).into_iter().find(|w| {
            let tight = w.path.chars().next().is_some_and(|d| free(d) < 30 * GB);
            w.delta >= if tight { least / 2 } else { least }
                && by_itself(w)
                && !hidden.iter().any(|h| h.eq_ignore_ascii_case(&w.path))
                && said.rested(&w.path, now, 14)
        });
        if let Some(w) = hit {
            return Some((w, p));
        }
    }
    None
}

/// Names and ids of startup entries met so far, in lower case.
pub type Met = BTreeSet<String>;

/// Is this entry one nobody has seen before, under either of its names?
pub fn is_newcomer(met: &Met, id: &str, name: &str) -> bool {
    !met.contains(&id.to_lowercase()) && !met.contains(&name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_running_short_is_counted_over_a_week_of_use() {
        let mut p = Pressure::default();
        // Three hours on each of two days: too little to say anything.
        for day in [100, 101] {
            for m in 0..180 {
                p.note(day, if m < 60 { 93 } else { 70 });
            }
        }
        assert_eq!(p.share(101), None);
        for day in [102, 103] {
            for _ in 0..180 {
                p.note(day, 95);
            }
        }
        // 120 of the first 360 minutes and all of the next 360.
        assert_eq!(p.share(103), Some(67));
        // A week later the old days no longer count, and after two they are forgotten.
        assert_eq!(p.share(109), None);
        p.note(120, 50);
        assert_eq!(p, Pressure(vec![(120, 1, 0)]));
    }
    use crate::core::growth::{Size, Snapshot};

    const NOW: i64 = 1_800_000_000;

    /// A week of scans: size on the first day and growth per day in MB, and the day it appeared.
    fn week(items: &[(&str, u64, u64, u64)]) -> Growth {
        let mut g = Growth::default();
        for d in 0..=7u64 {
            g.ingest(Snapshot {
                hour: 480_000 + d as u32 * 24,
                items: items
                    .iter()
                    .filter(|x| d >= x.3)
                    .map(|&(p, from, daily, _)| (p.to_owned(), Size { bytes: (from + daily * d) * MB, is_dir: true, ..Default::default() }))
                    .collect(),
                drives: BTreeMap::new(),
            });
        }
        g
    }

    #[test]
    fn only_what_swells_by_itself_is_mentioned() {
        let g = week(&[
            (r"C:\Users\An\Downloads", 5_000, 9_000, 0),
            (r"C:\Program Files\Game", 5_000, 8_000, 0),
            (r"C:\Users\An\AppData\Roaming\ZaloPC", 3_000, 4_500, 0),
            // Installed today.
            (r"C:\Users\An\AppData\Local\Fresh", 0, 1_000, 7),
        ]);
        let plenty = |_| 200 * GB;
        let (w, p) = swelling(&g, plenty, &Said::default(), &[], NOW).expect("Zalo");
        assert_eq!((w.path.as_str(), p), (r"C:\Users\An\AppData\Roaming\ZaloPC", Period::Day));
        // Mentioned once, it rests for two weeks; hidden ones are never mentioned.
        let mut said = Said::default();
        said.note(&w.path, NOW);
        assert!(swelling(&g, plenty, &said, &[], NOW + 3 * DAY).is_none());
        assert!(swelling(&g, plenty, &said, &[], NOW + 15 * DAY).is_some());
        assert!(swelling(&g, plenty, &Said::default(), &[r"c:\users\an\appdata\roaming\zalopc".into()], NOW).is_none());
    }

    #[test]
    fn slow_growth_counts_over_a_week_and_sooner_on_a_small_drive() {
        let g = week(&[(r"C:\Users\An\AppData\Local\CapCut", 1_000, 1_000, 0)]);
        assert!(swelling(&g, |_| 200 * GB, &Said::default(), &[], NOW).is_none());
        let (_, p) = swelling(&g, |_| 9 * GB, &Said::default(), &[], NOW).expect("little room");
        assert_eq!(p, Period::Week);
        let mut young = Growth::default();
        young.ingest(Snapshot {
            hour: 480_000,
            items: [(
                r"C:\Users\An\AppData\Local\CapCut".to_owned(),
                Size { bytes: 50 * GB, fresh: [40 * GB; 3], is_dir: true, written: 0 },
            )]
            .into(),
            drives: BTreeMap::new(),
        });
        assert!(swelling(&young, |_| 9 * GB, &Said::default(), &[], NOW).is_none(), "a guess");
    }

    #[test]
    fn nearly_full_means_trouble() {
        for (free, total, full) in [(4, 119, true), (6, 237, true), (12, 237, false), (40, 1863, false), (20, 931, true), (1, 15, false)] {
            assert_eq!(is_nearly_full(free * GB, total * GB), full, "{free} of {total}");
        }
    }

    #[test]
    fn newcomers_are_new_by_id_and_by_name() {
        let met: Met = ["zalo", "edgeautolaunch_1"].map(String::from).into();
        assert!(is_newcomer(&met, "Zoom", "Zoom Workplace"));
        assert!(!is_newcomer(&met, "ZaloUpdate", "Zalo"));
        assert!(!is_newcomer(&met, "EdgeAutoLaunch_1", "Microsoft Edge"));
    }
}
