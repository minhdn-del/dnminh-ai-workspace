//! Decides where every item in a messy folder should go, and which ones are no longer needed.
//!
//! Nothing here touches the disk. The result is a plan the user can look over first.

use super::areas::{Book, Inner, Item, Seg, Verdict};
use super::category::{self, Category};
use super::fmt::{DAY, HOUR, MB};
use super::text::{fold, is_installer_noise, meaningful, split_ext, tokens};
pub use super::text::{safe_folder_name, strip_copy_mark};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One item to find a place for: a file, or a folder that moves as one block.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    /// Folder it lies in: empty for the folder being organised, a path below it for a download
    /// folder or an old folder that is being opened up, a full path for one somewhere else.
    pub dir: String,
    pub is_dir: bool,
    /// For a folder, what the files right inside it add up to.
    pub size: u64,
    pub created: i64,
    pub modified: i64,
    pub accessed: i64,
    pub hidden: bool,
    /// Online-only cloud file; reading it would download it.
    pub cloud: bool,
    /// Open in another program.
    pub locked: bool,
    pub empty_dir: bool,
    /// Page the download was started from, e.g. "drive.google.com".
    pub host: String,
    /// Server that sent the bytes, when it is another one.
    pub server: String,
    /// Product name stored inside an installer.
    pub product: String,
    /// The program identifies itself as a setup.
    pub installer: bool,
    /// A folder a chat app keeps for itself. It is never opened.
    pub chat: bool,
    /// A folder that holds a git repository.
    pub repo: bool,
    /// On another drive than the folder being organised: moving it would mean copying it.
    pub far: bool,
    /// Already in its place. Only looked at to keep the newest builds of a product at hand.
    pub placed: bool,
    /// Something starts it or points at it or into it: a running program, a shortcut, what
    /// starts with Windows, a task, a service, a pin on the Dock. See `in_use`.
    pub app: bool,
}

impl Entry {
    fn born(&self) -> i64 {
        self.created.max(self.modified)
    }

    /// Path below the folder being organised, or the full path of an item elsewhere.
    pub fn path(&self) -> String {
        if self.dir.is_empty() {
            self.name.clone()
        } else {
            format!(r"{}\{}", self.dir, self.name)
        }
    }
}

/// A set of byte-identical files.
#[derive(Clone, Debug, Default)]
pub struct Twins {
    pub members: Vec<usize>,
    /// A copy that already lives in a sorted subfolder.
    pub outside: Option<String>,
}

/// What the scanner learned beyond names and dates.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub twins: Vec<Twins>,
    /// What an archive holds, as `pack::contents` names it.
    pub packages: HashMap<usize, &'static str>,
    /// Archive -> the folder beside it that holds what was unpacked from it.
    pub extracted: HashMap<usize, usize>,
    /// Folded names opened recently from Explorer.
    pub recent: HashSet<String>,
    /// Names of installed programs.
    pub installed: Vec<String>,
    /// What lies right inside each folder that may move.
    pub inside: HashMap<usize, Vec<Inner>>,
    /// Containers that already have a folder: number -> path below the root.
    pub homes: HashMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Duplicate(String),
    Installed(String),
    Partial,
    Empty,
    Leftover,
    Older(String),
    OldInstaller,
    Stale,
}

impl Why {
    pub fn label(&self) -> &'static str {
        match self {
            Why::Duplicate(_) => "Trùng",
            Why::Installed(_) => "Đã cài",
            Why::Partial => "Tải dở",
            Why::Empty => "Rỗng",
            Why::Leftover => "Đã xong",
            Why::Older(_) => "Bản cũ",
            Why::OldInstaller => "Bộ cài cũ",
            Why::Stale => "Lâu không mở",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Why::Duplicate(s) => format!("Giống hệt {s}"),
            Why::Installed(s) => format!("{s} đã có trên máy"),
            Why::Older(s) => format!("Mới hơn: {s}"),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stay {
    Fresh,
    InUse,
    /// A program, a shortcut or a pin leads to it or into it; moving it would break that.
    App,
    Downloading,
    Online,
    Shortcut,
    /// Leftovers of a program at work: `~$report.docx`, `x.tmp`, `desktop.ini`.
    Temp,
    /// A chat app's own folder.
    Chat,
    /// A folder with a git repository in it.
    Repo,
    /// On another drive.
    Far,
    /// Already waiting in the folder for what no rule is sure about.
    Waiting,
    /// Could go, but the run was told to throw nothing away.
    Spared,
}

impl Stay {
    /// Why it was left alone, for the user.
    pub const fn label(self) -> &'static str {
        match self {
            Stay::Fresh => "mới tải, chưa đến hạn xếp",
            Stay::InUse => "đang mở trong app khác",
            Stay::App => "đang được dùng làm app",
            Stay::Downloading => "đang tải dở",
            Stay::Online => "chỉ có trên mạng (đám mây)",
            Stay::Shortcut => "lối tắt",
            Stay::Temp => "tệp tạm của app đang chạy",
            Stay::Chat => "thư mục riêng của app chat",
            Stay::Repo => "thư mục có kho mã git",
            Stay::Far => "nằm ở ổ đĩa khác",
            Stay::Waiting => "đang ở Chờ xếp",
            Stay::Spared => "đáng bỏ (tải dở, rỗng) nhưng để nguyên vì không xoá gì",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Move to `dest`.
    Move,
    /// Send to the Recycle Bin.
    Trash(Why),
    /// Worth a look; does nothing until the user chooses.
    Review(Why),
    Stay(Stay),
}

impl Action {
    /// Changes something when the plan runs.
    pub fn is_doing(&self) -> bool {
        matches!(self, Action::Move | Action::Trash(_))
    }
}

/// Why a destination was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// A rule of the book of areas.
    Rule,
    /// Follows earlier corrections.
    Learned,
    /// Travels with an item of the same name: an archive and what was unpacked from it.
    Companion,
    /// An older build, set apart from the newest ones.
    Version,
    /// No rule was sure enough.
    Waiting,
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub entry: usize,
    pub action: Action,
    /// Folder relative to the root, e.g. `Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005`.
    /// Empty for items that stay.
    pub dest: String,
    pub reason: Reason,
    /// Ticked in the interface.
    pub on: bool,
    /// Index of the area in the book, when the destination lies in one.
    pub area: Option<usize>,
    /// How sure the choice is, 0 to 100.
    pub sure: u8,
    /// One line for the user about how the choice was made.
    pub why: String,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub decisions: Vec<Decision>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub dest: String,
    pub items: Vec<usize>,
    pub bytes: u64,
}

impl Plan {
    /// Moves grouped by destination, biggest group first. Values index `decisions`.
    pub fn buckets(&self, entries: &[Entry]) -> Vec<Bucket> {
        let mut m: BTreeMap<&str, Bucket> = BTreeMap::new();
        for (i, d) in self.decisions.iter().enumerate() {
            if d.action == Action::Move {
                let b = m.entry(&d.dest).or_insert_with(|| Bucket { dest: d.dest.clone(), items: vec![], bytes: 0 });
                b.items.push(i);
                b.bytes += entries[d.entry].size;
            }
        }
        let mut v: Vec<Bucket> = m.into_values().collect();
        v.sort_by(|a, b| b.items.len().cmp(&a.items.len()).then_with(|| a.dest.cmp(&b.dest)));
        v
    }

    pub fn pick(&self, f: impl Fn(&Action) -> bool) -> Vec<usize> {
        (0..self.decisions.len()).filter(|&i| f(&self.decisions[i].action)).collect()
    }
}

/// What the user's own corrections taught us.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rules {
    /// feature -> destination -> votes
    votes: HashMap<String, HashMap<String, u32>>,
}

impl Rules {
    /// Features of an item, each with the votes it needs and whether it says something about
    /// this very item (a word of its name) or only about its kind (extension, site).
    fn features(e: &Entry) -> Vec<(String, u32, bool)> {
        let (stem, ext) = if e.is_dir { (e.name.as_str(), String::new()) } else { split_ext(&e.name) };
        let t = tokens(stem);
        let mut v: Vec<(String, u32, bool)> = t
            .iter()
            .zip(meaningful(&t))
            .filter(|(t, keep)| *keep && t.key.chars().count() >= 4)
            .map(|(t, _)| (format!("w:{}", t.key), 2, true))
            .collect();
        // A correction for one repository must not redirect every other GitHub archive.
        if e.is_dir || Category::of(&ext, e.size) == Category::Archive {
            v.retain(|(k, ..)| {
                !matches!(k.as_str(), "w:main" | "w:master" | "w:release" | "w:github" | "w:server" | "w:skill" | "w:skills" | "w:setup")
            });
            v.insert(0, (format!("archive:{}", fold(strip_copy_mark(stem).0)), 2, true));
            return v;
        }
        if !e.host.is_empty() {
            v.push((format!("h:{}:{ext}", e.host), 2, false));
        }
        v.push((format!("x:{ext}"), 4, false));
        v
    }

    /// Remembers that the user put this item into `dest`.
    pub fn learn(&mut self, e: &Entry, dest: &str) {
        for (f, ..) in Self::features(e) {
            let per = self.votes.entry(f).or_default();
            // A correction outweighs older habits.
            for n in per.values_mut() {
                *n = n.saturating_sub(1);
            }
            *per.entry(dest.to_owned()).or_insert(0) += 2;
            per.retain(|_, n| *n > 0);
        }
        if self.votes.len() > 4000 {
            self.votes.retain(|_, d| d.values().sum::<u32>() > 2);
        }
    }

    /// Where the user would put this, and whether that follows from the item's own name.
    pub fn predict(&self, e: &Entry) -> Option<(String, bool)> {
        for (f, need, own) in Self::features(e) {
            if let Some(per) = self.votes.get(&f) {
                let total: u32 = per.values().sum();
                if let Some((dest, n)) = per.iter().max_by_key(|(d, n)| (**n, std::cmp::Reverse(d.as_str()))) {
                    if *n >= need && *n * 4 >= total * 3 {
                        return Some((dest.clone(), own));
                    }
                }
            }
        }
        None
    }

    pub fn is_empty(&self) -> bool {
        self.votes.is_empty()
    }
}

pub struct Options {
    pub now: i64,
    /// Items younger than this stay where they are. 0 sorts everything.
    pub fresh_hours: u32,
    /// Seconds the local clock is ahead of UTC, for the month a container is filed under.
    pub tz: i32,
}

/// Where one item is headed while the plan is worked out.
#[derive(Clone, Debug)]
struct Home {
    dest: String,
    reason: Reason,
    area: Option<usize>,
    sure: u8,
    why: String,
}

pub fn plan(entries: &[Entry], facts: &Facts, rules: &Rules, book: &Book, opt: &Options) -> Plan {
    let n = entries.len();
    let split: Vec<(&str, String)> =
        entries.iter().map(|e| if e.is_dir { (e.name.as_str(), String::new()) } else { split_ext(&e.name) }).collect();
    let cats: Vec<Category> = (0..n).map(|i| Category::of(&split[i].1, entries[i].size)).collect();
    let mut act: Vec<Option<Action>> = vec![None; n];
    let fresh = |e: &Entry| opt.now - e.born() < opt.fresh_hours as i64 * HOUR;

    // 1. Things that must not be touched.
    for (i, e) in entries.iter().enumerate() {
        let ext = split[i].1.as_str();
        act[i] = if e.placed {
            None
        } else if e.app {
            // Before anything else: neither a duplicate nor an old build of it may go.
            Some(Action::Stay(Stay::App))
        } else if e.hidden || is_temp(&e.name, ext) {
            Some(Action::Stay(Stay::Temp))
        } else if e.is_dir {
            if e.chat {
                Some(Action::Stay(Stay::Chat))
            } else if e.cloud {
                Some(Action::Stay(Stay::Online))
            } else if e.repo {
                Some(Action::Stay(Stay::Repo))
            } else if e.far {
                Some(Action::Stay(Stay::Far))
            } else if fresh(e) {
                Some(Action::Stay(Stay::Fresh))
            } else if e.empty_dir {
                Some(Action::Trash(Why::Empty))
            } else {
                None
            }
        } else if matches!(ext, "lnk" | "url") {
            Some(Action::Stay(Stay::Shortcut))
        } else if ext == "rar"
            && split[i]
                .0
                .to_ascii_lowercase()
                .rsplit_once(".part")
                .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            // A split archive has to travel as a set. Never strand a later volume.
            Some(Action::Stay(Stay::InUse))
        } else if e.locked {
            Some(Action::Stay(if category::is_partial(ext) { Stay::Downloading } else { Stay::InUse }))
        } else if e.cloud {
            Some(Action::Stay(Stay::Online))
        } else if category::is_partial(ext) {
            Some(if opt.now - e.modified > DAY { Action::Trash(Why::Partial) } else { Action::Stay(Stay::Downloading) })
        } else if e.far {
            Some(Action::Stay(Stay::Far))
        } else if fresh(e) {
            Some(Action::Stay(Stay::Fresh))
        } else {
            None
        };
    }

    // 2. What the rules make of everything that may move.
    let verdicts: Vec<Option<Verdict>> = (0..n)
        .map(|i| {
            let e = &entries[i];
            if act[i].is_some() && !e.placed {
                return None;
            }
            let it = Item { name: &e.name, is_dir: e.is_dir, host: &e.host, server: &e.server, pack: facts.packages.get(&i).copied() };
            Some(if e.is_dir { book.classify_dir(&it, facts.inside.get(&i).map_or(&[], Vec::as_slice)) } else { book.classify(&it) })
        })
        .collect();
    // The owner's own products are kept release by release; they are never "an installer to drop".
    let own_work: Vec<bool> = verdicts.iter().map(|v| v.as_ref().is_some_and(|v| v.product.is_some())).collect();

    // 3. Things that are clearly no longer needed.
    for t in &facts.twins {
        let keep = if t.outside.is_some() { None } else { best_copy(entries, &t.members) };
        let of = match (&t.outside, keep) {
            (Some(p), _) => p.clone(),
            (None, Some(k)) => entries[k].path(),
            _ => continue,
        };
        for &i in &t.members {
            if Some(i) != keep && act[i].is_none() && entries[i].size > 0 && !entries[i].placed {
                act[i] = Some(Action::Trash(Why::Duplicate(of.clone())));
            }
        }
    }
    for i in 0..n {
        if act[i].is_some() || entries[i].is_dir || entries[i].placed {
            continue;
        }
        let (e, ext) = (&entries[i], split[i].1.as_str());
        let age = opt.now - e.born();
        if e.size == 0 {
            act[i] = Some(Action::Trash(Why::Empty));
        } else if matches!(ext, "torrent" | "metalink" | "nzb") && age > 7 * DAY {
            act[i] = Some(Action::Trash(Why::Leftover));
        } else if category::is_installer_ext(ext) && !own_work[i] {
            if let Some(app) = installed_match(e, split[i].0, &facts.installed) {
                act[i] = Some(Action::Trash(Why::Installed(app)));
            } else if age > 90 * DAY {
                act[i] = Some(Action::Review(Why::OldInstaller));
            }
        }
    }
    let skip: Vec<bool> = (0..n).map(|i| own_work[i] || entries[i].placed).collect();
    for (old, newer) in superseded(entries, &split, &cats, &act, &skip) {
        act[old] = Some(Action::Review(Why::Older(entries[newer].name.clone())));
    }
    for i in 0..n {
        let e = &entries[i];
        if act[i].is_none() && !e.is_dir && !e.placed && e.size >= 200 * MB && !facts.recent.contains(&fold(&e.name)) {
            let touched = e.born().max(e.accessed);
            if opt.now - touched > 180 * DAY {
                act[i] = Some(Action::Review(Why::Stale));
            }
        }
    }

    // 4. A home for everything else. Items under review get one too, for "keep".
    let waiting = book.waiting();
    let mut home: Vec<Option<Home>> = vec![None; n];
    let mut by_cont: HashMap<&str, Vec<usize>> = HashMap::new();
    for i in (0..n).filter(|&i| sortable(&act[i])) {
        let e = &entries[i];
        let Some(v) = &verdicts[i] else { continue };
        if e.placed {
            // Stays where it is unless newer builds push it out.
            home[i] = Some(Home { dest: e.dir.clone(), reason: Reason::Rule, area: Some(v.area), sure: v.sure, why: String::new() });
            continue;
        }
        // Only places inside today's tree count: what was learned for an older layout is void.
        let learned = rules.predict(e).filter(|(d, _)| book.area_of_folder(d.split('\\').next().unwrap_or("")).is_some());
        let unsure = v.area == waiting;
        home[i] = Some(match learned {
            // A habit by file type or site only fills in where the rules have nothing to say.
            Some((dest, own)) if own || unsure => {
                let area = book.area_of_folder(dest.split('\\').next().unwrap_or(""));
                Home { dest, reason: Reason::Learned, area, sure: 100, why: "theo lần bạn tự xếp trước đây".to_owned() }
            }
            _ => {
                if let Some(c) = v.cont.as_deref() {
                    by_cont.entry(c).or_default().push(i);
                }
                let reason = if unsure { Reason::Waiting } else { Reason::Rule };
                Home { dest: book.dest(v, &month(e.born(), opt.tz)), reason, area: Some(v.area), sure: v.sure, why: v.why.clone() }
            }
        });
    }
    // The papers of one container share one folder: the one it already has, or a new one
    // under the month its first paper arrived, named after the supplier when one is known.
    for (cont, members) in by_cont {
        let dest = facts.homes.get(cont).cloned().unwrap_or_else(|| {
            let first = members.iter().map(|&i| entries[i].born()).min().unwrap_or(opt.now);
            let supplier = members.iter().find_map(|&i| verdicts[i].as_ref().and_then(|v| v.supplier.clone()));
            let v = verdicts[members[0]].as_ref().expect("classified above");
            let folder = supplier.map_or_else(|| cont.to_owned(), |s| format!("{cont} · {s}"));
            let path = v.path.iter().map(|s| if matches!(s, Seg::Cont(_)) { Seg::Name(folder.clone()) } else { s.clone() }).collect();
            book.dest(&Verdict { path, ..v.clone() }, &month(first, opt.tz))
        });
        for i in members {
            if let Some(h) = &mut home[i] {
                h.dest = dest.clone();
            }
        }
    }

    // 5. What belongs together travels together, or stays together.
    for unit in units(entries, &split, &facts.extracted) {
        let live: Vec<usize> = unit.members.iter().copied().filter(|&i| !matches!(act[i], Some(Action::Trash(_)))).collect();
        let held = live.iter().find_map(|&i| match act[i] {
            Some(Action::Stay(s)) if s != Stay::Temp => Some(s),
            _ => None,
        });
        if let Some(s) = held {
            for &i in &live {
                if sortable(&act[i]) && !entries[i].placed {
                    act[i] = Some(Action::Stay(s));
                }
            }
            continue;
        }
        // The archive or its folder decides, whichever the rules are surer about.
        let decider = unit
            .leads
            .iter()
            .copied()
            .filter(|&i| home[i].as_ref().is_some_and(|h| h.reason != Reason::Waiting))
            .max_by_key(|&i| (home[i].as_ref().map_or(0, |h| h.sure), std::cmp::Reverse(i)));
        let Some(lead) = decider.or_else(|| unit.leads.first().copied().filter(|&i| home[i].is_some())) else { continue };
        let from = home[lead].clone().expect("checked above");
        for &i in &live {
            if i != lead && home[i].is_some() && !entries[i].placed {
                home[i] = Some(Home {
                    reason: if from.reason == Reason::Waiting { Reason::Waiting } else { Reason::Companion },
                    why: format!("đi cùng {}", entries[lead].name),
                    ..from.clone()
                });
            }
        }
    }

    // 6. Of a product's builds the newest few stay at hand; the older ones are set apart.
    releases(entries, &split, facts, book, &verdicts, &act, &mut home);

    let decisions = (0..n)
        .filter(|&i| !entries[i].hidden)
        .filter_map(|i| {
            let e = &entries[i];
            let h = home[i].clone().filter(|_| sortable(&act[i]));
            let here = h.as_ref().is_some_and(|h| fold(&h.dest) == fold(&e.dir));
            // What is filed and in use is never pushed out by newer builds either.
            if e.app && e.placed {
                return None;
            }
            let action = match act[i].clone() {
                // Whatever the steps above made of it, what is in use stays.
                _ if e.app => Action::Stay(Stay::App),
                Some(a) => a,
                // Nothing to do for what is in its place already. What waits stays listed, so
                // the user can still say where it belongs.
                None if here && h.as_ref().is_some_and(|h| h.area == Some(waiting)) => Action::Stay(Stay::Waiting),
                None if here || h.is_none() => return None,
                None => Action::Move,
            };
            if e.placed && action != Action::Move {
                return None;
            }
            let on = matches!(action, Action::Move | Action::Trash(_));
            let h = h.unwrap_or(Home { dest: String::new(), reason: Reason::Rule, area: None, sure: 0, why: String::new() });
            Some(Decision { entry: i, action, dest: h.dest, reason: h.reason, on, area: h.area, sure: h.sure, why: h.why })
        })
        .collect();
    Plan { decisions }
}

/// Folder in the waiting area for copies of files that exist elsewhere, byte for byte.
pub const DUPLICATES: &str = "Bản trùng";
/// Folder in the waiting area for installers of programs that are installed.
pub const INSTALLED: &str = "Bộ cài đã cài";

/// Rewrites a plan so that nothing at all goes to the Recycle Bin: identical copies and
/// installers of installed programs are set aside in two folders of the waiting area under
/// their own names, what was only "worth a look" goes where it belongs, and the rest of what
/// could be dropped stays where it is. The user clears the two folders when they see fit.
pub fn keep_everything(plan: &mut Plan, book: &Book) {
    let waiting = book.waiting();
    let home = &book.areas[waiting].name;
    for d in &mut plan.decisions {
        let aside = match &d.action {
            Action::Trash(Why::Duplicate(of)) => Some((DUPLICATES, format!("giống hệt {of}, để riêng cho bạn tự xoá"))),
            Action::Trash(Why::Installed(app)) => Some((INSTALLED, format!("{app} đã có trên máy, để riêng cho bạn tự xoá"))),
            _ => None,
        };
        match (&d.action, aside) {
            (_, Some((folder, why))) => {
                (d.action, d.on, d.area, d.sure, d.reason) = (Action::Move, true, Some(waiting), 100, Reason::Rule);
                d.dest = format!(r"{home}\{folder}");
                d.why = why;
            }
            (Action::Trash(_), None) => (d.action, d.on) = (Action::Stay(Stay::Spared), false),
            (Action::Review(_), None) if !d.dest.is_empty() => (d.action, d.on) = (Action::Move, true),
            (Action::Review(_), None) => (d.action, d.on) = (Action::Stay(Stay::Spared), false),
            _ => {}
        }
    }
}

/// May this still be given a place? Not what stays, and not what is thrown away.
fn sortable(a: &Option<Action>) -> bool {
    !matches!(a, Some(Action::Stay(_)) | Some(Action::Trash(_)))
}

/// What a running program left lying around, to be left alone.
fn is_temp(name: &str, ext: &str) -> bool {
    name.starts_with("~$")
        || name.starts_with("~WRL")
        || ext == "tmp"
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case("thumbs.db")
}

/// "2026-12" for a moment in local time.
pub fn month(unix: i64, tz: i32) -> String {
    // Days since 1970 to a calendar date, after Howard Hinnant's civil_from_days.
    let z = (unix + tz as i64).div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}")
}

/// Items that belong together by name.
struct Unit {
    members: Vec<usize>,
    /// Those whose own name may decide where all of them go: the archive and its folder.
    leads: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Archive,
    Folder,
    /// A checksum, a signature or a verification report of a package.
    Sidecar,
    Pdf,
    Xml,
    Video,
    Subtitle,
    Other,
}

/// The name an item shares with its companions, and what it is among them.
fn part(e: &Entry, stem: &str, ext: &str) -> (String, Part) {
    const PACKED: &[&str] = &["zip", "rar", "7z", "tgz", "gz", "bz2", "xz", "zst", "tar"];
    let unpacked = |s: &str| -> String {
        let (inner, e) = split_ext(s);
        fold(if PACKED.contains(&e.as_str()) { inner.strip_suffix(".tar").unwrap_or(inner) } else { s })
    };
    if e.is_dir {
        return (fold(&e.name), Part::Folder);
    }
    match ext {
        _ if PACKED.contains(&ext) => (fold(stem.strip_suffix(".tar").unwrap_or(stem)), Part::Archive),
        "sha256" | "sha256sum" | "sha1" | "sha512" | "md5" | "sig" | "asc" => (unpacked(stem), Part::Sidecar),
        "json" | "txt" if stem.to_ascii_lowercase().ends_with("_verification") => {
            let cut = stem.len() - "_verification".len();
            (unpacked(&stem[..cut]), Part::Sidecar)
        }
        "pdf" => (fold(stem), Part::Pdf),
        "xml" => (fold(stem), Part::Xml),
        "srt" | "ass" | "vtt" | "sub" | "idx" => (fold(stem), Part::Subtitle),
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" => (fold(stem), Part::Video),
        _ => (fold(stem), Part::Other),
    }
}

/// An archive with the folder unpacked from it and its checksum; an invoice with its XML;
/// a film with its subtitles.
fn units(entries: &[Entry], split: &[(&str, String)], extracted: &HashMap<usize, usize>) -> Vec<Unit> {
    let parts: Vec<(String, Part)> = entries.iter().enumerate().map(|(i, e)| part(e, split[i].0, &split[i].1)).collect();
    let mut groups: HashMap<(String, &str), Vec<usize>> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        if !e.hidden && parts[i].1 != Part::Other {
            groups.entry((fold(&e.dir), parts[i].0.as_str())).or_default().push(i);
        }
    }
    let mut out: Vec<Unit> = Vec::new();
    let mut taken: HashSet<usize> = HashSet::new();
    let mut keys: Vec<_> = groups.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let g = &groups[&key];
        let of = |p: Part| g.iter().copied().filter(|&i| parts[i].1 == p).collect::<Vec<_>>();
        let (archives, folders, sidecars) = (of(Part::Archive), of(Part::Folder), of(Part::Sidecar));
        let unit = if !archives.is_empty() || (!folders.is_empty() && !sidecars.is_empty()) {
            let leads: Vec<usize> = archives.iter().chain(&folders).copied().collect();
            Unit { members: leads.iter().chain(&sidecars).copied().collect(), leads }
        } else if !of(Part::Pdf).is_empty() && !of(Part::Xml).is_empty() {
            Unit { members: of(Part::Pdf).into_iter().chain(of(Part::Xml)).collect(), leads: of(Part::Pdf) }
        } else if !of(Part::Video).is_empty() && !of(Part::Subtitle).is_empty() {
            Unit { members: of(Part::Video).into_iter().chain(of(Part::Subtitle)).collect(), leads: of(Part::Video) }
        } else {
            continue;
        };
        if unit.members.len() > 1 {
            taken.extend(&unit.members);
            out.push(unit);
        }
    }
    // An archive unpacked into a folder of another name, as the scanner found by comparing contents.
    let mut pairs: Vec<(usize, usize)> = extracted.iter().map(|(a, f)| (*a, *f)).collect();
    pairs.sort_unstable();
    for (archive, folder) in pairs {
        if archive >= entries.len() || folder >= entries.len() || taken.contains(&folder) && taken.contains(&archive) {
            continue;
        }
        match out.iter_mut().find(|u| u.members.contains(&archive) || u.members.contains(&folder)) {
            Some(u) => {
                for i in [archive, folder] {
                    if !u.members.contains(&i) {
                        u.members.push(i);
                        u.leads.push(i);
                    }
                }
            }
            None => out.push(Unit { members: vec![archive, folder], leads: vec![archive, folder] }),
        }
        taken.extend([archive, folder]);
    }
    out
}

/// The version a build's name carries: "1.19.0", "v0_8", or a date stamp such as 20261210155206.
pub fn version_of(stem: &str) -> Option<Vec<u64>> {
    let (stem, _) = strip_copy_mark(stem);
    let b = stem.as_bytes();
    let run = |from: usize, seps: &[u8]| -> (Vec<u64>, usize) {
        let (mut v, mut i) = (Vec::new(), from);
        loop {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i == start || i - start > 18 {
                break;
            }
            v.push(stem[start..i].parse().unwrap_or(0));
            if i + 1 < b.len() && seps.contains(&b[i]) && b[i + 1].is_ascii_digit() {
                i += 1;
            } else {
                break;
            }
        }
        (v, i)
    };
    let mut stamp = None;
    let mut i = 0;
    while i < b.len() {
        let after_letter = i > 0 && b[i - 1].is_ascii_alphabetic();
        if b[i].is_ascii_digit() && !(i > 0 && b[i - 1].is_ascii_digit()) {
            // "v3_6_3": after a lone v, underscores separate too.
            let lone_v = i > 0 && matches!(b[i - 1], b'v' | b'V') && (i < 2 || !b[i - 2].is_ascii_alphabetic());
            let (v, end) = run(i, if lone_v { b"._" } else { b"." });
            if v.len() >= 2 || (lone_v && !v.is_empty()) {
                return Some(v);
            }
            if v.len() == 1 && end - i >= 8 && !after_letter && stamp.is_none() {
                stamp = Some(v);
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    stamp
}

/// Keeps the newest builds of each product in its release section and sends the rest to the
/// section for old ones. Nothing is ever dropped.
fn releases(
    entries: &[Entry],
    split: &[(&str, String)],
    facts: &Facts,
    book: &Book,
    verdicts: &[Option<Verdict>],
    act: &[Option<Action>],
    home: &mut [Option<Home>],
) {
    let tail = format!(r"\{}", fold(&book.release));
    // Builds by the section they are headed for or already in. An archive, its folder and its
    // checksum are one build.
    let all = units(entries, split, &facts.extracted);
    let mut unit_of: HashMap<usize, usize> = HashMap::new();
    for (k, u) in all.iter().enumerate() {
        for &i in &u.members {
            unit_of.insert(i, k);
        }
    }
    struct Build {
        members: Vec<usize>,
        version: Option<Vec<u64>>,
        date: i64,
    }
    let mut sections: BTreeMap<String, Vec<Build>> = BTreeMap::new();
    let mut counted: HashSet<usize> = HashSet::new();
    for i in 0..entries.len() {
        let moving = act[i].is_none() || matches!(act[i], Some(Action::Review(_)));
        let Some(h) = home[i].as_ref().filter(|_| moving) else { continue };
        if !fold(&h.dest).ends_with(&tail) || verdicts[i].as_ref().is_none_or(|v| v.product.is_none()) && !entries[i].placed {
            continue;
        }
        let members: Vec<usize> = match unit_of.get(&i) {
            Some(&k) if !counted.insert(k) => continue,
            Some(&k) => {
                all[k].members.iter().copied().filter(|&m| home[m].as_ref().is_some_and(|x| fold(&x.dest) == fold(&h.dest))).collect()
            }
            None => vec![i],
        };
        let version = members.iter().find_map(|&m| version_of(split[m].0));
        let date = members.iter().map(|&m| entries[m].born()).max().unwrap_or(0);
        sections.entry(h.dest.clone()).or_default().push(Build { members, version, date });
    }
    for (dest, mut builds) in sections {
        let old = format!(r"{}\{}", dest.rsplit_once('\\').map_or("", |x| x.0), book.old);
        let product = dest.rsplit('\\').nth(1).unwrap_or("").to_owned();
        // Builds with a version number are ranked by it; those without, among themselves by date.
        builds.sort_by(|a, b| b.version.cmp(&a.version).then(b.date.cmp(&a.date)));
        let mut kept_versions: Vec<&Vec<u64>> = Vec::new();
        let mut undated = 0;
        let mut out: Vec<usize> = Vec::new();
        for b in &builds {
            let keep = match &b.version {
                Some(v) => {
                    if !kept_versions.contains(&v) && kept_versions.len() < book.keep {
                        kept_versions.push(v);
                    }
                    kept_versions.contains(&v)
                }
                None => {
                    undated += 1;
                    undated <= book.keep
                }
            };
            if !keep {
                out.extend(&b.members);
            }
        }
        for i in out {
            if let Some(h) = &mut home[i] {
                h.dest = old.clone();
                h.reason = Reason::Version;
                h.why = format!("bản cũ hơn {} bản mới nhất của {product}", book.keep);
            }
        }
    }
}

fn best_copy(entries: &[Entry], members: &[usize]) -> Option<usize> {
    members.iter().copied().min_by_key(|&i| {
        let e = &entries[i];
        let (stem, _) = split_ext(&e.name);
        (e.hidden || e.cloud, strip_copy_mark(stem).1, e.created, e.name.len(), i)
    })
}

/// Splits "report_v2_final" into its subject and whether it carries a version mark.
fn subject(stem: &str) -> (String, bool) {
    let (s, _) = strip_copy_mark(stem);
    let t = tokens(s);
    let mut keep: Vec<&str> = Vec::new();
    let mut marked = false;
    let mut i = 0;
    let numeric = |k: &str| k.len() <= 3 && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit());
    while i < t.len() {
        let k = t[i].key.as_str();
        let next = t.get(i + 1).map(|x| x.key.as_str()).unwrap_or("");
        let v_number = k.len() >= 2 && matches!(k.as_bytes()[0], b'v' | b'r') && numeric(&k[1..]);
        if v_number {
            // v1.2.3 leaves loose numbers behind; drop them too.
            marked = true;
            i += 1;
            while i < t.len() && numeric(&t[i].key) {
                i += 1;
            }
            continue;
        }
        if matches!(k, "ver" | "version" | "rev" | "ban" | "lan" | "v") && numeric(next) {
            marked = true;
            i += 2;
            continue;
        }
        if matches!((k, next), ("ban", "cuoi") | ("cuoi", "cung") | ("moi", "nhat") | ("chinh", "sua") | ("ban", "nhap")) {
            marked = true;
            i += 2;
            continue;
        }
        if matches!(k, "final" | "finals" | "latest" | "draft" | "revised" | "edited") {
            marked = true;
            i += 1;
            continue;
        }
        keep.push(k);
        i += 1;
    }
    (keep.join(" "), marked)
}

/// Pairs (older, newest) for documents whose names differ only by a version mark.
fn superseded(
    entries: &[Entry],
    split: &[(&str, String)],
    cats: &[Category],
    act: &[Option<Action>],
    skip: &[bool],
) -> Vec<(usize, usize)> {
    let mut m: HashMap<(String, &str), Vec<(usize, bool)>> = HashMap::new();
    for i in 0..entries.len() {
        let free = matches!(act[i], None | Some(Action::Stay(Stay::Fresh)));
        if !free || skip[i] || entries[i].is_dir || !matches!(cats[i], Category::Document | Category::Design) {
            continue;
        }
        let (base, marked) = subject(split[i].0);
        if base.chars().filter(|c| c.is_alphabetic()).count() >= 3 {
            m.entry((base, split[i].1.as_str())).or_default().push((i, marked));
        }
    }
    let mut out = Vec::new();
    for v in m.into_values() {
        if v.len() < 2 || !v.iter().any(|x| x.1) {
            continue;
        }
        let newest = v.iter().map(|x| x.0).max_by_key(|&i| (entries[i].modified, i)).unwrap();
        out.extend(v.iter().map(|x| x.0).filter(|&i| i != newest && act[i].is_none()).map(|i| (i, newest)));
    }
    out.sort_unstable();
    out
}

/// Words of a product name with installer vocabulary and versions removed. "ChromeSetup" -> ["chrome"].
fn product_words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fresh = true;
    for t in tokens(s) {
        if is_installer_noise(&t.key) {
            fresh = true;
            continue;
        }
        // "GitHubDesktop" is one word to its owner; do not let "git" match it.
        if t.glued && !fresh {
            out.last_mut().unwrap().push_str(&t.key);
        } else {
            out.push(t.key);
        }
        fresh = false;
    }
    out
}

const GENERIC_PRODUCT: &[&str] = &[
    "driver",
    "player",
    "manager",
    "tool",
    "tools",
    "viewer",
    "reader",
    "desktop",
    "app",
    "apps",
    "launcher",
    "service",
    "assistant",
    "studio",
    "browser",
    "microsoft",
    "google",
    "adobe",
    "intel",
    "nvidia",
    "amd",
    "helper",
    "software",
    "runtime",
    "plugin",
    "support",
    "suite",
    "game",
    "games",
    "editor",
    "converter",
    "downloader",
    "home",
    "start",
    "hp",
    "dell",
    "asus",
    "lenovo",
    "acer",
    "canon",
    "epson",
    "driverpack",
    "redistributable",
];

/// Name of the installed program an installer belongs to.
fn installed_match(e: &Entry, stem: &str, installed: &[String]) -> Option<String> {
    let mut tries = Vec::new();
    if !e.product.is_empty() {
        tries.push(product_words(&e.product));
    }
    tries.push(product_words(stem));
    for w in tries {
        if w.is_empty() || w.len() == 1 && (GENERIC_PRODUCT.contains(&w[0].as_str()) || w[0].len() < 3) {
            continue;
        }
        let whole = w.concat();
        for name in installed {
            // Installed names are split on separators only, so "GitHub" stays one word.
            let b: Vec<String> = fold(name).split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).map(str::to_owned).collect();
            for i in 0..b.len() {
                let mut run = String::new();
                for x in &b[i..] {
                    run.push_str(x);
                    if run == whole {
                        return Some(name.clone());
                    }
                    if run.len() > whole.len() {
                        break;
                    }
                }
            }
        }
    }
    None
}

/// "a.pdf" -> "a (2).pdf" when the name is taken.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (2..).map(|n| format!("{stem} ({n}){ext}")).find(|c| !taken(c)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::super::areas;
    use super::*;

    /// 2027-01-15 08:00 UTC; files made thirty days earlier fall in December 2026.
    const NOW: i64 = 1_800_000_000;
    const TZ: i32 = 7 * 3600;

    fn f(name: &str) -> Entry {
        Entry {
            name: name.into(),
            size: 3 * MB,
            created: NOW - 30 * DAY,
            modified: NOW - 30 * DAY,
            accessed: NOW - 30 * DAY,
            ..Default::default()
        }
    }
    fn dir(name: &str) -> Entry {
        Entry { is_dir: true, size: 0, ..f(name) }
    }
    fn within(place: &str, e: Entry) -> Entry {
        Entry { dir: place.into(), ..e }
    }
    fn inner(names: &[&str]) -> Vec<Inner> {
        names.iter().map(|n| Inner { name: (*n).to_owned(), is_dir: false }).collect()
    }
    fn go_with(e: &[Entry], facts: &Facts, rules: &Rules, fresh_hours: u32) -> Plan {
        plan(e, facts, rules, &areas::sample(), &Options { now: NOW, fresh_hours, tz: TZ })
    }
    fn go(e: &[Entry], facts: &Facts) -> Plan {
        go_with(e, facts, &Rules::default(), 24)
    }
    fn of<'a>(p: &'a Plan, e: &[Entry], name: &str) -> &'a Decision {
        p.decisions.iter().find(|d| e[d.entry].name == name).unwrap_or_else(|| panic!("{name} not in plan"))
    }
    fn dest(p: &Plan, e: &[Entry], name: &str) -> String {
        let d = of(p, e, name);
        assert_eq!(d.action, Action::Move, "{name}");
        d.dest.clone()
    }

    #[test]
    fn what_is_used_as_an_app_is_never_moved() {
        let app = |e: Entry| Entry { app: true, ..e };
        let e = [
            app(dir("Cong cu chay tai cho")),
            app(f("tien-ich.exe")),
            f("IMG_2031.jpg"),
            dir("Thu muc thuong"),
            // A copy and an older draft that are in use stay as well.
            f("Bang gia.pdf"),
            app(f("Bang gia (1).pdf")),
            app(Entry { modified: NOW - 40 * DAY, ..f("Báo cáo thực tập.docx") }),
            Entry { modified: NOW - 30 * DAY, ..f("Báo cáo thực tập final.docx") },
            // Too new to be tidied, and in use: the reason shown is the one that lasts.
            app(Entry { created: NOW - HOUR, modified: NOW - HOUR, ..dir("App moi chep") }),
            app(Entry { empty_dir: true, ..dir("Thu muc lam viec rong") }),
        ];
        let facts = Facts {
            twins: vec![Twins { members: vec![4, 5], outside: None }],
            inside: HashMap::from([(0, inner(&["chay.exe", "du-lieu.db"])), (3, inner(&["IMG_1.jpg", "IMG_2.jpg"]))]),
            ..Default::default()
        };
        let p = go(&e, &facts);
        for name in
            ["Cong cu chay tai cho", "tien-ich.exe", "Bang gia (1).pdf", "Báo cáo thực tập.docx", "App moi chep", "Thu muc lam viec rong"]
        {
            let d = of(&p, &e, name);
            assert_eq!(d.action, Action::Stay(Stay::App), "{name}");
            assert!(!d.on, "{name}");
        }
        assert_eq!(Stay::App.label(), "đang được dùng làm app");
        // Everything else goes on as usual.
        assert_eq!(dest(&p, &e, "IMG_2031.jpg"), r"Ảnh, Video\Ảnh khác");
        assert_eq!(of(&p, &e, "Thu muc thuong").action, Action::Move);
        assert_eq!(of(&p, &e, "Bang gia.pdf").action, Action::Move);
        assert_eq!(of(&p, &e, "Báo cáo thực tập final.docx").action, Action::Move);

        // The same items without the mark: the copy would go, the draft would be up for review.
        let plain: Vec<Entry> = e.iter().cloned().map(|x| Entry { app: false, ..x }).collect();
        let p = go(&plain, &facts);
        assert!(matches!(of(&p, &plain, "Bang gia (1).pdf").action, Action::Trash(Why::Duplicate(_))));
        assert!(matches!(of(&p, &plain, "Báo cáo thực tập.docx").action, Action::Review(Why::Older(_))));
        assert_eq!(of(&p, &plain, "Cong cu chay tai cho").action, Action::Move);
        assert_eq!(of(&p, &plain, "Thu muc lam viec rong").action, Action::Trash(Why::Empty));

        // A run that throws nothing away leaves them alone too.
        let mut p = go(&e, &facts);
        keep_everything(&mut p, &areas::sample());
        assert!(p.decisions.iter().filter(|d| e[d.entry].app).all(|d| d.action == Action::Stay(Stay::App)));
    }

    #[test]
    fn an_archive_stays_beside_its_folder_that_is_in_use() {
        let e = [f("goi-cong-cu.zip"), Entry { app: true, ..dir("goi-cong-cu") }, f("IMG_2031.jpg")];
        let facts = Facts { extracted: HashMap::from([(0, 1)]), inside: HashMap::from([(1, inner(&["chay.exe"]))]), ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(of(&p, &e, "goi-cong-cu").action, Action::Stay(Stay::App));
        assert_eq!(of(&p, &e, "goi-cong-cu.zip").action, Action::Stay(Stay::App));
        assert_eq!(of(&p, &e, "IMG_2031.jpg").action, Action::Move);
    }

    #[test]
    fn sorts_by_the_work_not_by_the_file_type() {
        let e = [
            f("Ghi chú.docx"),
            f("IMG_2031.jpg"),
            f("nhạc.mp3"),
            f("phim.mkv"),
            f("ảnh.psd"),
            f("lạ.qqq"),
            f("Hợp đồng thuê nhà.docx"),
            f("BL_TESU1002005.pdf"),
        ];
        let p = go(&e, &Facts::default());
        for (n, d) in [
            ("Ghi chú.docx", "Chờ xếp"),
            ("IMG_2031.jpg", r"Ảnh, Video\Ảnh khác"),
            ("nhạc.mp3", r"Ảnh, Video\Âm thanh"),
            ("phim.mkv", r"Ảnh, Video\Video"),
            ("ảnh.psd", r"Ảnh, Video\Ảnh khác"),
            ("lạ.qqq", "Chờ xếp"),
            ("Hợp đồng thuê nhà.docx", r"Công ty & giấy tờ\Hợp đồng"),
            ("BL_TESU1002005.pdf", r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005"),
        ] {
            assert_eq!(dest(&p, &e, n), d, "{n}");
        }
        // Two documents of one type are worlds apart, and each decision says why.
        let d = of(&p, &e, "BL_TESU1002005.pdf");
        assert_eq!((d.reason, d.sure, d.why.as_str()), (Reason::Rule, 95, "tên có số cont TESU1002005"));
        let d = of(&p, &e, "Ghi chú.docx");
        assert_eq!((d.reason, d.area), (Reason::Waiting, Some(areas::sample().waiting())));
        assert!(d.on, "what waits is moved into its folder too");
    }

    #[test]
    fn leaves_new_locked_online_and_hidden_items() {
        let mut new = f("mới.pdf");
        new.created = NOW - HOUR;
        let mut lock = f("đang mở.xlsx");
        lock.locked = true;
        let mut cloud = f("online.pdf");
        cloud.cloud = true;
        let mut hid = f("ẩn.dat");
        hid.hidden = true;
        let mut new_dir = dir("Vừa giải nén");
        new_dir.modified = NOW - HOUR;
        let e = [new, lock, cloud, hid, f("app.lnk"), new_dir];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "mới.pdf").action, Action::Stay(Stay::Fresh));
        assert_eq!(of(&p, &e, "đang mở.xlsx").action, Action::Stay(Stay::InUse));
        assert_eq!(of(&p, &e, "online.pdf").action, Action::Stay(Stay::Online));
        assert_eq!(of(&p, &e, "app.lnk").action, Action::Stay(Stay::Shortcut));
        assert_eq!(of(&p, &e, "Vừa giải nén").action, Action::Stay(Stay::Fresh));
        assert!(p.decisions.iter().all(|d| e[d.entry].name != "ẩn.dat"));
        assert!(p.decisions.iter().all(|d| !d.on && d.dest.is_empty()));
    }

    #[test]
    fn keeps_the_cleanest_of_identical_files() {
        let mut a = f("CV (1).pdf");
        a.created -= DAY; // older, but the name is a copy
        let e = [a, f("CV.pdf"), f("CV - Copy.pdf")];
        let facts = Facts { twins: vec![Twins { members: vec![0, 1, 2], outside: None }], ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(of(&p, &e, "CV.pdf").action, Action::Move);
        assert_eq!(of(&p, &e, "CV (1).pdf").action, Action::Trash(Why::Duplicate("CV.pdf".into())));
        assert_eq!(of(&p, &e, "CV - Copy.pdf").action, Action::Trash(Why::Duplicate("CV.pdf".into())));
        // The copy that stays is named with the folder it lies in.
        let e = [within("Chrome Download", f("a (1).pdf")), f("a.pdf")];
        let facts = Facts { twins: vec![Twins { members: vec![0, 1], outside: None }], ..Default::default() };
        assert_eq!(of(&go(&e, &facts), &e, "a (1).pdf").action, Action::Trash(Why::Duplicate("a.pdf".into())));
        let e = [f("a (1).pdf"), within("Chrome Download", f("a.pdf"))];
        assert_eq!(of(&go(&e, &facts), &e, "a (1).pdf").action, Action::Trash(Why::Duplicate(r"Chrome Download\a.pdf".into())));
    }

    #[test]
    fn never_trashes_every_copy() {
        // Even when all copies look like copies, one survives.
        let e = [f("a (1).zip"), f("a (2).zip")];
        let facts = Facts { twins: vec![Twins { members: vec![0, 1], outside: None }], ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(p.decisions.iter().filter(|d| matches!(d.action, Action::Trash(_))).count(), 1);
        // With a sorted copy elsewhere, both may go.
        let facts = Facts { twins: vec![Twins { members: vec![0, 1], outside: Some(r"Chờ xếp\a.zip".into()) }], ..Default::default() };
        assert_eq!(go(&e, &facts).decisions.iter().filter(|d| d.on && d.action != Action::Move).count(), 2);
    }

    #[test]
    fn spots_installers_of_installed_programs() {
        let installed: Vec<String> = [
            "Google Chrome",
            "GitHub Desktop",
            "Zalo 24.9.1",
            "VLC media player",
            "Node.js",
            "Python 3.12.1 (64-bit)",
            "Microsoft Visual Studio Code (User)",
            "AcmeTrans",
        ]
        .map(String::from)
        .to_vec();
        let mut vs = f("VSCodeUserSetup-x64-1.90.0.exe");
        vs.product = "Visual Studio Code".into();
        let e = [
            f("ChromeSetup.exe"),
            f("ZaloSetup-24.7.1.exe"),
            f("vlc-3.0.20-win64.exe"),
            f("node-v20.11.0-x64.msi"),
            f("python-3.12.1-amd64.exe"),
            f("GitHubDesktopSetup-x64.exe"),
            vs,
            f("Git-2.45.1-64-bit.exe"),
            f("driver.exe"),
            f("Setup.exe"),
            f("Photoshop_Set-Up.exe"),
            f("AcmeTrans-1.19.0-setup.exe"),
        ];
        let p = go(&e, &Facts { installed, ..Default::default() });
        for n in [
            "ChromeSetup.exe",
            "ZaloSetup-24.7.1.exe",
            "vlc-3.0.20-win64.exe",
            "node-v20.11.0-x64.msi",
            "python-3.12.1-amd64.exe",
            "GitHubDesktopSetup-x64.exe",
            "VSCodeUserSetup-x64-1.90.0.exe",
        ] {
            assert!(matches!(of(&p, &e, n).action, Action::Trash(Why::Installed(_))), "{n}: {:?}", of(&p, &e, n).action);
        }
        // Git is not GitHub Desktop; nameless installers match nothing.
        for n in ["Git-2.45.1-64-bit.exe", "driver.exe", "Setup.exe", "Photoshop_Set-Up.exe"] {
            assert!(dest(&p, &e, n).starts_with(r"Phần mềm cài máy\"), "{n}");
        }
        // A build of the owner's own product is kept as a release, installed or not.
        assert_eq!(dest(&p, &e, "AcmeTrans-1.19.0-setup.exe"), r"Hệ thống & App\AcmeTrans\Bản cài");
    }

    #[test]
    fn removes_leftovers_and_spares_what_a_program_is_using() {
        let mut part = f("film.mkv.crdownload");
        part.modified = NOW - 3 * DAY;
        let mut now = f("big.iso.crdownload");
        now.modified = NOW - 60;
        let mut empty = f("rỗng.txt");
        empty.size = 0;
        let mut d = dir("New folder");
        d.empty_dir = true;
        let e = [part, now, empty, d, f("x.torrent"), f("~$Hop dong.docx"), f("tai-ve-do.tmp"), f("desktop.ini"), f("~WRL0001.tmp")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "film.mkv.crdownload").action, Action::Trash(Why::Partial));
        assert_eq!(of(&p, &e, "big.iso.crdownload").action, Action::Stay(Stay::Downloading));
        assert_eq!(of(&p, &e, "rỗng.txt").action, Action::Trash(Why::Empty));
        assert_eq!(of(&p, &e, "New folder").action, Action::Trash(Why::Empty));
        assert_eq!(of(&p, &e, "x.torrent").action, Action::Trash(Why::Leftover));
        for n in ["~$Hop dong.docx", "tai-ve-do.tmp", "desktop.ini", "~WRL0001.tmp"] {
            assert_eq!(of(&p, &e, n).action, Action::Stay(Stay::Temp), "{n}");
        }
    }

    #[test]
    fn an_archive_travels_with_what_was_unpacked_from_it() {
        // Unpacked and checked: once that made the archive something to drop. Now the two stay together.
        let e = [
            f("trang-web.zip"),
            dir("trang-web"),
            f("goi-la (1).rar"),
            dir("Bộ ảnh cưới"),
            f("AcmeTrans-1.19.0-win-x64.zip"),
            dir("AcmeTrans-1.19.0-win-x64"),
        ];
        let facts = Facts {
            extracted: HashMap::from([(0, 1), (2, 3)]),
            inside: HashMap::from([(3, inner(&["1.jpg", "2.jpg", "3.jpg"]))]),
            ..Default::default()
        };
        let p = go(&e, &facts);
        assert!(p.decisions.iter().all(|d| d.action == Action::Move), "nothing is dropped: {:?}", p.decisions);
        // Neither name says anything: both wait, in one place.
        assert_eq!((dest(&p, &e, "trang-web.zip"), dest(&p, &e, "trang-web")), ("Chờ xếp".to_owned(), "Chờ xếp".to_owned()));
        // The folder shows what the archive holds, so the archive follows the folder.
        assert_eq!(dest(&p, &e, "Bộ ảnh cưới"), r"Ảnh, Video\Ảnh khác");
        let d = of(&p, &e, "goi-la (1).rar");
        assert_eq!((d.dest.as_str(), d.reason, d.why.as_str()), (r"Ảnh, Video\Ảnh khác", Reason::Companion, "đi cùng Bộ ảnh cưới"));
        // Same name, no help from the scanner needed.
        assert_eq!(dest(&p, &e, "AcmeTrans-1.19.0-win-x64"), r"Hệ thống & App\AcmeTrans\Bản cài");
        assert_eq!(dest(&p, &e, "AcmeTrans-1.19.0-win-x64.zip"), r"Hệ thống & App\AcmeTrans\Bản cài");
    }

    #[test]
    fn old_versions_are_only_suggested() {
        let mut v1 = f("Báo cáo thực tập v1.docx");
        v1.modified -= 9 * DAY;
        let mut v2 = f("bao cao thuc tap_v2.docx");
        v2.modified -= 5 * DAY;
        let e = [v1, v2, f("Báo cáo thực tập final.docx"), f("Báo cáo khác.docx")];
        let p = go(&e, &Facts::default());
        let w = Action::Review(Why::Older("Báo cáo thực tập final.docx".into()));
        assert_eq!(of(&p, &e, "Báo cáo thực tập v1.docx").action, w);
        assert_eq!(of(&p, &e, "bao cao thuc tap_v2.docx").action, w);
        assert_eq!(of(&p, &e, "Báo cáo thực tập final.docx").action, Action::Move);
        assert_eq!(
            of(&p, &e, "Báo cáo thực tập v1.docx").dest,
            r"Công ty & giấy tờ\Công nợ, báo cáo",
            "review items know where they would go"
        );
        assert!(!of(&p, &e, "Báo cáo thực tập v1.docx").on);
    }

    #[test]
    fn numbered_downloads_are_not_versions() {
        let e = [f("invoice.pdf"), f("invoice (1).pdf"), f("invoice (2).pdf")];
        let p = go(&e, &Facts::default());
        assert!(p.decisions.iter().all(|d| d.action == Action::Move));
        // Monthly files share a name but not a subject.
        let e = [f("sao ke 01-2026.pdf"), f("sao ke 02-2026.pdf")];
        assert!(go(&e, &Facts::default()).decisions.iter().all(|d| d.action == Action::Move));
    }

    #[test]
    fn one_file_is_enough_for_its_section() {
        // A section used to need three files of a kind before it was made. A rule that is sure
        // needs no company, and one that is not sure gains nothing from it.
        let e = [f("Hóa đơn điện.pdf"), f("Hợp đồng nhà.pdf"), f("abc 1.pdf"), f("abc 2.pdf"), f("abc 3.pdf"), f("abc 4.pdf")];
        let p = go(&e, &Facts::default());
        assert_eq!(dest(&p, &e, "Hóa đơn điện.pdf"), r"Công ty & giấy tờ\Hoá đơn, thuế");
        assert_eq!(dest(&p, &e, "Hợp đồng nhà.pdf"), r"Công ty & giấy tờ\Hợp đồng");
        for n in ["abc 1.pdf", "abc 2.pdf", "abc 3.pdf", "abc 4.pdf"] {
            assert_eq!(dest(&p, &e, n), "Chờ xếp", "{n}");
        }
    }

    #[test]
    fn no_folder_is_guessed_from_words_that_repeat() {
        // Five files about one spa, six episodes of one series: once each became a folder of its own.
        let mut e: Vec<Entry> =
            ["Sao Mai Spa logo.png", "sao mai spa menu.pdf", "SaoMaiSpa_banner.psd", "Bảng giá Sao Mai Spa.xlsx", "video sao mai spa.mp4"]
                .map(f)
                .to_vec();
        e.extend((1..=6).map(|i| f(&format!("The.Office.S01E0{i}.mkv"))));
        let p = go(&e, &Facts::default());
        let made: HashSet<&str> = p.decisions.iter().map(|d| d.dest.split('\\').next().unwrap()).collect();
        assert_eq!(made, HashSet::from(["Ảnh, Video", "Chờ xếp"]), "{:?}", p.buckets(&e));
        assert_eq!(dest(&p, &e, "The.Office.S01E03.mkv"), r"Ảnh, Video\Video");
        assert_eq!(dest(&p, &e, "sao mai spa menu.pdf"), "Chờ xếp");
    }

    #[test]
    fn a_product_gathers_its_files_of_every_type() {
        let e = [
            f("AcmeTrans-1.19.0-win-x64.zip"),
            f("acmetrans-ui-main-screen.png"),
            f("AcmeTrans_handoff_2026-12-01.md"),
            f("acmetrans-1.2.0.patch"),
            f("AcmeTrans.apk"),
            dir("AcmeTrans-main"),
        ];
        let p = go(&e, &Facts::default());
        for (n, section) in [
            ("AcmeTrans-1.19.0-win-x64.zip", "Bản cài"),
            ("acmetrans-ui-main-screen.png", "Giao diện"),
            ("AcmeTrans_handoff_2026-12-01.md", "Bàn giao"),
            ("acmetrans-1.2.0.patch", "Mã nguồn"),
            ("AcmeTrans.apk", "Bản cài"),
            ("AcmeTrans-main", "Mã nguồn"),
        ] {
            assert_eq!(dest(&p, &e, n), format!(r"Hệ thống & App\AcmeTrans\{section}"), "{n}");
        }
    }

    #[test]
    fn every_destination_lies_in_the_fixed_tree() {
        let b = areas::sample();
        let mut e: Vec<Entry> = (0..12).map(|i| f(&format!("IMG_{}.jpg", 2000 + i))).collect();
        e.extend((0..6).map(|i| f(&format!("Danh sách {}.docx", (b'a' + i) as char))));
        e.extend((0..6).map(|i| f(&format!("Kế hoạch tháng {i}.docx"))));
        e.extend(
            [
                "BL_TESU1002005.pdf",
                "NWD_RELEASE_20260102030405_abc1234.zip",
                "ChromeSetup.exe",
                "khong ro.bin",
                "PROMPT_viet_bai.txt",
                "CCCD_mat_truoc.pdf",
            ]
            .map(f),
        );
        e.extend(["New folder (2)", "HOA_SEN_WEBSITE_V16", "Hop dong 2025"].map(dir));
        let p = go(&e, &Facts::default());
        assert_eq!(p.decisions.len(), e.len());
        for d in &p.decisions {
            let parts: Vec<&str> = d.dest.split('\\').collect();
            let area = b.area_of_folder(parts[0]).unwrap_or_else(|| panic!("{} goes to {}", e[d.entry].name, d.dest));
            assert_eq!(d.area, Some(area));
            assert!(parts.len() <= 4, "{}", d.dest);
            // Below the waiting area there is nothing; below any other there is always a section.
            assert_eq!(parts.len() == 1, area == b.waiting(), "{}", d.dest);
            assert!(!d.why.is_empty(), "{}", e[d.entry].name);
        }
    }

    #[test]
    fn a_folder_moves_as_one_block() {
        // A folder used to be a place files were sorted into. Now it is an item like any other:
        // judged by its name, else by what it holds, and never taken apart.
        let e = [
            dir("Luận văn"),
            f("luan van chuong 1.docx"),
            dir("HO_SO_TESU1002005_HIEN_HANH"),
            dir("New folder (3)"),
            dir("Ảnh đi chơi"),
            dir("goi lon xon"),
        ];
        let facts = Facts {
            inside: HashMap::from([
                (0, inner(&["chuong 1.docx", "chuong 2.docx"])),
                (3, inner(&["BL_DEMU7654322.pdf", "PL DEMU7654322.pdf", "INV_DEMU7654322.pdf"])),
                (4, inner(&["1.jpg", "2.jpg", "3.heic", "ghi chu.txt"])),
                (5, inner(&["a.jpg", "hop dong.pdf", "b.qqq", "c.qqq"])),
            ]),
            ..Default::default()
        };
        let p = go(&e, &facts);
        // The file is no longer drawn into the folder that happens to share its words.
        assert_eq!(dest(&p, &e, "luan van chuong 1.docx"), "Chờ xếp");
        assert_eq!(dest(&p, &e, "Luận văn"), "Chờ xếp");
        assert_eq!(dest(&p, &e, "HO_SO_TESU1002005_HIEN_HANH"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
        let d = of(&p, &e, "New folder (3)");
        assert_eq!(
            (d.dest.as_str(), d.why.as_str()),
            (r"Hồ sơ nhập khẩu\Theo cont\2026-12\DEMU7654322", "3/3 mục bên trong thuộc Hồ sơ nhập khẩu")
        );
        assert_eq!(dest(&p, &e, "Ảnh đi chơi"), r"Ảnh, Video\Ảnh khác");
        assert_eq!(dest(&p, &e, "goi lon xon"), "Chờ xếp");
        // One decision per folder, and none for anything inside.
        assert_eq!(p.decisions.len(), e.len());
    }

    #[test]
    fn companions_travel_together() {
        let e = [
            f("1C24TAB_00012.pdf"),
            f("1C24TAB_00012.xml"),
            f("Phim hay.mkv"),
            f("Phim hay.srt"),
            f("NWD_HF10_SOURCE_20261007.zip"),
            dir("NWD_HF10_SOURCE_20261007"),
            f("NWD_HF10_SOURCE_20261007.zip.sha256"),
            f("NWD_HF10_SOURCE_20261007_VERIFICATION.json"),
            f("goi-khong-ten.zip"),
            f("goi-khong-ten.sha256"),
            f("bao cao.pdf"),
            f("bao cao.docx"),
        ];
        let p = go(&e, &Facts::default());
        assert_eq!(dest(&p, &e, "1C24TAB_00012.xml"), r"Công ty & giấy tờ\Hoá đơn, thuế");
        assert_eq!(dest(&p, &e, "Phim hay.srt"), r"Ảnh, Video\Video");
        for n in [
            "NWD_HF10_SOURCE_20261007.zip",
            "NWD_HF10_SOURCE_20261007",
            "NWD_HF10_SOURCE_20261007.zip.sha256",
            "NWD_HF10_SOURCE_20261007_VERIFICATION.json",
        ] {
            assert_eq!(dest(&p, &e, n), r"Hệ thống & App\Northwind Docs\Mã nguồn", "{n}");
        }
        assert_eq!(of(&p, &e, "NWD_HF10_SOURCE_20261007.zip.sha256").why, "đi cùng NWD_HF10_SOURCE_20261007.zip");
        // A checksum follows its package even into the waiting area.
        assert_eq!((dest(&p, &e, "goi-khong-ten.zip"), dest(&p, &e, "goi-khong-ten.sha256")), ("Chờ xếp".to_owned(), "Chờ xếp".to_owned()));
        // Two documents of one name are not a set: each goes by itself.
        assert_eq!(of(&p, &e, "bao cao.docx").reason, Reason::Rule);

        // One of a set is still new: the whole set waits for it.
        let mut zip = f("AcmeTrans-1.20.0-win-x64.zip");
        zip.created = NOW - 80 * HOUR;
        zip.modified = zip.created;
        let mut unpacked = dir("AcmeTrans-1.20.0-win-x64");
        unpacked.created = NOW - 2 * HOUR;
        unpacked.modified = unpacked.created;
        let e = [zip, unpacked];
        let p = go(&e, &Facts::default());
        assert!(p.decisions.iter().all(|d| d.action == Action::Stay(Stay::Fresh)), "{:?}", p.decisions);
    }

    #[test]
    fn learns_from_corrections() {
        let mut r = Rules::default();
        let mut a = f("ke hoach tiktok 1.docx");
        a.host = "docs.google.com".into();
        r.learn(&a, r"Công ty & giấy tờ\Hồ sơ thầu, năng lực");
        let e = [f("video tiktok thang 5.mp4"), f("ảnh.png")];
        let p = go_with(&e, &Facts::default(), &r, 24);
        let d = of(&p, &e, "video tiktok thang 5.mp4");
        assert_eq!(
            (d.dest.as_str(), d.reason, d.area),
            (r"Công ty & giấy tờ\Hồ sơ thầu, năng lực", Reason::Learned, areas::sample().area("cong-ty"))
        );
        assert_eq!(dest(&p, &e, "ảnh.png"), r"Ảnh, Video\Ảnh khác");
        // Changing one's mind wins.
        r.learn(&f("tiktok.docx"), r"Cá nhân\Khác");
        r.learn(&f("tiktok.docx"), r"Cá nhân\Khác");
        assert_eq!(r.predict(&f("tiktok 9.docx")).unwrap(), (r"Cá nhân\Khác".to_owned(), true));

        // What the user said about a word of the name comes before every rule...
        let mut r = Rules::default();
        r.learn(&f("Bang ke xuong thang 11.pdf"), r"Hoa Sen\Sổ sách, hoá đơn");
        let e = [f("PI_10001 XUONG B_1.pdf"), f("BL_TESU1002005.pdf"), f("khong ro.pdf")];
        let p = go_with(&e, &Facts::default(), &r, 24);
        assert_eq!(dest(&p, &e, "PI_10001 XUONG B_1.pdf"), r"Hoa Sen\Sổ sách, hoá đơn");
        // ...but a habit for a whole file type only fills in where the rules say nothing.
        for n in ["a1.pdf", "a2.pdf", "a3.pdf"] {
            r.learn(&f(n), r"Cá nhân\Khác");
        }
        assert_eq!(r.predict(&f("zz.pdf")).unwrap(), (r"Cá nhân\Khác".to_owned(), false));
        let p = go_with(&e, &Facts::default(), &r, 24);
        assert_eq!(dest(&p, &e, "BL_TESU1002005.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
        assert_eq!((dest(&p, &e, "khong ro.pdf"), of(&p, &e, "khong ro.pdf").reason), (r"Cá nhân\Khác".to_owned(), Reason::Learned));

        // Places of the layout before this one are not places any more.
        let mut old = Rules::default();
        old.learn(&f("ke hoach tiktok 1.docx"), r"Tài liệu\Marketing");
        let e = [f("video tiktok thang 5.mp4")];
        assert_eq!(dest(&go_with(&e, &Facts::default(), &old, 24), &e, "video tiktok thang 5.mp4"), r"Ảnh, Video\Video");
    }

    #[test]
    fn stale_needs_size_age_and_no_recent_use() {
        let old =
            |n: &str| Entry { size: 900 * MB, created: NOW - 300 * DAY, modified: NOW - 300 * DAY, accessed: NOW - 300 * DAY, ..f(n) };
        let mut touched = old("mở gần đây.mp4");
        touched.accessed = NOW - 5 * DAY;
        let e = [old("bỏ quên.mp4"), touched, old("trong recent.mp4")];
        let facts = Facts { recent: HashSet::from([fold("trong recent.mp4")]), ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(of(&p, &e, "bỏ quên.mp4").action, Action::Review(Why::Stale));
        assert_eq!(of(&p, &e, "mở gần đây.mp4").action, Action::Move);
        assert_eq!(of(&p, &e, "trong recent.mp4").action, Action::Move);
    }

    #[test]
    fn copy_marks() {
        assert_eq!(strip_copy_mark("a (1)"), ("a", true));
        assert_eq!(strip_copy_mark("a - Copy (2)"), ("a", true));
        assert_eq!(strip_copy_mark("a - Bản sao"), ("a", true));
        assert_eq!(strip_copy_mark("Photocopy"), ("Photocopy", false));
        assert_eq!(strip_copy_mark("Film (2019)"), ("Film (2019)", false));
        assert_eq!(strip_copy_mark("(1)"), ("(1)", false));
    }

    #[test]
    fn names() {
        assert_eq!(safe_folder_name("a/b: c?. "), "a b c");
        assert_eq!(safe_folder_name("CON"), "CON_");
        assert_eq!(safe_folder_name("com1"), "com1_");
        let taken = ["a.pdf", "a (2).pdf"];
        assert_eq!(free_name("a.pdf", |n| taken.contains(&n)), "a (3).pdf");
        assert_eq!(free_name("b", |_| false), "b");
        assert_eq!(f("a.pdf").path(), "a.pdf");
        assert_eq!(within(r"Tài liệu\Bảng tính", f("a.xlsx")).path(), r"Tài liệu\Bảng tính\a.xlsx");
    }

    #[test]
    fn split_rar_volumes_stay_together() {
        let e = [f("agent.part01.rar"), f("agent.part02.rar")];
        assert!(go(&e, &Facts::default()).decisions.iter().all(|d| !d.on));
    }

    #[test]
    fn explicit_server_name_outranks_bundled_examples() {
        use super::super::pack;
        let e = [f("github-mcp-server-main.zip"), f("unknown.zip")];
        let facts = Facts { packages: HashMap::from([(0, pack::SKILLS), (1, pack::SKILLS)]), ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(p.decisions[0].dest, r"AI\MCP, plugin");
        assert_eq!(p.decisions[1].dest, r"AI\Skills");
        assert_eq!(p.decisions[1].why, "trong gói có SKILL.md");
    }

    #[test]
    fn separate_downloads_from_one_site() {
        use super::super::pack;
        let mut e = [f("playwright-cli-main.zip"), f("xyz-main.zip"), f("abc-main.rar"), f("foo-main.zip")];
        for file in &mut e {
            file.host = "github.com".into();
        }
        let mut rules = Rules::default();
        rules.learn(&e[3], r"Cá nhân\Khác");
        let facts = Facts { packages: HashMap::from([(0, pack::SKILLS), (1, pack::CODE), (2, "image")]), ..Default::default() };
        let p = go_with(&e, &facts, &rules, 24);
        // What a package holds, then where it came from; one correction moves one package only.
        for (file, dir) in e.iter().zip([r"AI\Skills", r"Hệ thống & App\Mã tham khảo", r"Hệ thống & App\Mã tham khảo", r"Cá nhân\Khác"])
        {
            assert_eq!(of(&p, &e, &file.name).dest, dir, "{}", file.name);
        }
    }

    #[test]
    fn papers_of_one_container_share_one_folder() {
        // The invoice came in November, the bill of lading in December.
        let mut first = f("Contoso INV TESU1002005.pdf");
        first.created = NOW - 70 * DAY;
        first.modified = first.created;
        let e = [
            f("BL_TESU1002005_Draft.pdf"),
            first,
            dir("HO_SO_TESU1002005"),
            f("PL DEMU7654322.pdf"),
            within("Chrome Download", f("HC tesu1002005.pdf")),
            f("CSQU3054383 arrival.pdf"),
        ];
        let facts = Facts {
            homes: HashMap::from([("CSQU3054383".to_owned(), r"Hồ sơ nhập khẩu\Theo cont\2026-03\CSQU3054383 · Litware".to_owned())]),
            ..Default::default()
        };
        let p = go(&e, &facts);
        // One folder, under the month the first paper arrived, named with the supplier one of them mentions.
        for n in ["BL_TESU1002005_Draft.pdf", "Contoso INV TESU1002005.pdf", "HO_SO_TESU1002005", "HC tesu1002005.pdf"] {
            assert_eq!(dest(&p, &e, n), r"Hồ sơ nhập khẩu\Theo cont\2026-11\TESU1002005 · Contoso", "{n}");
        }
        assert_eq!(dest(&p, &e, "PL DEMU7654322.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\DEMU7654322");
        // A container that has a folder keeps it, whatever month it is now.
        assert_eq!(dest(&p, &e, "CSQU3054383 arrival.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-03\CSQU3054383 · Litware");
        assert_eq!(month(NOW, TZ), "2027-01");
        // Half past eleven at night in Hải Phòng on the last of the month is still that month.
        assert_eq!(
            (month(1_798_734_600, TZ), month(1_798_734_600, 0), month(1_798_734_600 + 1800, TZ)),
            ("2026-12".to_owned(), "2026-12".to_owned(), "2027-01".to_owned())
        );
        assert_eq!((month(0, 0), month(-1, 0), month(951_782_400, 0)), ("1970-01".to_owned(), "1969-12".to_owned(), "2000-02".to_owned()));
    }

    #[test]
    fn the_three_newest_builds_stay_at_hand() {
        let aged = |name: &str, days: i64| Entry { created: NOW - days * DAY, modified: NOW - days * DAY, ..f(name) };
        let release = r"Hệ thống & App\AcmeTrans\Bản cài";
        let old = r"Hệ thống & App\AcmeTrans\Bản cũ";
        let e = [
            aged("AcmeTrans-1.17.0-win-x64.zip", 40),
            aged("AcmeTrans-1.18.0-win-x64.zip", 30),
            aged("AcmeTrans-1.19.0-win-x64.zip", 20),
            aged("AcmeTrans-1.19.0-win-x64-ban2.zip", 10),
            Entry { is_dir: true, ..aged("AcmeTrans-1.19.0-win-x64-ban2", 10) },
            aged("AcmeTrans-1.16.2-win-x64.zip", 5),
            aged("AcmeTrans-1.16.2-win-x64.zip.sha256", 5),
            Entry { is_dir: true, ..aged("AcmeTrans-ipa (9)", 9) },
            Entry { is_dir: true, ..aged("AcmeTrans-ipa (10)", 8) },
            Entry { is_dir: true, ..aged("AcmeTrans-ipa (11)", 7) },
            Entry { is_dir: true, ..aged("AcmeTrans-ipa (12)", 6) },
            aged("acmetrans-1.2.0.patch", 3),
        ];
        let p = go(&e, &Facts::default());
        // By version number, not by the day it was downloaded; both files of 1.19.0 count as one version.
        for n in [
            "AcmeTrans-1.17.0-win-x64.zip",
            "AcmeTrans-1.18.0-win-x64.zip",
            "AcmeTrans-1.19.0-win-x64.zip",
            "AcmeTrans-1.19.0-win-x64-ban2.zip",
            "AcmeTrans-1.19.0-win-x64-ban2",
        ] {
            assert_eq!(dest(&p, &e, n), release, "{n}");
        }
        let d = of(&p, &e, "AcmeTrans-1.16.2-win-x64.zip");
        assert_eq!(
            (d.dest.as_str(), d.reason, d.why.as_str(), d.action.clone()),
            (old, Reason::Version, "bản cũ hơn 3 bản mới nhất của AcmeTrans", Action::Move)
        );
        assert_eq!(dest(&p, &e, "AcmeTrans-1.16.2-win-x64.zip.sha256"), old, "the checksum follows its build");
        // Builds without a number go by date, among themselves.
        assert_eq!(dest(&p, &e, "AcmeTrans-ipa (9)"), old);
        for n in ["AcmeTrans-ipa (10)", "AcmeTrans-ipa (11)", "AcmeTrans-ipa (12)"] {
            assert_eq!(dest(&p, &e, n), release, "{n}");
        }
        // Only builds are counted.
        assert_eq!(dest(&p, &e, "acmetrans-1.2.0.patch"), r"Hệ thống & App\AcmeTrans\Mã nguồn");
        assert!(p.decisions.iter().all(|d| d.action == Action::Move), "nothing is dropped");

        // Later a newer build arrives: the oldest one already filed makes room, the others are not touched.
        let filed = |name: &str, days: i64| Entry { placed: true, ..within(release, aged(name, days)) };
        let e = [
            filed("AcmeTrans-1.17.0-win-x64.zip", 40),
            filed("AcmeTrans-1.18.0-win-x64.zip", 30),
            filed("AcmeTrans-1.19.0-win-x64.zip", 20),
            aged("AcmeTrans-1.20.0-win-x64.zip", 4),
        ];
        let p = go(&e, &Facts::default());
        assert_eq!(p.decisions.len(), 2, "{:?}", p.decisions);
        assert_eq!(dest(&p, &e, "AcmeTrans-1.20.0-win-x64.zip"), release);
        assert_eq!(dest(&p, &e, "AcmeTrans-1.17.0-win-x64.zip"), old);
        // With nothing new, what is filed stays as it is.
        assert!(go(&e[..3], &Facts::default()).decisions.is_empty());

        // A filed build that is in use (pinned, running) is not pushed out, however old it is.
        let mut used = e.clone();
        used[0].app = true;
        let p = go(&used, &Facts::default());
        assert_eq!(p.decisions.len(), 1, "{:?}", p.decisions);
        assert_eq!(dest(&p, &used, "AcmeTrans-1.20.0-win-x64.zip"), release);

        assert_eq!(version_of("AcmeTrans-1.19.0-win-x64-ban2"), Some(vec![1, 19, 0]));
        assert_eq!(version_of("NWD_RELEASE_20260102030405_abc1234"), Some(vec![20260102030405]));
        assert_eq!(version_of("NWD_DOCUMENT_CENTER_V3_6_3_PHASE4"), Some(vec![3, 6, 3]));
        assert_eq!(version_of("Acme-Remote-Host-v0.8-portable"), Some(vec![0, 8]));
        assert_eq!(version_of("app-v7-win"), Some(vec![7]));
        assert_eq!(
            (version_of("AcmeTrans-ipa (12)"), version_of("AcmeTrans"), version_of("win-x64"), version_of("photo_2024-04-11")),
            (None, None, None, None)
        );
        assert!(version_of("a-1.10.0") > version_of("a-1.9.9"));
    }

    #[test]
    fn folders_of_chat_apps_and_repositories_are_left_alone() {
        let chat = Entry { chat: true, ..dir("Telegram Desktop") };
        let repo = Entry { repo: true, ..dir("du-an-dang-lam") };
        let far = Entry { far: true, ..within(r"E:\Tai ve", f("BL_TESU1002005.pdf")) };
        let cloud = Entry { cloud: true, ..dir("OneDrive Shared") };
        let e = [chat, repo, far, cloud];
        let p = go_with(&e, &Facts::default(), &Rules::default(), 0);
        for (n, s) in [
            ("Telegram Desktop", Stay::Chat),
            ("du-an-dang-lam", Stay::Repo),
            ("BL_TESU1002005.pdf", Stay::Far),
            ("OneDrive Shared", Stay::Online),
        ] {
            let d = of(&p, &e, n);
            assert_eq!((d.action.clone(), d.on, d.dest.as_str()), (Action::Stay(s), false, ""), "{n}");
        }
        assert_eq!(Stay::Chat.label(), "thư mục riêng của app chat");
    }

    #[test]
    fn download_folders_and_old_folders_feed_the_same_tree() {
        let e = [
            f("BL_TESU1002005.pdf"),
            within("Chomre Download", f("PL TESU1002005.pdf")),
            within(r"Tài liệu\Hóa đơn", f("1C26TAB_00001234.pdf")),
            within("File nén", f("AcmeTrans-1.18.0-win-x64.zip")),
            within("Hoa Sen", f("Hop_dong_Hoa_Sen_Ben_Do.docx")),
            within("Mã nguồn", dir("some-lib-main")),
            within(r"C:\Users\an\Downloads\Edge", f("Hop dong thue kho.pdf")),
        ];
        let p = go(&e, &Facts::default());
        let cont = r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005";
        assert_eq!((dest(&p, &e, "BL_TESU1002005.pdf"), dest(&p, &e, "PL TESU1002005.pdf")), (cont.to_owned(), cont.to_owned()));
        assert_eq!(dest(&p, &e, "1C26TAB_00001234.pdf"), r"Công ty & giấy tờ\Hoá đơn, thuế");
        assert_eq!(dest(&p, &e, "AcmeTrans-1.18.0-win-x64.zip"), r"Hệ thống & App\AcmeTrans\Bản cài");
        assert_eq!(dest(&p, &e, "Hop_dong_Hoa_Sen_Ben_Do.docx"), r"Hoa Sen\Hợp đồng, giấy tờ");
        assert_eq!(dest(&p, &e, "some-lib-main"), r"Hệ thống & App\Mã tham khảo");
        assert_eq!(dest(&p, &e, "Hop dong thue kho.pdf"), r"Công ty & giấy tờ\Hợp đồng");
    }

    #[test]
    fn what_waits_stays_listed_until_the_user_or_a_rule_places_it() {
        let e = [
            within("Chờ xếp", f("result.pdf")),
            within("Chờ xếp", f("BL_TESU1002005.pdf")),
            within("Chờ xếp", dir("goi lon xon")),
            within(r"Hoa Sen\Hợp đồng, giấy tờ", f("Hop_dong_Hoa_Sen.docx")),
        ];
        let p = go(&e, &Facts::default());
        // Still nothing to go by: it stays, but is shown so the user can place it.
        let d = of(&p, &e, "result.pdf");
        assert_eq!(
            (d.action.clone(), d.on, d.dest.as_str(), d.area),
            (Action::Stay(Stay::Waiting), false, "Chờ xếp", Some(areas::sample().waiting()))
        );
        assert_eq!(of(&p, &e, "goi lon xon").action, Action::Stay(Stay::Waiting));
        // A rule that fits now takes it out of the waiting area.
        assert_eq!(dest(&p, &e, "BL_TESU1002005.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
        // What already lies where it belongs is not mentioned at all.
        assert_eq!(p.decisions.len(), 3);
    }

    #[test]
    fn the_first_big_tidy_up_can_take_new_files_too() {
        let mut new = f("BL_TESU1002005.pdf");
        new.created = NOW - HOUR;
        new.modified = NOW - HOUR;
        let mut lock = f("đang mở.xlsx");
        lock.locked = true;
        let e = [new, lock];
        assert_eq!(of(&go(&e, &Facts::default()), &e, "BL_TESU1002005.pdf").action, Action::Stay(Stay::Fresh));
        let p = go_with(&e, &Facts::default(), &Rules::default(), 0);
        assert_eq!(dest(&p, &e, "BL_TESU1002005.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2027-01\TESU1002005");
        // What is open in another program stays, new or not.
        assert_eq!(of(&p, &e, "đang mở.xlsx").action, Action::Stay(Stay::InUse));
    }

    #[test]
    fn a_run_can_be_told_to_throw_nothing_away() {
        let mut part = f("film.mkv.crdownload");
        part.modified = NOW - 3 * DAY;
        let mut empty = dir("New folder");
        empty.empty_dir = true;
        let old =
            |n: &str| Entry { size: 900 * MB, created: NOW - 300 * DAY, modified: NOW - 300 * DAY, accessed: NOW - 300 * DAY, ..f(n) };
        let e = [f("Bao cao (1).pdf"), f("Bao cao.pdf"), f("ChromeSetup.exe"), part, empty, old("phim cu.mp4"), f("BL_TESU1002005.pdf")];
        let facts = Facts {
            twins: vec![Twins { members: vec![0, 1], outside: None }],
            installed: vec!["Google Chrome".into()],
            ..Default::default()
        };
        let mut p = go(&e, &facts);
        assert_eq!(p.decisions.iter().filter(|d| matches!(d.action, Action::Trash(_))).count(), 4);
        keep_everything(&mut p, &areas::sample());
        assert!(!p.decisions.iter().any(|d| matches!(d.action, Action::Trash(_) | Action::Review(_))), "{:?}", p.decisions);
        // A copy and an installer are set aside under their own names, each with the reason.
        let d = of(&p, &e, "Bao cao (1).pdf");
        assert_eq!(
            (d.dest.as_str(), d.on, d.why.as_str(), d.area),
            (r"Chờ xếp\Bản trùng", true, "giống hệt Bao cao.pdf, để riêng cho bạn tự xoá", Some(areas::sample().waiting()))
        );
        assert_eq!(dest(&p, &e, "ChromeSetup.exe"), r"Chờ xếp\Bộ cài đã cài");
        // What was only worth a look goes where it belongs; a half download and an empty folder stay put.
        assert_eq!(dest(&p, &e, "phim cu.mp4"), r"Ảnh, Video\Video");
        for n in ["film.mkv.crdownload", "New folder"] {
            assert_eq!((of(&p, &e, n).action.clone(), of(&p, &e, n).on), (Action::Stay(Stay::Spared), false), "{n}");
        }
        // The rest is as it was.
        assert_eq!(dest(&p, &e, "Bao cao.pdf"), r"Công ty & giấy tờ\Công nợ, báo cáo");
        assert_eq!(dest(&p, &e, "BL_TESU1002005.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
    }

    #[test]
    fn large_folder_is_quick() {
        let e: Vec<Entry> = (0..5000)
            .map(|i| match i % 6 {
                0 => f(&format!("tệp số {i} dự án {}.pdf", i % 40)),
                1 => f(&format!("NWD_RELEASE_2026010203{i:04}_5e51cce.zip")),
                2 => f(&format!("BL_TESU1002005_ban_{i}.pdf")),
                3 => dir(&format!("AcmeTrans-ipa ({i})")),
                4 => within("Chomre Download", f(&format!("170000000{i:04}_1111111111111111111.jpg"))),
                _ => f(&format!("Hop dong so {i}.docx")),
            })
            .collect();
        let t = std::time::Instant::now();
        let p = go(&e, &Facts::default());
        let took = t.elapsed();
        println!("lập kế hoạch cho 5.000 mục: {took:?}");
        assert_eq!(p.decisions.len(), 5000);
        // Debug builds run the same work many times slower.
        assert!(took.as_millis() < if cfg!(debug_assertions) { 20_000 } else { 2_000 }, "{took:?}");
    }
}
