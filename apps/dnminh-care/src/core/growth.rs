//! Remembers how big files and folders were, and explains where disk space went.

use super::fmt::MB;
use super::places;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Only files at least this big are followed one by one.
pub const FILE_MIN: u64 = 16 * MB;
/// Folders below this total are not stored.
pub const DIR_MIN: u64 = 48 * MB;
const KEEP_HOURS: u32 = 24 * 100;
const MAX_POINTS: usize = 48;

/// Size of one file or folder at scan time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub bytes: u64,
    /// Bytes in files that appeared during the last 1, 7 and 30 days.
    pub fresh: [u64; 3],
    pub is_dir: bool,
    /// Last write, hours since 1970.
    pub written: u32,
}

/// Result of walking the disks once.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Hours since 1970.
    pub hour: u32,
    pub items: HashMap<String, Size>,
    /// Drive letter -> (free, total).
    pub drives: BTreeMap<char, (u64, u64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Track {
    dir: bool,
    /// First scan that saw it.
    since: u32,
    /// (hour, bytes); consecutive equal sizes are not repeated.
    pts: Vec<(u32, u64)>,
    /// Estimate from creation dates, used until enough history exists.
    fresh: [u64; 3],
    written: u32,
}

impl Track {
    fn now(&self) -> u64 {
        self.pts.last().map_or(0, |p| p.1)
    }
    /// Size at a past moment, or None when it was not known yet.
    fn at(&self, hour: u32) -> Option<u64> {
        self.pts.iter().rev().find(|p| p.0 <= hour).map(|p| p.1)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Growth {
    version: u32,
    /// Hours of past scans, oldest first.
    scans: Vec<u32>,
    tracks: HashMap<String, Track>,
    /// Drive -> (hour, free bytes)
    free: BTreeMap<char, Vec<(u32, u64)>>,
}

/// A folder or file that takes a noticeable share of its surroundings.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub path: String,
    pub is_dir: bool,
    pub bytes: u64,
    /// Something inside it is known as well.
    pub open: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Makeup {
    /// Largest first.
    pub parts: Vec<Part>,
    /// Everything too small to stand on its own.
    pub rest: u64,
}

/// One line of the growth report.
#[derive(Clone, Debug, PartialEq)]
pub struct Grower {
    pub path: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub delta: u64,
    /// Relative sizes over the period, oldest first, for a small chart.
    pub trend: Vec<f32>,
    /// True until real measurements cover the period.
    pub estimated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Period {
    Day,
    Week,
    Month,
}

impl Period {
    pub fn hours(self) -> u32 {
        match self {
            Period::Day => 24,
            Period::Week => 24 * 7,
            Period::Month => 24 * 30,
        }
    }
    fn slot(self) -> usize {
        self as usize
    }
}

fn parent(path: &str) -> Option<&str> {
    let at = path.trim_end_matches('\\').rfind('\\')?;
    Some(if at <= 2 { &path[..3.min(path.len())] } else { &path[..at] })
}

impl Growth {
    pub fn is_empty(&self) -> bool {
        self.scans.is_empty()
    }

    pub fn last_scan(&self) -> Option<u32> {
        self.scans.last().copied()
    }

    pub fn ingest(&mut self, s: Snapshot) {
        self.version = 1;
        let h = s.hour;
        // Scans within the same hour replace each other.
        if self.scans.last() != Some(&h) {
            self.scans.push(h);
        }
        let floor = h.saturating_sub(KEEP_HOURS);
        self.scans.retain(|x| *x >= floor);

        for (path, size) in s.items {
            let t = self.tracks.entry(path).or_insert_with(|| Track { dir: size.is_dir, since: h, pts: vec![], fresh: [0; 3], written: 0 });
            t.dir = size.is_dir;
            t.fresh = size.fresh;
            t.written = size.written;
            match t.pts.last_mut() {
                Some(p) if p.0 == h => p.1 = size.bytes,
                Some(p) if p.1.abs_diff(size.bytes) < 256 * 1024 => {}
                _ => t.pts.push((h, size.bytes)),
            }
            thin(&mut t.pts, floor);
            // Mark as present in this scan.
            t.since |= SEEN;
        }
        // Items missing from this scan were deleted, moved, or shrank below the limit.
        self.tracks.retain(|_, t| t.since & SEEN != 0);
        for t in self.tracks.values_mut() {
            t.since &= !SEEN;
        }
        for (d, (free, _)) in s.drives {
            let v = self.free.entry(d).or_default();
            match v.last_mut() {
                Some(p) if p.0 == h => p.1 = free,
                _ => v.push((h, free)),
            }
            v.retain(|p| p.0 >= floor);
        }
    }

    /// Does recorded history reach back far enough for this period?
    pub fn covers(&self, p: Period) -> bool {
        match (self.scans.first(), self.scans.last()) {
            // Three quarters of the period is close enough to call it measured.
            (Some(a), Some(b)) => (b - a) * 4 >= p.hours() * 3,
            _ => false,
        }
    }

    fn delta(&self, t: &Track, p: Period, measured: bool) -> u64 {
        let now = self.last_scan().unwrap_or(0);
        if !measured {
            return t.fresh[p.slot()].min(t.now());
        }
        let from = now.saturating_sub(p.hours());
        let before = match t.at(from) {
            Some(b) => b,
            // Appeared after the period began: everything in it is new.
            None if t.since > from && self.scans.first().is_some_and(|f| *f < t.since) => 0,
            None => t.pts.first().map_or(0, |x| x.1),
        };
        t.now().saturating_sub(before)
    }

    /// The nearest folder above that is followed too.
    fn owner<'a>(&self, path: &'a str) -> Option<&'a str> {
        let mut up = parent(path)?;
        loop {
            if up != path && self.tracks.contains_key(up) {
                return Some(up);
            }
            if up.len() <= 3 {
                return None;
            }
            up = parent(up)?;
        }
    }

    /// Paths of all followed files.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.tracks.iter().filter(|t| !t.1.dir).map(|t| t.0.as_str())
    }

    /// What a drive or folder is made of. Broad folders such as AppData are looked through.
    pub fn makeup(&self, root: &str, limit: usize) -> Makeup {
        self.children(root, Some(limit))
    }

    /// All tracked children, including those too small to have a readable tile.
    pub fn listing(&self, root: &str) -> Makeup {
        self.children(root, None)
    }

    fn children(&self, root: &str, limit: Option<usize>) -> Makeup {
        let Some(top) = self.tracks.get(root) else { return Makeup::default() };
        let mut kids: HashMap<&str, Vec<&str>> = HashMap::new();
        for path in self.tracks.keys().filter(|p| p.starts_with(root) && *p != root) {
            if let Some(up) = self.owner(path) {
                kids.entry(up).or_default().push(path);
            }
        }
        let mut parts: Vec<(&str, &Track)> = Vec::new();
        let mut open = vec![root];
        while let Some(path) = open.pop() {
            for k in kids.get(path).into_iter().flatten() {
                if kids.contains_key(k) && places::is_container(k) {
                    open.push(k);
                } else {
                    parts.push((k, &self.tracks[*k]));
                }
            }
        }
        parts.sort_by(|a, b| b.1.now().cmp(&a.1.now()).then(a.0.cmp(b.0)));
        let floor = top.now() / 250;
        if let Some(n) = limit {
            parts.truncate(n.min(parts.iter().take_while(|p| p.1.now() > floor).count()));
        }
        let sum: u64 = parts.iter().map(|p| p.1.now()).sum();
        Makeup {
            parts: parts
                .into_iter()
                .map(|(p, t)| Part { path: p.to_owned(), is_dir: t.dir, bytes: t.now(), open: kids.contains_key(p) })
                .collect(),
            rest: top.now().saturating_sub(sum),
        }
    }

    /// Goes on down while a folder holds a single thing worth showing.
    pub fn enter(&self, path: &str) -> String {
        let mut at = path.to_owned();
        for _ in 0..8 {
            let m = self.makeup(&at, 2);
            match &m.parts[..] {
                [only] if only.open && only.bytes / 19 >= m.rest => at = only.path.clone(),
                _ => break,
            }
        }
        at
    }

    /// Where space went during the period: the most specific folders or files that explain it.
    pub fn report(&self, p: Period, limit: usize) -> Vec<Grower> {
        let measured = self.covers(p);
        let min = match p {
            Period::Day => 20 * MB,
            Period::Week => 50 * MB,
            Period::Month => 100 * MB,
        };
        let grown: HashMap<&str, u64> =
            self.tracks.iter().map(|(path, t)| (path.as_str(), self.delta(t, p, measured))).filter(|x| x.1 >= min).collect();
        let mut kids: HashMap<&str, Vec<(&str, u64)>> = HashMap::new();
        let mut roots: Vec<(&str, u64)> = Vec::new();
        for (path, d) in &grown {
            // A folder may stand still as a whole, because something else in it was deleted.
            let mut up = self.owner(path);
            while let Some(q) = up.filter(|q| !grown.contains_key(q)) {
                up = self.owner(q);
            }
            match up {
                Some(q) => kids.entry(q).or_default().push((path, *d)),
                None => roots.push((path, *d)),
            }
        }
        let mut found: Vec<(&str, u64)> = Vec::new();
        for (r, d) in roots {
            explain(r, d, &kids, &mut found, 0);
        }
        found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        found.truncate(limit);
        found
            .into_iter()
            .map(|(path, delta)| {
                let t = &self.tracks[path];
                Grower {
                    path: path.to_owned(),
                    is_dir: t.dir,
                    bytes: t.now(),
                    delta,
                    trend: self.trend(t, p, measured),
                    estimated: !measured,
                }
            })
            .collect()
    }

    fn trend(&self, t: &Track, p: Period, measured: bool) -> Vec<f32> {
        const N: usize = 14;
        let now = self.last_scan().unwrap_or(0);
        let sizes: Vec<f64> = if measured {
            let start = now.saturating_sub(p.hours());
            (0..N)
                .map(|i| {
                    let h = start + (p.hours() as usize * i / (N - 1)) as u32;
                    t.at(h).unwrap_or(if h < t.since { 0 } else { t.now() }) as f64
                })
                .collect()
        } else {
            // Rebuild a plausible curve from what appeared 30, 7 and 1 days ago.
            let end = t.now() as f64;
            let knots = [
                (30.0 * 24.0, end - t.fresh[2] as f64),
                (7.0 * 24.0, end - t.fresh[1] as f64),
                (24.0, end - t.fresh[0] as f64),
                (0.0, end),
            ];
            (0..N)
                .map(|i| {
                    let ago = p.hours() as f64 * (1.0 - i as f64 / (N - 1) as f64);
                    let k = knots.windows(2).find(|w| ago <= w[0].0 && ago >= w[1].0).unwrap_or(&knots[2..4]);
                    let f = if k[0].0 > k[1].0 { (k[0].0 - ago) / (k[0].0 - k[1].0) } else { 1.0 };
                    k[0].1 + (k[1].1 - k[0].1) * f
                })
                .collect()
        };
        let (lo, hi) = sizes.iter().fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(1.0);
        sizes.iter().map(|v| ((v - lo) / span) as f32).collect()
    }

    /// Days until a drive is full at the pace of recent weeks.
    pub fn days_left(&self, drive: char) -> Option<u32> {
        let v = self.free.get(&drive)?;
        let last = v.last()?;
        let recent: Vec<&(u32, u64)> = v.iter().filter(|p| p.0 + 24 * 30 >= last.0).collect();
        let first = recent.first()?;
        if recent.len() < 4 || last.0 - first.0 < 24 * 5 {
            return None;
        }
        // Least squares keeps one big download from setting the pace.
        let n = recent.len() as f64;
        let (mx, my) = recent.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 as f64 / n, a.1 + p.1 as f64 / n));
        let (mut sxy, mut sxx) = (0.0, 0.0);
        for p in &recent {
            let dx = p.0 as f64 - mx;
            sxy += dx * (p.1 as f64 - my);
            sxx += dx * dx;
        }
        let per_day = -sxy / sxx * 24.0;
        // Below 100 MB a day the forecast is noise.
        (per_day > 100.0 * MB as f64).then(|| (last.1 as f64 / per_day) as u32).filter(|d| *d <= 120)
    }

    /// Forgets a path the user deleted, so the list updates at once.
    pub fn forget(&mut self, path: &str) {
        let gone = self.tracks.get(path).map_or(0, Track::now);
        let prefix = format!("{path}\\");
        self.tracks.retain(|p, _| p != path && !p.starts_with(&prefix));
        let hour = self.last_scan().unwrap_or(0);
        let mut up = parent(path);
        while let Some(q) = up {
            if let Some(t) = self.tracks.get_mut(q) {
                let left = t.now().saturating_sub(gone);
                for f in &mut t.fresh {
                    *f = f.saturating_sub(gone).min(left);
                }
                match t.pts.last_mut() {
                    Some(p) if p.0 == hour => p.1 = left,
                    _ => t.pts.push((hour, left)),
                }
            }
            let next = parent(q);
            up = if next == Some(q) || q.len() <= 3 { None } else { next };
        }
    }

    /// Largest single files, biggest first.
    pub fn big_files(&self, min: u64, limit: usize, wanted: impl Fn(&str) -> bool) -> Vec<(String, u64, u32)> {
        let mut v: Vec<(String, u64, u32)> = self
            .tracks
            .iter()
            .filter(|(p, t)| !t.dir && t.now() >= min && wanted(p))
            .map(|(p, t)| (p.clone(), t.now(), t.written))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(limit);
        v
    }
}

/// High bit of `since` marks tracks touched by the current scan.
const SEEN: u32 = 1 << 31;

fn thin(pts: &mut Vec<(u32, u64)>, floor: u32) {
    // Keep the newest point before the cut-off as the baseline.
    let first = pts.iter().rposition(|p| p.0 <= floor).unwrap_or(0);
    pts.drain(..first);
    if pts.len() > MAX_POINTS {
        // Old half loses every other point; recent history stays exact.
        let half = pts.len() / 2;
        let mut i = 0;
        pts.retain(|_| {
            i += 1;
            i > half || i % 2 == 1
        });
    }
}

/// Walks down while one child accounts for most of the growth.
fn explain<'a>(path: &'a str, delta: u64, kids: &HashMap<&'a str, Vec<(&'a str, u64)>>, out: &mut Vec<(&'a str, u64)>, depth: usize) {
    // What lies inside a cache or a part of Windows means nothing to anyone.
    let Some(children) = kids.get(path).filter(|_| !places::is_whole(path)) else {
        if !places::is_container(path) {
            out.push((path, delta));
        }
        return;
    };
    if depth > 40 {
        out.push((path, delta));
        return;
    }
    let best = children.iter().map(|c| c.1).max().unwrap_or(0);
    let sum: u64 = children.iter().map(|c| c.1).sum();
    let container = places::is_container(path);
    if container || best as f64 >= delta as f64 * 0.75 {
        for (c, d) in children {
            explain(c, *d, kids, out, depth + 1);
        }
    } else if children.len() <= 3 && sum as f64 >= delta as f64 * 0.9 {
        // Two or three clear culprits say more than their parent.
        for (c, d) in children {
            explain(c, *d, kids, out, depth + 1);
        }
    } else {
        out.push((path, delta));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fmt::GB;

    #[test]
    fn a_drive_is_made_of_things_people_know() {
        let mut g = Growth::default();
        g.ingest(snap(
            0,
            &[
                (r"C:\", true, 100_000),
                (r"C:\Users", true, 70_000),
                (r"C:\Users\an", true, 70_000),
                (r"C:\Users\an\Downloads", true, 30_000),
                (r"C:\Users\an\Downloads\phim.mkv", false, 9_000),
                (r"C:\Users\an\AppData", true, 38_000),
                (r"C:\Users\an\AppData\Local", true, 37_000),
                (r"C:\Users\an\AppData\Local\CapCut", true, 20_000),
                (r"C:\Users\an\AppData\Local\Tiny", true, 60),
                (r"C:\Program Files", true, 25_000),
                (r"C:\Program Files\Adobe", true, 24_000),
                (r"C:\pagefile.sys", false, 4_000),
            ],
        ));
        let m = g.makeup(r"C:\", 40);
        let names: Vec<&str> = m.parts.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(names, [r"C:\Users\an\Downloads", r"C:\Program Files\Adobe", r"C:\Users\an\AppData\Local\CapCut", r"C:\pagefile.sys"]);
        assert_eq!(m.rest, (100_000 - 30_000 - 24_000 - 20_000 - 4_000) * MB);
        assert_eq!(m.parts.iter().map(|p| p.open).collect::<Vec<_>>(), [true, false, false, false]);
        let inner = g.makeup(r"C:\Users\an\Downloads", 40);
        assert_eq!((inner.parts.len(), inner.rest), (1, 21_000 * MB));
        assert_eq!(g.makeup(r"C:\", 2).parts.len(), 2);
        let list = g.listing(r"C:\");
        assert_eq!(list.parts.len(), 5);
        assert_eq!(list.parts.last().unwrap().bytes, 60 * MB);
        assert_eq!(g.enter(r"C:\Users\an\Downloads"), r"C:\Users\an\Downloads");
        assert_eq!(g.makeup(r"E:\", 9), Makeup::default());
        assert_eq!(g.files().count(), 2);
    }

    #[test]
    fn folders_with_a_single_thing_inside_are_passed() {
        let mut g = Growth::default();
        g.ingest(snap(
            0,
            &[
                (r"C:\VS", true, 31_000),
                (r"C:\VS\18", true, 30_990),
                (r"C:\VS\18\Enterprise", true, 30_980),
                (r"C:\VS\18\Enterprise\VC", true, 9_000),
                (r"C:\VS\18\Enterprise\Common7", true, 20_000),
            ],
        ));
        assert_eq!(g.enter(r"C:\VS"), r"C:\VS\18\Enterprise");
        assert_eq!(g.enter(r"C:\VS\18\Enterprise\VC"), r"C:\VS\18\Enterprise\VC");
    }

    #[test]
    fn deleting_something_does_not_hide_what_grows_beside_it() {
        let mut g = Growth::default();
        let (dl, zalo) = (r"C:\Users\an\Downloads", r"C:\Users\an\AppData\Roaming\ZaloPC");
        for d in 0..8u32 {
            let (film, grown) = (if d < 4 { 20_000 } else { 0 }, d as u64 * 500);
            let mut items = vec![
                (r"C:\", true, 90_000 + film + grown),
                (r"C:\Users", true, 60_000 + film + grown),
                (r"C:\Users\an", true, 60_000 + film + grown),
                (dl, true, 1_000 + film),
                (r"C:\Users\an\AppData", true, 9_000 + grown),
                (r"C:\Users\an\AppData\Roaming", true, 8_000 + grown),
                (zalo, true, 3_000 + grown),
            ];
            if film > 0 {
                items.push((r"C:\Users\an\Downloads\phim.mkv", false, film));
            }
            g.ingest(snap(d, &items));
        }
        let r = g.report(Period::Week, 9);
        assert_eq!(r.iter().map(|x| (x.path.as_str(), x.delta / MB)).collect::<Vec<_>>(), [(zalo, 3_500)]);
    }

    #[test]
    fn a_known_place_is_blamed_as_a_whole() {
        let mut g = Growth::default();
        let base = r"C:\ProgramData\Microsoft\Windows Defender";
        let (a, b) = (format!(r"{base}\Scans"), format!(r"{base}\Definition Updates"));
        for d in 0..8u32 {
            let mb = d as u64 * 40;
            g.ingest(snap(
                d,
                &[
                    (r"C:\", true, 50_000 + 2 * mb),
                    (r"C:\ProgramData", true, 900 + 2 * mb),
                    (r"C:\ProgramData\Microsoft", true, 800 + 2 * mb),
                    (base, true, 500 + 2 * mb),
                    (&a, true, 200 + mb),
                    (&b, true, 200 + mb),
                ],
            ));
        }
        let r = g.report(Period::Week, 9);
        assert_eq!(r.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), [base]);
    }

    const H0: u32 = 480_000;

    fn snap(day: u32, items: &[(&str, bool, u64)]) -> Snapshot {
        Snapshot {
            hour: H0 + day * 24,
            items: items.iter().map(|(p, d, mb)| ((*p).to_owned(), Size { bytes: mb * MB, is_dir: *d, ..Default::default() })).collect(),
            drives: BTreeMap::from([('C', ((100 * GB).saturating_sub(day as u64 * GB), 200 * GB))]),
        }
    }

    const U: &str = r"C:\Users\an";

    #[test]
    fn blames_the_most_specific_place() {
        let zalo = format!(r"{U}\AppData\Local\ZaloPC");
        let media = format!(r"{U}\AppData\Local\ZaloPC\media");
        let docs = format!(r"{U}\Documents");
        let mut g = Growth::default();
        for d in 0..=7u32 {
            let x = d as u64 * 500;
            g.ingest(snap(
                d,
                &[
                    (r"C:\", true, 90_000 + x),
                    (U, true, 50_000 + x),
                    (&format!(r"{U}\AppData"), true, 20_000 + x),
                    (&format!(r"{U}\AppData\Local"), true, 10_000 + x),
                    (&zalo, true, 2_000 + x),
                    (&media, true, 1_000 + x),
                    (&docs, true, 9_000),
                ],
            ));
        }
        let r = g.report(Period::Week, 10);
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!((r[0].path.as_str(), r[0].delta, r[0].estimated), (media.as_str(), 3500 * MB, false));
        assert!(r[0].trend.first().unwrap() < r[0].trend.last().unwrap());
        assert_eq!(g.report(Period::Day, 10)[0].delta, 500 * MB);
    }

    #[test]
    fn folder_is_named_when_many_children_grow() {
        let dl = format!(r"{U}\Downloads");
        let kids: Vec<String> = (0..6).map(|i| format!(r"{dl}\film{i}.mkv")).collect();
        let mut g = Growth::default();
        for d in 0..=7u32 {
            let mut items = vec![(dl.as_str(), true, 1000 + d as u64 * 600)];
            for k in kids.iter().take(d.saturating_sub(1) as usize) {
                items.push((k, false, 600));
            }
            g.ingest(snap(d, &items));
        }
        let r = g.report(Period::Week, 10);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].path, dl);
    }

    #[test]
    fn first_scan_estimates_from_file_dates() {
        let mut g = Growth::default();
        let mut s = snap(0, &[]);
        let dl = format!(r"{U}\Downloads");
        s.items.insert(dl.clone(), Size { bytes: 9 * GB, fresh: [100 * MB, 3 * GB, 5 * GB], is_dir: true, written: 0 });
        g.ingest(s);
        let r = g.report(Period::Week, 5);
        assert_eq!((r[0].path.as_str(), r[0].delta, r[0].estimated), (dl.as_str(), 3 * GB, true));
        assert_eq!(g.report(Period::Month, 5)[0].delta, 5 * GB);
        assert!(r[0].trend.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn new_items_count_in_full_and_deleted_ones_vanish() {
        let f = r"D:\may ao\disk.vhdx";
        let mut g = Growth::default();
        for d in 0..8u32 {
            let mut i = vec![(r"D:\cu", true, 500)];
            if d >= 6 {
                i.push((f, false, 4000));
            }
            g.ingest(snap(d, &i));
        }
        let r = g.report(Period::Week, 5);
        assert_eq!((r.len(), r[0].path.as_str(), r[0].delta), (1, f, 4000 * MB));
        g.ingest(snap(8, &[(r"D:\cu", true, 500)]));
        assert!(g.report(Period::Week, 5).is_empty());
    }

    #[test]
    fn forecast() {
        let mut g = Growth::default();
        for d in 0..10 {
            g.ingest(snap(d, &[]));
        }
        // 91 GB left, losing 1 GB a day.
        assert_eq!(g.days_left('C'), Some(91));
        assert_eq!(g.days_left('D'), None);
        let mut calm = Growth::default();
        calm.ingest(snap(0, &[]));
        assert_eq!(calm.days_left('C'), None);
    }

    #[test]
    fn forgetting_updates_parents() {
        let dl = format!(r"{U}\Downloads");
        let f = format!(r"{dl}\a.iso");
        let mut g = Growth::default();
        g.ingest(snap(0, &[(&dl, true, 5000), (&f, false, 4000)]));
        g.forget(&f);
        assert!(g.big_files(MB, 9, |_| true).is_empty());
        assert_eq!(g.tracks[&dl].now(), 1000 * MB);
    }

    #[test]
    fn history_stays_small() {
        let mut g = Growth::default();
        for d in 0..400u32 {
            g.ingest(snap(d, &[(r"D:\log.txt", false, 100 + d as u64)]));
        }
        assert!(g.tracks[r"D:\log.txt"].pts.len() <= MAX_POINTS + 1);
        assert!(g.scans.len() <= 101);
        assert_eq!(g.report(Period::Month, 5).len(), 0, "30 MB in a month is not worth showing");
    }

    #[test]
    fn parents() {
        assert_eq!(parent(r"C:\a\b"), Some(r"C:\a"));
        assert_eq!(parent(r"C:\a"), Some(r"C:\"));
        assert_eq!(parent(r"C:\"), None);
    }
}
