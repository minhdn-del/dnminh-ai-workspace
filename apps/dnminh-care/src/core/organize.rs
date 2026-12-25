//! Decides where every file in a messy folder should go, and which ones are no longer needed.
//!
//! Nothing here touches the disk. The result is a plan the user can look over first.

use super::category::{self, Category};
use super::fmt::{DAY, HOUR, MB};
use super::text::{fold, is_installer_noise, looks_random, meaningful, split_ext, tokens, Token};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// One item sitting directly in the folder being organised.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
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
    /// Site it was downloaded from, e.g. "drive.google.com".
    pub host: String,
    /// Product name stored inside an installer.
    pub product: String,
    /// The program identifies itself as a setup.
    pub installer: bool,
}

impl Entry {
    fn born(&self) -> i64 {
        self.created.max(self.modified)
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
    pub packages: HashMap<usize, &'static str>,
    /// Archive index -> (where it was extracted to, contents verified).
    pub extracted: HashMap<usize, (String, bool)>,
    /// Folded names opened recently from Explorer.
    pub recent: HashSet<String>,
    /// Names of installed programs.
    pub installed: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Duplicate(String),
    Installed(String),
    Extracted(String),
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
            Why::Extracted(_) => "Đã giải nén",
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
            Why::Extracted(s) => format!("Đã giải nén ra {s}"),
            Why::Older(s) => format!("Mới hơn: {s}"),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stay {
    Fresh,
    InUse,
    Downloading,
    Folder,
    Online,
    Shortcut,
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
    Contents,
    Topic,
    Kind,
    Theme,
    Project,
    /// Matches a folder the user already made.
    Folder,
    /// Follows earlier corrections.
    Learned,
    /// Travels with a file of the same name.
    Companion,
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub entry: usize,
    pub action: Action,
    /// Folder relative to the root, e.g. `Tài liệu\Hóa đơn`. Empty for items that stay.
    pub dest: String,
    pub reason: Reason,
    /// Ticked in the interface.
    pub on: bool,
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
    fn features(e: &Entry) -> Vec<(String, u32)> {
        let (stem, ext) = split_ext(e.name.rsplit('\\').next().unwrap_or(&e.name));
        let t = tokens(stem);
        let mut v: Vec<(String, u32)> = t
            .iter()
            .zip(meaningful(&t))
            .filter(|(t, keep)| *keep && t.key.chars().count() >= 4)
            .map(|(t, _)| (format!("w:{}", t.key), 2))
            .collect();
        // A correction for one repository must not redirect every other GitHub archive.
        if Category::of(&ext, e.size) == Category::Archive {
            v.retain(|(k, _)| {
                !matches!(k.as_str(), "w:main" | "w:master" | "w:release" | "w:github" | "w:server" | "w:skill" | "w:skills" | "w:setup")
            });
            v.insert(0, (format!("archive:{}", fold(strip_copy_mark(stem).0)), 2));
            return v;
        }
        if !e.host.is_empty() {
            v.push((format!("h:{}:{ext}", e.host), 2));
        }
        v.push((format!("x:{ext}"), 4));
        v
    }

    /// Remembers that the user put this file into `dest`.
    pub fn learn(&mut self, e: &Entry, dest: &str) {
        for (f, _) in Self::features(e) {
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

    pub fn predict(&self, e: &Entry) -> Option<String> {
        for (f, need) in Self::features(e) {
            if let Some(per) = self.votes.get(&f) {
                let total: u32 = per.values().sum();
                if let Some((dest, n)) = per.iter().max_by_key(|(d, n)| (**n, std::cmp::Reverse(d.as_str()))) {
                    if *n >= need && *n * 4 >= total * 3 {
                        return Some(dest.clone());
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
    pub fresh_hours: u32,
}

const THEME_MIN: usize = 3;

pub fn plan(entries: &[Entry], facts: &Facts, rules: &Rules, opt: &Options) -> Plan {
    let n = entries.len();
    let split: Vec<(&str, String)> = entries.iter().map(|e| split_ext(&e.name)).collect();
    let cats: Vec<Category> = (0..n).map(|i| Category::of(&split[i].1, entries[i].size)).collect();
    let mut act: Vec<Option<Action>> = vec![None; n];

    // 1. Things that must not be touched.
    for (i, e) in entries.iter().enumerate() {
        let ext = split[i].1.as_str();
        act[i] = if e.hidden || e.name.starts_with("~$") || e.name.eq_ignore_ascii_case("desktop.ini") {
            Some(Action::Stay(Stay::InUse))
        } else if e.is_dir {
            let fresh = opt.now - e.born() < opt.fresh_hours as i64 * HOUR;
            Some(if e.empty_dir && !fresh && !category::is_own_folder(&e.name) {
                Action::Trash(Why::Empty)
            } else {
                Action::Stay(Stay::Folder)
            })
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
        } else if opt.now - e.born() < opt.fresh_hours as i64 * HOUR {
            Some(Action::Stay(Stay::Fresh))
        } else {
            None
        };
    }

    // 2. Things that are clearly no longer needed.
    for t in &facts.twins {
        let keep = if t.outside.is_some() { None } else { best_copy(entries, &t.members) };
        let of = match (&t.outside, keep) {
            (Some(p), _) => p.clone(),
            (None, Some(k)) => entries[k].name.clone(),
            _ => continue,
        };
        for &i in &t.members {
            if Some(i) != keep && act[i].is_none() && entries[i].size > 0 {
                act[i] = Some(Action::Trash(Why::Duplicate(of.clone())));
            }
        }
    }
    for i in 0..n {
        if act[i].is_some() {
            continue;
        }
        let (e, ext) = (&entries[i], split[i].1.as_str());
        let age = opt.now - e.born();
        if e.size == 0 {
            act[i] = Some(Action::Trash(Why::Empty));
        } else if matches!(ext, "torrent" | "metalink" | "nzb") && age > 7 * DAY {
            act[i] = Some(Action::Trash(Why::Leftover));
        } else if facts.packages.get(&i) == Some(&super::pack::SKILLS) {
            // Keep portable skill bundles even if they have been unpacked.
            continue;
        } else if let Some((folder, sure)) = facts.extracted.get(&i) {
            let w = Why::Extracted(folder.clone());
            act[i] = Some(if *sure { Action::Trash(w) } else { Action::Review(w) });
        } else if category::is_installer_ext(ext) {
            if let Some(app) = installed_match(e, split[i].0, &facts.installed) {
                act[i] = Some(Action::Trash(Why::Installed(app)));
            } else if age > 90 * DAY {
                act[i] = Some(Action::Review(Why::OldInstaller));
            }
        }
    }
    for (old, newer) in superseded(entries, &split, &cats, &act) {
        act[old] = Some(Action::Review(Why::Older(entries[newer].name.clone())));
    }
    for i in 0..n {
        let e = &entries[i];
        if act[i].is_none() && e.size >= 200 * MB && !facts.recent.contains(&fold(&e.name)) {
            let touched = e.born().max(e.accessed);
            if opt.now - touched > 180 * DAY {
                act[i] = Some(Action::Review(Why::Stale));
            }
        }
    }

    // 3. A home for everything else. Items under review get one too, for "keep".
    let sortable: Vec<usize> = (0..n).filter(|&i| !matches!(act[i], Some(Action::Stay(_)) | Some(Action::Trash(_)))).collect();
    let mut dest: Vec<Option<(String, Reason)>> = vec![None; n];
    let homes = user_folders(entries);
    for &i in &sortable {
        let topic = super::pack::by_name(split[i].0, &split[i].1, cats[i]);
        let pack = facts.packages.get(&i).copied();
        if let Some(d) = rules.predict(&entries[i]) {
            dest[i] = Some((d, Reason::Learned));
        } else if pack == Some(super::pack::SKILLS) && topic != Some(super::pack::MCP) {
            dest[i] = Some((super::pack::SKILLS.into(), Reason::Contents));
        } else if let Some(d) = topic {
            dest[i] = Some((d.into(), Reason::Topic));
        } else if let Some(d) = pack {
            dest[i] = Some((d.into(), Reason::Contents));
        } else if !matches!(cats[i], Category::Software | Category::Archive) {
            if let Some(f) = matching_folder(split[i].0, &homes) {
                dest[i] = Some((f, Reason::Folder));
            }
        }
    }
    let loose: Vec<usize> =
        sortable.iter().copied().filter(|&i| dest[i].is_none() && cats[i] != Category::Software && act[i].is_none()).collect();
    for (name, members) in projects(&loose, &split, &cats) {
        // Reuse a folder that already has this name, whatever its accents.
        let key = fold(&name);
        let folder = entries.iter().find(|e| e.is_dir && fold(&e.name) == key).map(|e| e.name.clone()).unwrap_or(name);
        for i in members {
            dest[i] = Some((folder.clone(), Reason::Project));
        }
    }

    let mut tally: HashMap<(Category, &str), usize> = HashMap::new();
    for &i in &sortable {
        if dest[i].is_none() {
            if let Some(t) = category::theme(split[i].0, &split[i].1, cats[i]) {
                *tally.entry((t.category, t.folder)).or_insert(0) += 1;
            }
        }
    }
    for &i in &sortable {
        if dest[i].is_some() {
            continue;
        }
        dest[i] = Some(match category::theme(split[i].0, &split[i].1, cats[i]) {
            Some(t) if t.always || tally[&(t.category, t.folder)] >= THEME_MIN => {
                (format!("{}\\{}", t.category.folder(), t.folder), Reason::Theme)
            }
            Some(t) => (t.category.folder().to_owned(), Reason::Kind),
            None => (cats[i].folder().to_owned(), Reason::Kind),
        });
    }
    companions(&sortable, &split, &cats, &mut dest);

    let decisions = (0..n)
        .filter(|&i| !(entries[i].hidden || entries[i].is_dir && category::is_own_folder(&entries[i].name)))
        .map(|i| {
            let action = act[i].clone().unwrap_or(Action::Move);
            let on = matches!(action, Action::Move | Action::Trash(_));
            let (dest, reason) = dest[i].clone().unwrap_or((String::new(), Reason::Kind));
            Decision { entry: i, action, dest, reason, on }
        })
        .collect();
    Plan { decisions }
}

/// Copy marks that browsers and Explorer add: "a (1)", "a - Copy", "a - Bản sao (2)".
pub fn strip_copy_mark(stem: &str) -> (&str, bool) {
    let mut s = stem.trim_end();
    let mut hit = false;
    loop {
        let before = s;
        if let Some(open) = s.rfind('(') {
            if s.ends_with(')') && open > 0 {
                let inner = &s[open + 1..s.len() - 1];
                if !inner.is_empty() && inner.len() <= 3 && inner.bytes().all(|b| b.is_ascii_digit()) {
                    s = s[..open].trim_end();
                }
            }
        }
        for mark in [" - copy", " - bản sao", " copy", "_copy", " - sao chép"] {
            // Compare on characters: lowercase Vietnamese may differ in byte length.
            let tail: String = s.chars().rev().take(mark.chars().count()).collect::<Vec<_>>().into_iter().rev().collect();
            if tail.to_lowercase() == mark {
                let cut = s.len() - tail.len();
                if cut > 0 {
                    s = s[..cut].trim_end();
                }
            }
        }
        if s == before {
            return (s, hit);
        }
        hit = true;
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
fn superseded(entries: &[Entry], split: &[(&str, String)], cats: &[Category], act: &[Option<Action>]) -> Vec<(usize, usize)> {
    let mut m: HashMap<(String, &str), Vec<(usize, bool)>> = HashMap::new();
    for i in 0..entries.len() {
        let free = matches!(act[i], None | Some(Action::Stay(Stay::Fresh)));
        if !free || entries[i].is_dir || !matches!(cats[i], Category::Document | Category::Design) {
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

/// Folders the user made, as (word sequence, name).
fn user_folders(entries: &[Entry]) -> Vec<(Vec<String>, String)> {
    entries
        .iter()
        .filter(|e| e.is_dir && !e.hidden && !e.empty_dir && !category::is_own_folder(&e.name))
        .filter_map(|e| {
            let w: Vec<Token> = tokens(&e.name);
            let useful: usize = w.iter().zip(meaningful(&w)).filter(|x| x.1).map(|(t, _)| t.key.chars().count()).sum();
            // "luan van" or "marketing", but not "abc" or "New folder (2)".
            (w.len() <= 5 && useful >= 5 && w.iter().all(|t| !looks_random(&t.key)))
                .then(|| (w.into_iter().map(|t| t.key).collect(), e.name.clone()))
        })
        .collect()
}

fn matching_folder(stem: &str, homes: &[(Vec<String>, String)]) -> Option<String> {
    let w: Vec<String> = tokens(stem).into_iter().map(|t| t.key).collect();
    homes
        .iter()
        .filter(|(k, _)| w.len() > k.len() && w.windows(k.len()).any(|x| x == k.as_slice()))
        .max_by_key(|(k, _)| k.len())
        .map(|(_, name)| name.clone())
}

/// Phrases too common to name a project on their own.
const GENERIC_PHRASES: &[&str] = &[
    "cong ty",
    "ke hoach",
    "danh sach",
    "thong bao",
    "quy trinh",
    "huong dan",
    "bieu mau",
    "tong hop",
    "chi tiet",
    "noi dung",
    "thong tin",
    "so lieu",
    "tai khoan",
    "khach hang",
    "san pham",
    "du an",
    "du lieu",
    "gioi thieu",
    "viet nam",
    "ha noi",
    "sai gon",
    "ho chi minh",
    "nhan vien",
    "phong ban",
    "cong viec",
    "hinh nen",
    "bai viet",
    "mau don",
    "quyet dinh",
    "cong van",
    "to trinh",
    "user manual",
    "user guide",
    "wallpaper",
    "manual",
];

/// Single Vietnamese syllables carry little meaning alone.
const SYLLABLES: &[&str] = &[
    "truong", "nghien", "khuyen", "chuong", "thuong", "phuong", "nguyen", "quyen", "tuyen", "chuyen", "nghiem", "khoang", "nghiep",
    "huynh", "thuyet", "nhanh", "khach", "thanh", "nguoi", "nghia", "trinh", "duong", "tieng",
];

/// Finds words shared by several files that together look like one project.
fn projects(files: &[usize], split: &[(&str, String)], cats: &[Category]) -> Vec<(String, Vec<usize>)> {
    struct Phrase {
        files: Vec<usize>,
        raw: HashMap<String, usize>,
        words: usize,
    }
    let mut left: Vec<usize> =
        files.iter().copied().filter(|&i| !category::theme(split[i].0, &split[i].1, cats[i]).is_some_and(|t| t.always)).collect();
    let total = left.len();
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();

    while out.len() < 6 {
        let mut m: HashMap<String, Phrase> = HashMap::new();
        for &i in &left {
            let t = tokens(split[i].0);
            let keep = meaningful(&t);
            let mut from = 0;
            while from < t.len() {
                if !keep[from] {
                    from += 1;
                    continue;
                }
                let end = (from..t.len()).find(|&k| !keep[k]).unwrap_or(t.len());
                let run = &t[from..end];
                for n in 1..=4usize {
                    for g in run.windows(n) {
                        let key = g.iter().map(|x| x.key.as_str()).collect::<Vec<_>>().join(" ");
                        let p = m.entry(key).or_insert_with(|| Phrase { files: vec![], raw: HashMap::new(), words: n });
                        if p.files.last() != Some(&i) {
                            p.files.push(i);
                            *p.raw.entry(spelled(g)).or_insert(0) += 1;
                        }
                    }
                }
                from = end;
            }
        }
        let best = m
            .into_iter()
            .filter(|(key, p)| {
                let support = p.files.len();
                let enough = if p.words == 1 { support >= 5 } else { support >= 4 };
                let whole_folder = total >= 20 && support * 2 > total;
                let vague = category::is_theme_phrase(key)
                    || GENERIC_PHRASES.contains(&key.as_str())
                    || p.words == 1
                        && (key.chars().count() < 6 || SYLLABLES.contains(&key.as_str()) || p.raw.keys().any(|r| !r.is_ascii()));
                enough && !whole_folder && !vague
            })
            .max_by(|(ka, a), (kb, b)| {
                let score = |p: &Phrase| p.files.len() as f32 * (1.0 + 0.6 * (p.words as f32 - 1.0));
                score(a).total_cmp(&score(b)).then(a.words.cmp(&b.words)).then_with(|| kb.cmp(ka))
            });
        let Some((key, mut p)) = best else { break };
        if let Some(raw) = widen(&key, &p.files, split) {
            p.raw = raw;
        }
        let name = p
            .raw
            .into_iter()
            // Prefer the spelling with accents, then the most common one.
            .max_by_key(|(r, n)| (!r.is_ascii(), *n, std::cmp::Reverse(r.clone())))
            .map(|(r, _)| title(&r))
            .unwrap_or_default();
        let name = safe_folder_name(&name);
        if name.is_empty() {
            break;
        }
        left.retain(|i| !p.files.contains(i));
        out.push((name, p.files));
    }
    out
}

fn spelled(g: &[Token]) -> String {
    g.iter().enumerate().fold(String::new(), |mut s, (k, x)| {
        if k > 0 && !x.glued {
            s.push(' ');
        }
        s.push_str(&x.raw);
        s
    })
}

/// Adds a neighbouring word every file shares, so "Office" becomes "The Office".
fn widen(key: &str, files: &[usize], split: &[(&str, String)]) -> Option<HashMap<String, usize>> {
    let words: Vec<&str> = key.split(' ').collect();
    let hits: Vec<(Vec<Token>, usize)> = files
        .iter()
        .filter_map(|&i| {
            let t = tokens(split[i].0);
            let at = t.windows(words.len()).position(|w| w.iter().zip(&words).all(|(a, b)| a.key == *b))?;
            Some((t, at))
        })
        .collect();
    type Hit = (Vec<Token>, usize);
    let shared = |pick: &dyn Fn(&Hit) -> Option<String>| {
        let first = hits.first().and_then(pick)?;
        let word = first.chars().count() >= 2 && first.chars().all(char::is_alphabetic);
        (word && hits.iter().all(|h| pick(h).as_ref() == Some(&first))).then_some(())
    };
    let before = shared(&|h| h.1.checked_sub(1).map(|k| h.0[k].key.clone())).is_some();
    let after = shared(&|h| h.0.get(h.1 + words.len()).map(|t| t.key.clone())).is_some();
    if !before && !after {
        return None;
    }
    let mut raw = HashMap::new();
    for (t, at) in &hits {
        let s = spelled(&t[at - before as usize..at + words.len() + after as usize]);
        *raw.entry(s).or_insert(0) += 1;
    }
    Some(raw)
}

fn title(s: &str) -> String {
    if s.chars().any(|c| c.is_uppercase()) {
        return s.to_owned();
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Files that belong together by name: invoice.pdf + invoice.xml, film.mkv + film.srt.
fn companions(files: &[usize], split: &[(&str, String)], cats: &[Category], dest: &mut [Option<(String, Reason)>]) {
    let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
    for &i in files {
        by_stem.entry(fold(split[i].0)).or_default().push(i);
    }
    let is_subtitle = |i: usize| matches!(split[i].1.as_str(), "srt" | "ass" | "vtt" | "sub" | "idx");
    let rank = |i: usize| match cats[i] {
        _ if is_subtitle(i) => 9,
        Category::Video => 0,
        Category::Design => 1,
        Category::Document => 2,
        Category::Image => 3,
        _ => 9,
    };
    for v in by_stem.into_values() {
        if v.len() < 2 || v.len() > 6 {
            continue;
        }
        let lead = v.iter().copied().min_by_key(|&i| (rank(i), i)).unwrap();
        if rank(lead) == 9 {
            continue;
        }
        let home = dest[lead].clone();
        for i in v {
            if i != lead
                && rank(i) == 9
                && !matches!(dest[i], Some((_, Reason::Learned | Reason::Topic)))
                && !matches!(cats[i], Category::Software | Category::Archive)
            {
                if let Some((d, _)) = &home {
                    dest[i] = Some((d.clone(), Reason::Companion));
                }
            }
        }
    }
}

/// Makes a string usable as a Windows folder name.
pub fn safe_folder_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).collect();
    let joined = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = joined.chars().take(60).collect();
    let t = short.trim_end_matches(['.', ' ']).to_owned();
    const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];
    let low = t.to_lowercase();
    let device = low.len() == 4 && (low.starts_with("com") || low.starts_with("lpt")) && low.as_bytes()[3].is_ascii_digit();
    if RESERVED.contains(&low.as_str()) || device {
        format!("{t}_")
    } else {
        t
    }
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
    use super::*;

    const NOW: i64 = 1_800_000_000;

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
    fn go(e: &[Entry], facts: &Facts) -> Plan {
        plan(e, facts, &Rules::default(), &Options { now: NOW, fresh_hours: 24 })
    }
    fn of<'a>(p: &'a Plan, e: &[Entry], name: &str) -> &'a Decision {
        p.decisions.iter().find(|d| e[d.entry].name == name).unwrap_or_else(|| panic!("{name} not in plan"))
    }

    #[test]
    fn sorts_by_kind() {
        let e = [f("Ghi chú.docx"), f("IMG_2031.jpg"), f("nhạc.mp3"), f("phim.mkv"), f("ảnh.psd"), f("lạ.qqq")];
        let p = go(&e, &Facts::default());
        for (n, d) in [
            ("Ghi chú.docx", "Tài liệu"),
            ("IMG_2031.jpg", "Hình ảnh"),
            ("nhạc.mp3", "Âm thanh"),
            ("phim.mkv", "Video"),
            ("ảnh.psd", "Thiết kế"),
            ("lạ.qqq", "Khác"),
        ] {
            assert_eq!(of(&p, &e, n).dest, d);
            assert_eq!(of(&p, &e, n).action, Action::Move);
        }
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
        let e = [new, lock, cloud, hid, f("app.lnk"), dir("Dự án")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "mới.pdf").action, Action::Stay(Stay::Fresh));
        assert_eq!(of(&p, &e, "đang mở.xlsx").action, Action::Stay(Stay::InUse));
        assert_eq!(of(&p, &e, "online.pdf").action, Action::Stay(Stay::Online));
        assert_eq!(of(&p, &e, "app.lnk").action, Action::Stay(Stay::Shortcut));
        assert_eq!(of(&p, &e, "Dự án").action, Action::Stay(Stay::Folder));
        assert!(p.decisions.iter().all(|d| e[d.entry].name != "ẩn.dat"));
        assert!(p.decisions.iter().all(|d| !d.on));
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
    }

    #[test]
    fn never_trashes_every_copy() {
        // Even when all copies look like copies, one survives.
        let e = [f("a (1).zip"), f("a (2).zip")];
        let facts = Facts { twins: vec![Twins { members: vec![0, 1], outside: None }], ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(p.decisions.iter().filter(|d| matches!(d.action, Action::Trash(_))).count(), 1);
        // With a sorted copy elsewhere, both may go.
        let facts = Facts { twins: vec![Twins { members: vec![0, 1], outside: Some(r"File nén\a.zip".into()) }], ..Default::default() };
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
            assert_eq!(of(&p, &e, n).action, Action::Move, "{n}");
            assert_eq!(of(&p, &e, n).dest, "Phần mềm");
        }
    }

    #[test]
    fn removes_leftovers() {
        let mut part = f("film.mkv.crdownload");
        part.modified = NOW - 3 * DAY;
        let mut now = f("big.iso.crdownload");
        now.modified = NOW - 60;
        let mut empty = f("rỗng.txt");
        empty.size = 0;
        let mut d = dir("New folder");
        d.empty_dir = true;
        let e = [part, now, empty, d, f("x.torrent")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "film.mkv.crdownload").action, Action::Trash(Why::Partial));
        assert_eq!(of(&p, &e, "big.iso.crdownload").action, Action::Stay(Stay::Downloading));
        assert_eq!(of(&p, &e, "rỗng.txt").action, Action::Trash(Why::Empty));
        assert_eq!(of(&p, &e, "New folder").action, Action::Trash(Why::Empty));
        assert_eq!(of(&p, &e, "x.torrent").action, Action::Trash(Why::Leftover));
    }

    #[test]
    fn extracted_archives() {
        let e = [f("web.zip"), f("tài liệu.rar"), dir("web"), dir("tài liệu")];
        let facts =
            Facts { extracted: HashMap::from([(0, ("web".into(), true)), (1, ("tài liệu".into(), false))]), ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(of(&p, &e, "web.zip").action, Action::Trash(Why::Extracted("web".into())));
        let r = of(&p, &e, "tài liệu.rar");
        assert_eq!(r.action, Action::Review(Why::Extracted("tài liệu".into())));
        assert!(!r.on, "unverified archives need the user's say");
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
        assert!(!of(&p, &e, "Báo cáo thực tập v1.docx").dest.is_empty(), "review items know where they would go");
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
    fn themes_need_a_few_files() {
        let e = [f("Hóa đơn điện 1.pdf"), f("hoa don nuoc.pdf"), f("invoice-net.pdf"), f("Hợp đồng nhà.pdf")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "invoice-net.pdf").dest, r"Tài liệu\Hóa đơn");
        assert_eq!(of(&p, &e, "Hợp đồng nhà.pdf").dest, "Tài liệu");
    }

    #[test]
    fn finds_projects_across_file_types() {
        let mut e: Vec<Entry> =
            ["Sao Mai Spa logo.png", "sao mai spa menu.pdf", "SaoMaiSpa_banner.psd", "Bảng giá Sao Mai Spa.xlsx", "video sao mai spa.mp4"]
                .map(f)
                .to_vec();
        e.extend(["a1.pdf", "chuyến đi.jpg", "ghi âm.mp3", "xyz.docx"].map(f));
        let p = go(&e, &Facts::default());
        for d in &p.decisions[..5] {
            assert_eq!(d.reason, Reason::Project, "{}", e[d.entry].name);
            assert_eq!(fold(&d.dest), "sao mai spa");
        }
        assert!(p.decisions[5..].iter().all(|d| d.reason != Reason::Project));
    }

    #[test]
    fn project_names_include_shared_small_words() {
        let mut e: Vec<Entry> = (1..=6).map(|i| f(&format!("The.Office.S01E0{i}.mkv"))).collect();
        e.extend(["a.pdf", "b.pdf", "c.pdf", "d.jpg", "e.jpg", "g.jpg", "h.jpg"].map(f));
        let p = go(&e, &Facts::default());
        assert_eq!(p.decisions[0].dest, "The Office");
        assert_eq!(p.decisions[8].dest, "Tài liệu");
    }

    #[test]
    fn camera_photos_and_generic_words_make_no_project() {
        let mut e: Vec<Entry> = (0..12).map(|i| f(&format!("IMG_{}.jpg", 2000 + i))).collect();
        e.extend((0..6).map(|i| f(&format!("Danh sách {}.docx", (b'a' + i) as char))));
        e.extend((0..6).map(|i| f(&format!("Kế hoạch tháng {i}.docx"))));
        let p = go(&e, &Facts::default());
        assert!(p.decisions.iter().all(|d| d.reason != Reason::Project), "{:?}", p.buckets(&e));
    }

    #[test]
    fn uses_folders_the_user_already_made() {
        let e = [dir("Luận văn"), f("luan van chuong 1.docx"), f("Bìa luận văn.pdf"), f("khác.pdf"), dir("New folder")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "luan van chuong 1.docx").dest, "Luận văn");
        assert_eq!(of(&p, &e, "Bìa luận văn.pdf").dest, "Luận văn");
        assert_eq!(of(&p, &e, "khác.pdf").dest, "Tài liệu");
    }

    #[test]
    fn companions_travel_together() {
        let e = [f("1C24TAA_00012.pdf"), f("1C24TAA_00012.xml"), f("Phim hay.mkv"), f("Phim hay.srt")];
        let p = go(&e, &Facts::default());
        assert_eq!(of(&p, &e, "1C24TAA_00012.xml").dest, "Tài liệu");
        assert_eq!(of(&p, &e, "Phim hay.srt").dest, "Video");
    }

    #[test]
    fn learns_from_corrections() {
        let mut r = Rules::default();
        let mut a = f("ke hoach tiktok 1.docx");
        a.host = "docs.google.com".into();
        r.learn(&a, "Marketing");
        let e = [f("video tiktok thang 5.mp4"), f("ảnh.png")];
        let p = plan(&e, &Facts::default(), &r, &Options { now: NOW, fresh_hours: 24 });
        assert_eq!(
            (of(&p, &e, "video tiktok thang 5.mp4").dest.as_str(), of(&p, &e, "video tiktok thang 5.mp4").reason),
            ("Marketing", Reason::Learned)
        );
        assert_eq!(of(&p, &e, "ảnh.png").dest, "Hình ảnh");
        // Changing one's mind wins.
        r.learn(&f("tiktok.docx"), "Việc cũ");
        r.learn(&f("tiktok.docx"), "Việc cũ");
        assert_eq!(r.predict(&f("tiktok 9.docx")).unwrap(), "Việc cũ");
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
    }

    #[test]
    fn split_rar_volumes_stay_together() {
        let e = [f("agent.part01.rar"), f("agent.part02.rar")];
        assert!(go(&e, &Facts::default()).decisions.iter().all(|d| !d.on));
    }

    #[test]
    fn explicit_server_name_outranks_bundled_examples() {
        let e = [f("github-mcp-server-main.zip"), f("unknown.zip")];
        let facts =
            Facts { packages: HashMap::from([(0, super::super::pack::SKILLS), (1, super::super::pack::SKILLS)]), ..Default::default() };
        let p = go(&e, &facts);
        assert_eq!(p.decisions[0].dest, r"AI\MCP");
        assert_eq!(p.decisions[1].dest, r"AI\Skills");
    }

    #[test]
    fn separate_downloads_from_one_site() {
        let mut e = [f("playwright-cli-main.zip"), f("xyz-main.zip"), f("abc-main.rar"), f("foo-main.zip")];
        for file in &mut e {
            file.host = "github.com".into();
        }
        let mut rules = Rules::default();
        rules.learn(&e[3], "Test");
        let facts = Facts {
            packages: HashMap::from([(0, super::super::pack::SKILLS), (1, "Mã nguồn"), (2, "Hình ảnh")]),
            ..Default::default()
        };
        let p = plan(&e, &facts, &rules, &Options { now: NOW, fresh_hours: 24 });
        for (file, dir) in e.iter().zip([r"AI\Skills", "Mã nguồn", "Hình ảnh", "Test"]) {
            assert_eq!(of(&p, &e, &file.name).dest, dir);
        }
    }

    #[test]
    fn large_folder_is_quick() {
        let e: Vec<Entry> = (0..5000).map(|i| f(&format!("tệp số {} dự án {}.pdf", i, i % 40))).collect();
        let t = std::time::Instant::now();
        assert_eq!(go(&e, &Facts::default()).decisions.len(), 5000);
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }
}
