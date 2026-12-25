//! Looks through a messy folder, carries out the approved plan, and can take it back.

use super::files::{self, Item};
use super::in_use::Watch;
use super::reg::{Key, HKCU, HKLM};
use super::twins::hash;
use super::{data_dir, folder_icon, long, now, now_ms, recycle};
use crate::core::areas::{containers, Book, Inner};
use crate::core::category;
use crate::core::in_use::InUse;
use crate::core::journal::{self, Record, Step, Writer};
use crate::core::organize::{self, Action, Decision, Entry, Facts, Options, Plan, Rules, Stay, Twins, Why};
use crate::core::text::{fold, split_ext};
use crate::core::{folder_icon as picture, pack, rar, store, zip};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Shared with the interface while a folder is being read.
#[derive(Default)]
pub struct Progress {
    /// 0 to 1000.
    pub part: AtomicU32,
    pub cancel: AtomicBool,
}

#[derive(Clone, Debug, Default)]
pub struct Job {
    pub root: String,
    pub entries: Vec<Entry>,
    pub plan: Plan,
    /// The rules the plan was made with.
    pub book: Arc<Book>,
    /// Folders besides the root whose contents were read: download folders, and folders an
    /// earlier version made that are being opened up.
    pub inboxes: Vec<String>,
    /// Milliseconds spent reading the disk, and working out the plan.
    pub took: (u64, u64),
    /// How the paths in use were gathered: milliseconds for all of it, how many paths, and
    /// what each source gave.
    pub in_use: (u64, usize, Vec<super::in_use::Source>),
}

impl Job {
    /// Where an entry lies on disk.
    pub fn path(&self, e: &Entry) -> String {
        source(&self.root, e)
    }
}

fn at(root: &str, name: &str) -> String {
    format!(r"{}\{name}", root.trim_end_matches('\\'))
}

fn is_full(path: &str) -> bool {
    path.starts_with(r"\\") || path.as_bytes().get(1) == Some(&b':')
}

/// A path below the root, or a full path left as it is.
fn place(root: &str, rel: &str) -> String {
    if is_full(rel) {
        rel.to_owned()
    } else {
        at(root, rel)
    }
}

/// Where an entry lies on disk.
pub fn source(root: &str, e: &Entry) -> String {
    place(root, &e.path())
}

fn rules_path() -> PathBuf {
    data_dir().join("rules.json")
}
pub fn load_rules() -> Rules {
    store::load_json(&rules_path())
}
/// Reads what was learned without touching the file, even a broken one.
pub fn peek_rules() -> Rules {
    std::fs::read(rules_path()).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}
pub fn save_rules(r: &Rules) {
    let _ = store::save_json(&rules_path(), r);
}
/// The book of areas: the built-in one, with `areas.json` from the data folder laid over it.
pub fn load_book() -> Book {
    Book::with(std::fs::read_to_string(data_dir().join("areas.json")).ok().as_deref())
}
fn history_dir() -> PathBuf {
    data_dir().join("history")
}
pub fn history() -> Vec<Record> {
    journal::list(&history_dir())
}

/// Folders that must never be tidied: moving things out of them breaks Windows or programs.
pub fn is_allowed(root: &str) -> bool {
    let low = root.to_lowercase();
    let low = low.trim_end_matches('\\');
    let parts: Vec<&str> = low.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.len() < 2 || low.starts_with(r"\\") || !low.is_char_boundary(1) || &low[1..2] != ":" {
        return false; // whole drives and network paths
    }
    let home = files::home().to_lowercase();
    let home = home.trim_end_matches('\\');
    let banned = ["windows", "program files", "program files (x86)", "programdata", "users", "$recycle.bin", "perflogs", "recovery"];
    let inside_home = low.starts_with(&format!(r"{home}\"));
    if low == home || !inside_home && banned.contains(&parts[1]) {
        return false;
    }
    !parts.iter().any(|p| matches!(*p, "appdata" | ".git" | "node_modules" | "$recycle.bin" | "system volume information"))
        && !files::exists(&at(root, ".git"))
}

/// Would-be setup programs say so in their version information.
fn is_setup(v: &files::Version) -> bool {
    let d = format!("{} {}", v.description, v.product).to_lowercase();
    ["setup", "installer", "install", "bootstrapper"].iter().any(|w| d.contains(w))
}

/// Files inside the folders of the tree, as paths relative to the root.
fn sorted_files(root: &str, dirs: &[String], out: &mut Vec<(String, u64)>) {
    fn go(root: &str, rel: &str, out: &mut Vec<(String, u64)>, depth: u32) {
        let mut subs = Vec::new();
        files::each(&at(root, rel), |i: Item| {
            if i.is_link() || i.is_online() || i.is_hidden() {
                return;
            }
            let r = format!(r"{rel}\{}", i.name);
            if i.is_dir() {
                subs.push(r);
            } else if i.size > 0 {
                out.push((r, i.size));
            }
        });
        // Area, section, month, container: four folders deep at most.
        if depth < 4 {
            for s in subs {
                go(root, &s, out, depth + 1);
            }
        }
    }
    for d in dirs {
        go(root, d, out, 0);
    }
}

/// Groups byte-identical files. Only files that share a size are ever read.
fn twins(root: &str, entries: &[Entry], own: &[String], p: &Progress) -> Vec<Twins> {
    let mut sorted = Vec::new();
    sorted_files(root, own, &mut sorted);
    // What was listed as an entry (the waiting area, builds already filed) is not "elsewhere".
    let listed: HashSet<String> = entries.iter().map(|e| fold(&e.path())).collect();
    let within: Vec<String> = entries.iter().filter(|e| e.is_dir && !e.dir.is_empty()).map(|e| format!(r"{}\", fold(&e.path()))).collect();
    sorted.retain(|(rel, _)| {
        let key = fold(rel);
        !listed.contains(&key) && !within.iter().any(|d| key.starts_with(d.as_str()))
    });

    enum Who {
        Here(usize),
        There(String),
    }
    let mut by_size: HashMap<u64, Vec<Who>> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        let (_, ext) = split_ext(&e.name);
        if !e.is_dir && !e.hidden && !e.cloud && !e.locked && !e.far && !e.placed && e.size > 0 && !category::is_partial(&ext) {
            by_size.entry(e.size).or_default().push(Who::Here(i));
        }
    }
    for (rel, size) in sorted {
        if let Some(v) = by_size.get_mut(&size) {
            v.push(Who::There(rel));
        }
    }
    let path = |w: &Who| match w {
        Who::Here(i) => source(root, &entries[*i]),
        Who::There(r) => at(root, r),
    };
    let groups: Vec<(u64, Vec<Who>)> = by_size.into_iter().filter(|g| g.1.len() > 1).collect();
    let total: u64 = groups.iter().map(|g| g.0 * g.1.len() as u64).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut out = Vec::new();
    for (size, list) in groups {
        let mut quick: HashMap<u64, Vec<Who>> = HashMap::new();
        for w in list {
            if let Some(h) = hash(&path(&w), size, false, &p.cancel) {
                quick.entry(h).or_default().push(w);
            }
        }
        for v in quick.into_values().filter(|v| v.len() > 1) {
            let mut full: HashMap<u64, Vec<Who>> = HashMap::new();
            for w in v {
                if p.cancel.load(Ordering::Relaxed) {
                    return out;
                }
                if let Some(h) = hash(&path(&w), size, true, &p.cancel) {
                    full.entry(h).or_default().push(w);
                }
                done += size;
                p.part.store((200 + done * 700 / total).min(900) as u32, Ordering::Relaxed);
            }
            for v in full.into_values().filter(|v| v.len() > 1) {
                let mut t = Twins::default();
                for w in v {
                    match w {
                        Who::Here(i) => t.members.push(i),
                        Who::There(r) => t.outside = t.outside.or(Some(r)),
                    }
                }
                if !t.members.is_empty() {
                    t.members.sort_unstable();
                    out.push(t);
                }
            }
        }
    }
    out
}

fn size_of(path: &str) -> Option<u64> {
    std::fs::metadata(long(path)).ok().filter(|m| m.is_file()).map(|m| m.len())
}

/// What an archive holds, and the folder beside it that it was unpacked into, if any.
fn unpacked(root: &str, entries: &[Entry], i: usize, packages: &mut HashMap<usize, &'static str>) -> Option<usize> {
    let e = &entries[i];
    let (stem, ext) = split_ext(&e.name);
    let path = source(root, e);
    // Only a folder that lies next to the archive counts.
    let folder = |name: &str| {
        let key = fold(name);
        entries.iter().position(|x| x.is_dir && !x.empty_dir && !x.chat && x.dir == e.dir && fold(&x.name) == key)
    };
    match ext.as_str() {
        "zip" => {
            let mut f = File::open(long(&path)).ok()?;
            let list = zip::list(&mut f).ok().filter(|l| !l.is_empty() && l.len() <= 50_000)?;
            if let Some(label) = pack::contents(list.iter().map(|x| x.path.as_str())) {
                packages.insert(i, label);
            }
            // Untrusted member names must never become absolute or parent paths.
            if list.iter().any(|x| x.path.contains(':') || x.path.split('/').any(|p| p.is_empty() || matches!(p, "." | ".."))) {
                return None;
            }
            let mut tries: Vec<usize> = folder(stem).into_iter().collect();
            tries.extend(folder(organize::strip_copy_mark(stem).0));
            if let Some(top) = list[0].path.split_once('/').map(|x| x.0) {
                if list.iter().all(|x| x.path.starts_with(&format!("{top}/"))) {
                    tries.extend(folder(top));
                }
            }
            tries.dedup();
            tries.into_iter().find(|&t| {
                let base = source(root, &entries[t]);
                zip::coverage(&list, &entries[t].name, |rel| size_of(&at(&base, &rel.replace('/', r"\")))) >= 0.95
            })
        }
        "rar" | "7z" | "tar" | "tgz" | "gz" | "bz2" | "xz" => {
            if ext == "rar" {
                let f = File::open(long(&path)).ok()?;
                if let Some(names) = rar::names(std::io::BufReader::new(f)) {
                    if let Some(label) = pack::contents(names.iter().map(String::as_str)) {
                        packages.insert(i, label);
                    }
                }
            }
            // Contents cannot be compared cheaply; the shared name has to do.
            let name = stem.strip_suffix(".tar").unwrap_or(stem);
            let name = name.strip_suffix(".part1").or_else(|| name.strip_suffix(".part01")).unwrap_or(name);
            folder(name)
        }
        _ => None,
    }
}

/// Folded names of documents opened lately, from Explorer's own list.
fn recent() -> HashSet<String> {
    let cut = now() - 180 * 86_400;
    let mut v = HashSet::new();
    files::each(&format!(r"{}\Microsoft\Windows\Recent", files::roaming()), |i| {
        if i.modified > cut {
            if let Some(n) = i.name.strip_suffix(".lnk") {
                v.insert(fold(n));
            }
        }
    });
    v
}

fn installed_names() -> Vec<String> {
    let mut v = Vec::new();
    for (root, base) in [
        (HKLM, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKLM, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKCU, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Some(k) = Key::read(root, base) else { continue };
        v.extend(k.subkeys().iter().filter_map(|s| k.sub(s)?.string("DisplayName")).filter(|n| !n.trim().is_empty()));
    }
    v.extend(super::startup::packages().into_iter().map(|p| p.1));
    v.sort_unstable();
    v.dedup();
    v
}

/// What a folder is to the sorting, by where it lies and what it is called.
enum Role {
    /// One item that moves as a block.
    Item,
    /// Part of the tree: nothing in it is looked at.
    Own,
    /// Read one level deep; each thing in it is an item.
    Open,
}

/// Everything read from disk for one plan.
struct Scan<'a> {
    root: &'a str,
    book: &'a Book,
    /// Files made or changed after this moment are too new to be opened.
    fresh: i64,
    /// Download folders named by browsers, lowercase.
    browser: Vec<String>,
    /// Whether a folder called "Downloads" or the like is opened without being named.
    by_name: bool,
    entries: Vec<Entry>,
    inside: HashMap<usize, Vec<Inner>>,
    inboxes: Vec<String>,
}

impl Scan<'_> {
    /// What to make of a folder found at `rel` below the root; `top` when it lies right in the root.
    fn role(&self, rel: &str, name: &str, top: bool) -> Role {
        let b = self.book;
        if self.browser.contains(&at(self.root, rel).to_lowercase()) {
            return Role::Open;
        }
        if top {
            if let Some(area) = b.area_of_folder(name) {
                // The waiting area is read again every time, so a new rule can still place what
                // waits. A folder of an earlier version that has an area's name is opened too.
                return if area == b.waiting() || b.is_legacy(rel) { Role::Open } else { Role::Own };
            }
            if self.by_name && b.is_inbox_name(name) {
                return Role::Open;
            }
        }
        if b.is_legacy(rel) {
            Role::Open
        } else {
            Role::Item
        }
    }

    /// Reads one folder. `dir` is its path below the root, or a full path for one elsewhere.
    fn read(&mut self, dir: &str, depth: u32, p: &Progress) {
        let here = place(self.root, dir);
        let far = is_full(dir) && !dir.get(..2).is_some_and(|d| self.root.get(..2).is_some_and(|r| r.eq_ignore_ascii_case(d)));
        // Sections of the tree found inside an opened folder are not items: they are the tree.
        let area = (depth == 1).then(|| self.book.area_of_folder(dir)).flatten();
        for i in files::list(&here) {
            if p.cancel.load(Ordering::Relaxed) {
                return;
            }
            let rel = if dir.is_empty() { i.name.clone() } else { format!(r"{dir}\{}", i.name) };
            let hidden = i.is_hidden() || i.is_link();
            if i.is_dir() && !hidden && !i.is_online() && !self.book.is_chat(&i.name) && !is_full(dir) {
                // So are the two folders of the waiting area where copies and installers are set aside.
                let aside = area == Some(self.book.waiting())
                    && [organize::DUPLICATES, organize::INSTALLED].iter().any(|n| fold(n) == fold(&i.name));
                if aside
                    || area.is_some_and(|a| {
                        self.book.product_area() == Some(a) || self.book.areas[a].subs.iter().any(|s| fold(s) == fold(&i.name))
                    })
                {
                    continue;
                }
                match self.role(&rel, &i.name, dir.is_empty()) {
                    Role::Own => continue,
                    Role::Open if depth < 3 => {
                        self.inboxes.push(rel.clone());
                        self.read(&rel, depth + 1, p);
                        continue;
                    }
                    _ => {}
                }
            }
            self.add(dir, i, far, false);
        }
    }

    fn add(&mut self, dir: &str, i: Item, far: bool, placed: bool) {
        let mut e = Entry {
            dir: dir.to_owned(),
            is_dir: i.is_dir(),
            size: i.size,
            created: i.created,
            modified: i.modified,
            accessed: i.accessed,
            // Links are left alone just like hidden items.
            hidden: i.is_hidden() || i.is_link(),
            cloud: i.is_online(),
            far,
            placed,
            ..Default::default()
        };
        let path = at(&place(self.root, dir), &i.name);
        let (_, ext) = split_ext(&i.name);
        let at_rest = i.created.max(i.modified) < self.fresh;
        let open = !e.hidden && !e.cloud;
        // A chat app's folder is its own business: it is not opened, not even to count.
        e.chat = open && e.is_dir && self.book.is_chat(&i.name);
        if open && e.is_dir && !e.chat {
            e.repo = files::exists(&at(&path, ".git"));
            let mut inner = Vec::new();
            let mut bytes = 0u64;
            let mut any = false;
            let read = files::each(&path, |c| {
                any |= !(c.is_hidden() && folder_icon::is_mark(&c.name));
                if !c.is_hidden() && inner.len() < 400 {
                    bytes += if c.is_dir() { 0 } else { c.size };
                    inner.push(Inner { is_dir: c.is_dir(), name: c.name });
                }
            });
            e.empty_dir = read && !any;
            e.size = bytes;
            if !e.repo && !placed {
                self.inside.insert(self.entries.len(), inner);
            }
        } else if open
            && !e.is_dir
            && !placed
            && !far
            && (at_rest || category::is_partial(&ext))
            && !matches!(ext.as_str(), "lnk" | "url" | "tmp")
        {
            // Only what may move is worth opening: its lock, the site it came from, its product name.
            e.locked = files::is_locked(&path);
            (e.host, e.server) = files::origins(&path);
            if ext == "exe" && !e.locked {
                let v = files::version(&path);
                e.installer = is_setup(&v);
                e.product = if v.product.is_empty() { v.description } else { v.product };
            }
        }
        e.name = i.name;
        self.entries.push(e);
    }

    /// Builds already filed, so that a newer one can push the oldest out of the release section.
    fn releases(&mut self) {
        let Some(area) = self.book.product_area() else { return };
        let home = self.book.areas[area].name.clone();
        for product in files::list(&at(self.root, &home)) {
            if !product.is_dir() || product.is_hidden() || product.is_link() {
                continue;
            }
            let rel = format!(r"{home}\{}\{}", product.name, self.book.release);
            for i in files::list(&at(self.root, &rel)) {
                if !i.is_hidden() && !i.is_link() && !i.is_online() {
                    self.add(&rel, i, false, true);
                }
            }
        }
    }

    /// Containers that already have a folder of their own.
    fn homes(&self) -> HashMap<String, String> {
        let mut out = HashMap::new();
        let Some((home, by_month)) = self.book.cont_home() else { return out };
        let mut places = vec![home.clone()];
        if by_month {
            places = files::list(&at(self.root, &home))
                .into_iter()
                .filter(|i| i.is_dir() && !i.is_link())
                .map(|i| format!(r"{home}\{}", i.name))
                .collect();
            places.sort();
        }
        for rel in places {
            for i in files::list(&at(self.root, &rel)) {
                if i.is_dir() && !i.is_link() {
                    if let Some(c) = containers(&i.name).into_iter().next() {
                        out.entry(c).or_insert_with(|| format!(r"{rel}\{}", i.name));
                    }
                }
            }
        }
        out
    }
}

/// Reads one folder and works out what to do with everything lying loose in it, in the download
/// folders it holds and in those browsers save to. `fresh_hours` of 0 takes new files too.
pub fn analyse(root: &str, rules: &Rules, book: Arc<Book>, fresh_hours: u32, p: &Progress) -> Option<Job> {
    let downloads = files::downloads().is_some_and(|d| d.trim_end_matches('\\').eq_ignore_ascii_case(root.trim_end_matches('\\')));
    // Browsers only matter for the folder downloads land in.
    let browser: Vec<String> = if downloads { super::browsers::download_dirs() } else { Vec::new() };
    analyse_with(root, rules, book, fresh_hours, &browser, true, p)
}

/// The same, with the download folders of browsers given rather than looked up.
/// `by_name` also opens folders that are only called "Downloads" or the like.
pub fn analyse_with(
    root: &str,
    rules: &Rules,
    book: Arc<Book>,
    fresh_hours: u32,
    browser: &[String],
    by_name: bool,
    p: &Progress,
) -> Option<Job> {
    if !is_allowed(root) {
        return None;
    }
    // Once per plan, before anything is decided: what programs, shortcuts, tasks and pins lead to.
    analyse_using(root, rules, book, fresh_hours, browser, by_name, p, super::in_use::gather())
}

/// The same, with the paths in use given rather than gathered.
#[allow(clippy::too_many_arguments)]
pub fn analyse_using(
    root: &str,
    rules: &Rules,
    book: Arc<Book>,
    fresh_hours: u32,
    browser: &[String],
    by_name: bool,
    p: &Progress,
    used: super::in_use::Gathered,
) -> Option<Job> {
    if !is_allowed(root) {
        return None;
    }
    let started = Instant::now();
    let root = root.trim_end_matches('\\');
    let low = root.to_lowercase();
    let fresh = now() - fresh_hours as i64 * 3600;
    let mut scan = Scan {
        root,
        book: &book,
        fresh,
        browser: browser.iter().map(|d| d.to_lowercase()).collect(),
        entries: Vec::new(),
        inside: HashMap::new(),
        inboxes: Vec::new(),
        by_name,
    };
    scan.read("", 0, p);
    p.part.store(120, Ordering::Relaxed);
    // A download folder that lies elsewhere, or deeper than one level, is read on its own.
    for d in browser {
        let l = d.to_lowercase();
        let below = l.strip_prefix(&format!(r"{low}\"));
        let seen = scan.inboxes.iter().any(|i| below.is_some_and(|b| b == i.to_lowercase()));
        if l == low || seen || low.starts_with(&format!(r"{l}\")) || !is_allowed(d) || !files::exists(d) {
            continue;
        }
        let dir = below.map_or_else(|| d.clone(), |_| d[root.len() + 1..].to_owned());
        scan.inboxes.push(dir.clone());
        scan.read(&dir, 1, p);
    }
    scan.releases();
    if p.cancel.load(Ordering::Relaxed) {
        return None;
    }
    p.part.store(200, Ordering::Relaxed);
    let homes = scan.homes();
    let Scan { mut entries, inside, inboxes, .. } = scan;
    // An item that is such a path, or holds one, stays: moving it would break what leads there.
    for e in entries.iter_mut() {
        e.app = used.set.holds(&source(root, e));
    }
    let own: Vec<String> = files::list(root)
        .into_iter()
        .filter(|i| i.is_dir() && !i.is_hidden() && !i.is_link() && book.area_of_folder(&i.name).is_some())
        .map(|i| i.name)
        .collect();
    let mut facts = Facts {
        twins: twins(root, &entries, &own, p),
        recent: recent(),
        installed: installed_names(),
        inside,
        homes,
        ..Default::default()
    };
    if p.cancel.load(Ordering::Relaxed) {
        return None;
    }
    let total = entries.len().max(1);
    for i in 0..entries.len() {
        p.part.store((900 + 95 * i / total) as u32, Ordering::Relaxed);
        if p.cancel.load(Ordering::Relaxed) {
            return None;
        }
        let e = &entries[i];
        if !e.is_dir && !e.hidden && !e.cloud && !e.locked && !e.placed && !e.far && !e.app && e.created.max(e.modified) < fresh {
            if let Some(folder) = unpacked(root, &entries, i, &mut facts.packages) {
                facts.extracted.insert(i, folder);
            }
        }
    }
    p.part.store(1000, Ordering::Relaxed);
    let read = started.elapsed().as_millis() as u64;
    let thinking = Instant::now();
    let plan = organize::plan(&entries, &facts, rules, &book, &Options { now: now(), fresh_hours, tz: super::tz_seconds() });
    Some(Job {
        root: root.to_owned(),
        entries,
        plan,
        book,
        inboxes,
        took: (read, thinking.elapsed().as_millis() as u64),
        in_use: (used.ms, used.set.len(), used.sources),
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub moved: usize,
    /// How many of those were folders, each moved as one block.
    pub folders: usize,
    pub trashed: usize,
    pub freed: u64,
    /// Items that were in use, changed meanwhile, or did not fit the Recycle Bin.
    pub skipped: usize,
    /// Why they were skipped, in the user's words, with how many each.
    pub reasons: BTreeMap<&'static str, usize>,
    /// Record to undo, 0 when nothing happened.
    pub id: i64,
    /// Folders that were given their coloured icon.
    pub icons: usize,
    /// Folders of an earlier layout that were left empty and removed.
    pub cleared: usize,
    /// What stopped a strict run before its end.
    pub failed: Option<String>,
}

impl Outcome {
    /// What was left where it is and why, to add to the message for the user. Empty when nothing was.
    pub fn aside(&self) -> String {
        let Some((why, n)) = self.reasons.iter().max_by_key(|(_, n)| **n) else { return String::new() };
        let most = if *n == self.skipped { " vì" } else { ", phần lớn vì" };
        format!(" · {} mục để yên{most} {why}", self.skipped)
    }

    fn skip(&mut self, why: &'static str) {
        self.skipped += 1;
        *self.reasons.entry(why).or_insert(0) += 1;
    }
}

/// How a plan is carried out.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    /// Done by the weekly schedule rather than by hand.
    pub auto: bool,
    /// Nothing goes to the Recycle Bin, not even a folder this run emptied.
    pub keep: bool,
    /// Stop at the first step Windows refuses for a reason other than "in use".
    pub strict: bool,
}

/// Is every folder between the root and this one still a real folder, not a link put in its place?
fn real_folders(root: &str, dir: &str) -> bool {
    let mut path = if is_full(dir) { String::new() } else { root.trim_end_matches('\\').to_owned() };
    for part in dir.split('\\').filter(|s| !s.is_empty()) {
        path = if path.is_empty() { part.to_owned() } else { at(&path, part) };
        // "D:" itself has no entry to ask about.
        if path.len() > 2 && !std::fs::symlink_metadata(long(&path)).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0) {
            return false;
        }
    }
    true
}

/// Is the item still the one the plan was made for?
fn unchanged(root: &str, e: &Entry) -> bool {
    if !real_folders(root, &e.dir) {
        return false;
    }
    match std::fs::symlink_metadata(long(&source(root, e))) {
        // A folder is known by when it was made: another one of the same name is not it.
        Ok(m) if e.is_dir => {
            m.is_dir() && m.file_attributes() & 0x400 == 0 && (super::ticks_to_unix(m.creation_time()) - e.created).abs() <= 2
        }
        Ok(m) => m.is_file() && m.len() == e.size && (super::ticks_to_unix(m.last_write_time()) - e.modified).abs() <= 2,
        Err(_) => false,
    }
}

/// Is what makes this file unnecessary still true at the last moment?
fn still_needless(root: &str, e: &Entry, w: &Why) -> bool {
    let path = source(root, e);
    // Someone may have worked on it while the plan was on screen.
    let edited =
        !e.is_dir && std::fs::metadata(long(&path)).is_ok_and(|m| (super::ticks_to_unix(m.last_write_time()) - e.modified).abs() > 2);
    if edited {
        return false;
    }
    match w {
        Why::Duplicate(other) => super::twins::identical(&path, &place(root, other), e.size),
        Why::Empty if e.is_dir => folder_icon::is_bare(&path),
        _ => true,
    }
}

/// Carries out the decisions given. Items to throw away go to the Recycle Bin first,
/// while the copies that make them unnecessary are still where the plan saw them.
pub fn run(root: &str, entries: &[Entry], todo: &[Decision], auto: bool, book: &Book) -> Outcome {
    run_with(root, entries, todo, Mode { auto, ..Default::default() }, book)
}

pub fn run_with(root: &str, entries: &[Entry], todo: &[Decision], mode: Mode, book: &Book) -> Outcome {
    let gather = || super::in_use::gather().set;
    // Nothing to do needs no reading.
    let gather: &dyn Fn() -> InUse = if todo.iter().any(|d| d.on) { &gather } else { &InUse::new };
    run_watching(root, entries, todo, mode, book, &mut Watch::new(gather, Watch::AGE))
}

/// The same, asking `watch` about every item right before it is touched.
pub fn run_watching(root: &str, entries: &[Entry], todo: &[Decision], mode: Mode, book: &Book, watch: &mut Watch) -> Outcome {
    const USED: &str = Stay::App.label();
    const CHANGED: &str = "đã đổi hoặc biến mất sau khi lập kế hoạch";
    let mut o = Outcome::default();
    if !is_allowed(root) {
        o.skipped = todo.len();
        o.failed = Some("thư mục này không nên sắp xếp".to_owned());
        return o;
    }
    let mut id = now_ms();
    let mut log = loop {
        match Writer::create(&history_dir(), id, root, mode.auto) {
            Ok(w) => break w,
            // Taken by a run that began in the same instant.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => id += 1,
            Err(e) => {
                // Without a record there is no way back, so do nothing.
                o.skipped = todo.len();
                o.failed = Some(format!("không ghi được nhật ký: {e}"));
                return o;
            }
        }
    };

    let mut bin: Vec<(String, u64)> = Vec::new();
    // Folders something left, by move or to the Recycle Bin: old ones among them may be empty now.
    let mut left: Vec<&str> = Vec::new();
    for d in todo {
        if let Action::Trash(w) | Action::Review(w) = &d.action {
            let e = &entries[d.entry];
            if mode.keep {
                o.skip("không xoá gì trong lượt này");
            } else if d.on && watch.holds(&source(root, e)) {
                o.skip(USED);
            } else if d.on && unchanged(root, e) && still_needless(root, e, w) {
                bin.push((source(root, e), e.size));
                left.push(&e.dir);
            } else {
                o.skip(CHANGED);
            }
        }
    }
    let gone = recycle::send(&bin);
    for ((path, size), ok) in bin.into_iter().zip(gone) {
        if ok {
            o.trashed += 1;
            o.freed += size;
            let _ = log.push(Step::Trash(path, size));
        } else {
            o.skip("Thùng rác không nhận");
        }
    }

    let mut ready: HashSet<String> = HashSet::new();
    let mut taken: HashMap<String, HashSet<String>> = HashMap::new();
    let mut filled: Vec<&str> = Vec::new();
    for d in todo.iter().filter(|d| d.on && d.action == Action::Move) {
        let e = &entries[d.entry];
        // A folder is never moved into itself, and nothing crosses to another drive.
        let into_itself = e.is_dir && fold(&format!(r"{}\", d.dest)).starts_with(&fold(&format!(r"{}\", e.path())));
        if d.dest.is_empty() || into_itself {
            o.skip("không có đích hợp lệ");
            continue;
        }
        if e.far {
            o.skip("nằm ở ổ đĩa khác");
            continue;
        }
        if !unchanged(root, e) {
            o.skip(CHANGED);
            continue;
        }
        // The last question before anything is made or moved for this item.
        if watch.holds(&source(root, e)) {
            o.skip(USED);
            continue;
        }
        if !make_dirs(root, &d.dest, &mut ready, &mut log) {
            o.skip("không tạo được thư mục đích");
            if mode.strict {
                o.failed = Some(format!("không tạo được thư mục {}", at(root, &d.dest)));
                break;
            }
            continue;
        }
        let dir = at(root, &d.dest);
        let used =
            taken.entry(d.dest.to_lowercase()).or_insert_with(|| files::list(&dir).into_iter().map(|i| i.name.to_lowercase()).collect());
        let name = organize::free_name(&e.name, |n| used.contains(&n.to_lowercase()));
        let (from, to) = (source(root, e), at(&dir, &name));
        // Renaming never overwrites and never merges: a name that is taken makes it fail. It
        // only rewrites the folder's own entry, so other hard links to the file are untouched.
        match files::rename(&from, &to) {
            Ok(()) => {
                used.insert(name.to_lowercase());
                if log.push(Step::Move(from.clone(), to.clone())).is_err() {
                    // Never leave a move that cannot be undone.
                    let _ = files::rename(&to, &from);
                    o.skip("không ghi được nhật ký");
                    if mode.strict {
                        o.failed = Some("không ghi tiếp được nhật ký".to_owned());
                        break;
                    }
                } else {
                    o.moved += 1;
                    o.folders += e.is_dir as usize;
                    filled.push(&d.dest);
                    left.push(&e.dir);
                }
            }
            Err(err) => {
                use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};
                // Open in another program: expected now and then, and no reason to stop.
                if err.code() == ERROR_SHARING_VIOLATION.to_hresult() || err.code() == ERROR_ACCESS_DENIED.to_hresult() {
                    o.skip("đang được app khác dùng");
                } else {
                    o.skip("Windows từ chối chuyển");
                    if mode.strict {
                        o.failed = Some(format!("không chuyển được {from}: {}", err.message()));
                        break;
                    }
                }
            }
        }
    }
    o.icons = colour(root, &filled, book, &mut log);
    o.cleared = clear_old(root, &left, book, mode.keep, &mut log);
    o.id = id;
    if o.moved + o.trashed == 0 {
        for s in log.record.steps.iter().rev() {
            match s {
                Step::Icon(d) => {
                    folder_icon::clear(d);
                }
                Step::Dir(d) => {
                    let _ = std::fs::remove_dir(long(d));
                }
                _ => {}
            }
        }
        drop(log);
        journal::forget(&history_dir(), id);
        (o.id, o.icons) = (0, 0);
    }
    o
}

/// Gives every folder of the tree that just received something its area's colour: the area's
/// own folder with its picture, the folders below it plain.
fn colour(root: &str, filled: &[&str], book: &Book, log: &mut Writer) -> usize {
    let mut dirs: BTreeMap<String, (usize, bool)> = BTreeMap::new();
    for dest in filled {
        let mut rel = String::new();
        let mut area = None;
        for (depth, part) in dest.split('\\').filter(|s| !s.is_empty()).enumerate() {
            rel = if depth == 0 { part.to_owned() } else { format!(r"{rel}\{part}") };
            if depth == 0 {
                area = book.area_of_folder(part);
            }
            let Some(a) = area else { break };
            dirs.entry(rel.clone()).or_insert((a, depth == 0));
        }
    }
    let mut made: HashMap<(usize, bool), Vec<u8>> = HashMap::new();
    let mut n = 0;
    for (rel, (area, top)) in dirs {
        let dir = at(root, &rel);
        // A folder that has a look already, ours or the user's own, keeps it.
        if files::exists(&at(&dir, "desktop.ini")) {
            continue;
        }
        let a = &book.areas[area];
        let ico = made.entry((area, top)).or_insert_with(|| picture::ico(a.color, a.dark, if top { &a.glyph } else { "" }));
        // The step is written down first: an icon without a record could not be taken back.
        if log.push(Step::Icon(dir.clone())).is_ok() && folder_icon::set(&dir, ico) {
            n += 1;
        }
    }
    n
}

/// Folders of an earlier layout that this run emptied are removed, deepest first: to the
/// Recycle Bin, or, when nothing may go there, only if they hold nothing at all.
fn clear_old(root: &str, left: &[&str], book: &Book, keep: bool, log: &mut Writer) -> usize {
    let mut old: Vec<String> = Vec::new();
    for dir in left.iter().filter(|d| !is_full(d)) {
        let mut rel = String::new();
        for part in dir.split('\\').filter(|s| !s.is_empty()) {
            rel = if rel.is_empty() { part.to_owned() } else { format!(r"{rel}\{part}") };
            // A folder that carries an area's name is part of the tree now.
            let in_tree = !rel.contains('\\') && book.area_of_folder(part).is_some();
            if book.is_legacy(&rel) && !in_tree && !old.contains(&rel) {
                old.push(rel.clone());
            }
        }
    }
    old.sort_by_key(|r| std::cmp::Reverse(r.matches('\\').count()));
    let mut n = 0;
    for rel in old {
        let dir = at(root, &rel);
        if keep {
            // The step is written first, so the folder can be made again; a folder that still
            // holds anything, even a desktop.ini, is not removed.
            let mut none = true;
            if files::each(&dir, |_| none = false)
                && none
                && log.push(Step::Gone(dir.clone())).is_ok()
                && std::fs::remove_dir(long(&dir)).is_ok()
            {
                n += 1;
            }
        } else if folder_icon::is_bare(&dir) && recycle::send(&[(dir.clone(), 0)]) == [true] {
            let _ = log.push(Step::Trash(dir, 0));
            n += 1;
        }
    }
    n
}

fn make_dirs(root: &str, dest: &str, ready: &mut HashSet<String>, log: &mut Writer) -> bool {
    let mut path = root.trim_end_matches('\\').to_owned();
    for part in dest.split('\\').filter(|s| !s.is_empty()) {
        if part == ".." || part == "." || part.contains([':', '/']) {
            return false;
        }
        path = at(&path, part);
        if ready.contains(&path) {
            continue;
        }
        match std::fs::symlink_metadata(long(&path)) {
            Ok(m) if m.is_dir() && m.file_attributes() & 0x400 == 0 => {}
            Ok(_) => return false, // a file or a link is in the way
            Err(_) => {
                if std::fs::create_dir(long(&path)).is_err() {
                    return false;
                }
                let _ = log.push(Step::Dir(path.clone()));
            }
        }
        ready.insert(path.clone());
    }
    true
}

/// Takes back a run. Returns (restored, could not restore).
pub fn undo(id: i64) -> (usize, usize) {
    let Some(mut r) = history().into_iter().find(|r| r.id == id) else { return (0, 0) };
    let (mut good, mut left) = (0, Vec::new());
    let mut bin: Vec<Step> = Vec::new();
    let mut folders: Vec<Step> = Vec::new();
    // What went to the Recycle Bin after a move comes back before that move is taken back, so
    // an emptied folder is itself again when its files return.
    let restore = |bin: &mut Vec<Step>, good: &mut usize, left: &mut Vec<Step>| {
        let paths: Vec<String> = bin.iter().filter_map(|s| if let Step::Trash(p, _) = s { Some(p.clone()) } else { None }).collect();
        for (ok, s) in recycle::restore(&paths).into_iter().zip(bin.drain(..)) {
            if ok {
                *good += 1;
            } else {
                left.push(s);
            }
        }
    };
    for s in r.steps.drain(..).rev() {
        match &s {
            Step::Move(from, to) => {
                restore(&mut bin, &mut good, &mut left);
                // Something new may sit at the old place: come back beside it.
                let (dir, name) = from.rsplit_once('\\').unwrap_or(("", from));
                let free = organize::free_name(name, |n| files::exists(&at(dir, n)));
                let _ = std::fs::create_dir_all(long(dir));
                if files::rename(to, &at(dir, &free)).is_ok() {
                    good += 1;
                } else if files::exists(to) {
                    left.push(s);
                } else {
                    // The user moved or removed it since; nothing left to take back.
                }
            }
            Step::Trash(..) => bin.push(s),
            // An emptied folder that was removed is there again before anything returns to it.
            Step::Gone(d) => {
                let _ = std::fs::create_dir_all(long(d));
            }
            Step::Dir(_) | Step::Icon(_) => folders.push(s),
        }
    }
    restore(&mut bin, &mut good, &mut left);
    // In the order they are met here, an icon goes before the folder it was put on.
    for s in folders {
        match s {
            Step::Icon(d) => {
                folder_icon::clear(&d);
            }
            Step::Dir(d) => {
                // Only empty folders go; anything the user added stays. An icon a later run put
                // on the folder is not something in it.
                if folder_icon::is_bare(&d) {
                    folder_icon::clear(&d);
                }
                let _ = std::fs::remove_dir(long(&d));
            }
            _ => {}
        }
    }
    let failed = left.len();
    left.reverse();
    r.steps = left;
    let _ = journal::rewrite(&history_dir(), &r);
    (good, failed)
}

/// Loose items in a folder that have been lying there for more than a day.
pub fn mess(root: &str) -> usize {
    let cut = now() - 86_400;
    let mut n = 0;
    files::each(root, |i| {
        let (_, ext) = split_ext(&i.name);
        if !i.is_dir() && !i.is_hidden() && i.created.max(i.modified) < cut && !matches!(ext.as_str(), "lnk" | "url") {
            n += 1;
        }
    });
    n
}

/// How the paths in use were gathered, for the reports: the count, each source with its time and
/// its number of entries, and the sources that could not be read.
fn in_use_note(job: &Job) -> serde_json::Value {
    use serde_json::json;
    let sources: serde_json::Map<String, serde_json::Value> =
        job.in_use.2.iter().map(|(name, ms, n)| ((*name).to_owned(), json!({ "ms": ms, "so": n }))).collect();
    let skipped: Vec<&str> = job.in_use.2.iter().filter(|s| s.2.is_none()).map(|s| s.0).collect();
    let kept = job.plan.decisions.iter().filter(|d| d.action == Action::Stay(Stay::App)).count();
    json!({ "so_duong_dan": job.in_use.1, "so_muc_de_yen": kept, "nguon": sources, "nguon_bo_qua": skipped })
}

/// What a plan would do, as a table that can be read without the app: every item with where it
/// lies, where it would go and why, and the totals by area. Nothing is moved to make it.
pub fn report(job: &Job, all: bool) -> serde_json::Value {
    use serde_json::json;
    let book = &job.book;
    let root = job.root.trim_end_matches('\\');
    let mut items = Vec::new();
    let mut areas: BTreeMap<usize, (usize, u64, BTreeMap<String, usize>)> = BTreeMap::new();
    let mut stays: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut drops: BTreeMap<&'static str, usize> = BTreeMap::new();
    let (mut moves, mut blocks, mut waiting, mut older, mut review, mut twins) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut products: HashSet<&str> = HashSet::new();
    for d in &job.plan.decisions {
        let e = &job.entries[d.entry];
        let area = d.area.map(|a| book.areas[a].name.as_str()).unwrap_or("");
        let section = d.dest.split_once('\\').map_or("", |x| x.1);
        let (kind, note) = match &d.action {
            Action::Move => {
                moves += 1;
                blocks += e.is_dir as usize;
                waiting += (d.area == Some(book.waiting())) as usize;
                if d.reason == organize::Reason::Version {
                    older += 1;
                    products.insert(d.dest.as_str());
                }
                if let Some(a) = d.area {
                    let t = areas.entry(a).or_default();
                    t.0 += 1;
                    t.1 += e.size;
                    *t.2.entry(section.split('\\').next().unwrap_or("").to_owned()).or_insert(0) += 1;
                }
                ("xếp", d.why.clone())
            }
            Action::Trash(w) => {
                *drops.entry(w.label()).or_insert(0) += 1;
                twins += matches!(w, Why::Duplicate(_)) as usize;
                ("nên bỏ", format!("{}: {}", w.label(), w.detail()))
            }
            Action::Review(w) => {
                review += 1;
                ("xem lại", format!("{}: {}", w.label(), w.detail()))
            }
            Action::Stay(s) => {
                *stays.entry(s.label()).or_insert(0) += 1;
                waiting += (*s == Stay::Waiting) as usize;
                ("để yên", s.label().to_owned())
            }
        };
        items.push(json!({
            "nguon": job.path(e),
            "dich": if d.dest.is_empty() { String::new() } else { at(root, &d.dest) },
            "viec": kind,
            "mang": area,
            "hang_muc": section,
            "do_chac": d.sure,
            "vi_sao": note.trim_end_matches(": "),
            "la_thu_muc": e.is_dir,
            "co": e.size,
        }));
    }
    let total = job.plan.decisions.len();
    let by_area: Vec<_> = areas
        .iter()
        .map(|(a, (n, bytes, sections))| json!({ "mang": book.areas[*a].name, "so_muc": n, "co": bytes, "hang_muc": sections }))
        .collect();
    json!({
        "phien_ban": env!("CARGO_PKG_VERSION"),
        "goc": root,
        "hop_den": job.inboxes.iter().map(|d| place(root, d)).collect::<Vec<_>>(),
        "tinh_ca_tep_moi": all,
        "ghi_chu_bo_luat": book.note,
        "thoi_gian_ms": { "doc_dia": job.took.0, "lap_ke_hoach": job.took.1, "gom_dang_dung": job.in_use.0 },
        "dang_dung": in_use_note(job),
        "tong": {
            "so_muc": total,
            "xep": moves,
            "thu_muc_chuyen_ca_khoi": blocks,
            "cho_xep": waiting,
            "phan_tram_cho_xep": (waiting * 1000).checked_div(total).unwrap_or(0) as f64 / 10.0,
            "ban_cu_gom_rieng": older,
            "nhom_phien_ban": products.len(),
            "nen_bo": drops.values().sum::<usize>(),
            "ban_trung": twins,
            "xem_lai": review,
            "de_yen": stays.values().sum::<usize>(),
        },
        "theo_mang": by_area,
        "nen_bo_vi": drops,
        "de_yen_vi": stays,
        "muc": items,
    })
}

/// What the commands without a window were asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    /// Folder to work on instead of Downloads. With it, browsers are not asked where they save,
    /// and only the folders named in `inboxes` are opened as download folders.
    pub root: Option<String>,
    pub inboxes: Vec<String>,
    /// Take files too new for the usual waiting time as well.
    pub all: bool,
    pub report: Option<String>,
}

impl Ask {
    /// Reads `--sort-root <dir>`, `--inbox <dir>` (any number), `--all` and `--report <file>`.
    pub fn parse(args: &[String]) -> Ask {
        let after = |flag: &str| -> Vec<String> {
            args.iter()
                .enumerate()
                .filter(|(_, a)| *a == flag)
                .filter_map(|(i, _)| args.get(i + 1))
                .filter(|v| !v.starts_with("--"))
                .cloned()
                .collect()
        };
        Ask {
            root: after("--sort-root").pop(),
            inboxes: after("--inbox"),
            all: args.iter().any(|a| a == "--all"),
            report: after("--report").pop(),
        }
    }

    fn job(&self, fresh_hours: u32) -> Result<Job, String> {
        let book = Arc::new(load_book());
        let hours = if self.all { 0 } else { fresh_hours };
        let p = Progress::default();
        let job = match &self.root {
            Some(root) => analyse_with(root, &peek_rules(), book, hours, &self.inboxes, false, &p),
            None => analyse(&files::downloads().ok_or("Không tìm thấy thư mục Downloads")?, &peek_rules(), book, hours, &p),
        };
        job.ok_or_else(|| "Thư mục này không nên sắp xếp".to_owned())
    }
}

fn write_out(path: &str, v: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(long(path), text).map_err(|e| format!("Không ghi được {path}: {e}"))
}

/// Analyses a folder as the app would and writes the plan to a file. Nothing on disk changes
/// besides that file.
pub fn dry_run(out: &str, ask: &Ask, fresh_hours: u32) -> Result<(), String> {
    write_out(out, &report(&ask.job(fresh_hours)?, ask.all))
}

/// Does what the "Xếp" button does, without a window and without throwing anything away: what
/// the plan would drop is set aside or left alone. Stops at the first real failure; what was
/// done until then is in the record and can be undone. Returns the summary and whether all went well.
pub fn apply(ask: &Ask, fresh_hours: u32) -> (serde_json::Value, bool) {
    use serde_json::json;
    let started = Instant::now();
    let mut job = match ask.job(fresh_hours) {
        Ok(j) => j,
        Err(e) => return (json!({ "lenh": "sort-apply", "loi": e }), false),
    };
    organize::keep_everything(&mut job.plan, &job.book);
    let waiting = &job.book.areas[job.book.waiting()].name;
    let into =
        |folder: &str| job.plan.decisions.iter().filter(|d| d.action == Action::Move && d.dest == format!(r"{waiting}\{folder}")).count();
    let (dupes, installers) = (into(organize::DUPLICATES), into(organize::INSTALLED));
    let mut stays: BTreeMap<&'static str, usize> = BTreeMap::new();
    for d in &job.plan.decisions {
        if let Action::Stay(s) = d.action {
            *stays.entry(s.label()).or_insert(0) += 1;
        }
    }
    let todo: Vec<Decision> = job.plan.decisions.iter().filter(|d| d.on && d.action == Action::Move).cloned().collect();
    let moving = Instant::now();
    let o = run_with(&job.root, &job.entries, &todo, Mode { auto: false, keep: true, strict: true }, &job.book);
    let ok = o.failed.is_none();
    let v = json!({
        "lenh": "sort-apply",
        "phien_ban": env!("CARGO_PKG_VERSION"),
        "goc": job.root,
        "hop_den": job.inboxes.iter().map(|d| place(&job.root, d)).collect::<Vec<_>>(),
        "tinh_ca_tep_moi": ask.all,
        "ma_nhat_ki": o.id,
        "ke_hoach": { "so_muc": job.plan.decisions.len(), "se_chuyen": todo.len(), "ban_trung_de_rieng": dupes, "bo_cai_da_cai_de_rieng": installers },
        "da_chuyen": { "tong": o.moved, "tep": o.moved - o.folders, "thu_muc": o.folders },
        "vao_thung_rac": o.trashed,
        "bo_qua": o.skipped,
        "bo_qua_vi": o.reasons,
        "de_yen_vi": stays,
        "thu_muc_duoc_dat_icon": o.icons,
        "thu_muc_cu_rong_da_go": o.cleared,
        "loi": o.failed,
        "thoi_gian_ms": { "doc_dia": job.took.0, "lap_ke_hoach": job.took.1, "gom_dang_dung": job.in_use.0, "chuyen": moving.elapsed().as_millis() as u64, "tong": started.elapsed().as_millis() as u64 },
        "dang_dung": in_use_note(&job),
    });
    (v, ok)
}

/// Takes a whole run back, by its record number or the newest one for "last". Returns the
/// summary and whether everything returned.
pub fn undo_run(which: &str) -> (serde_json::Value, bool) {
    use serde_json::json;
    let started = Instant::now();
    let records = history();
    let id = if which.eq_ignore_ascii_case("last") {
        records.first().map(|r| r.id)
    } else {
        which.parse().ok().filter(|id| records.iter().any(|r| r.id == *id))
    };
    let Some(id) = id else {
        return (json!({ "lenh": "sort-undo", "loi": format!("không có lượt xếp nào mang mã {which}") }), false);
    };
    let root = records.iter().find(|r| r.id == id).map(|r| r.root.clone()).unwrap_or_default();
    let (back, stuck) = undo(id);
    // What could not return is still in the record, each with where it is now.
    let left: Vec<serde_json::Value> = history()
        .into_iter()
        .find(|r| r.id == id)
        .map(|r| r.steps)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| match s {
            Step::Move(from, to) => Some(json!({ "dang_o": to, "cho_cu": from, "vi": if files::exists(&from) { "chỗ cũ đã có mục khác trùng tên và không đổi tên được" } else { "Windows từ chối chuyển về (đang dùng?)" } })),
            Step::Trash(path, _) => Some(json!({ "cho_cu": path, "vi": "không còn trong Thùng rác" })),
            _ => None,
        })
        .collect();
    let v = json!({
        "lenh": "sort-undo",
        "ma_nhat_ki": id,
        "goc": root,
        "da_tra_ve_cho_cu": back,
        "khong_tra_duoc": stuck,
        "con_lai": left,
        "thoi_gian_ms": started.elapsed().as_millis() as u64,
    });
    (v, stuck == 0)
}

/// Runs one of the commands that need no window. None when the arguments ask for none of them;
/// else the exit code: 0 when all went well, 1 when a step failed, 2 for a missing argument.
pub fn command(args: &[String], fresh_hours: u32) -> Option<i32> {
    use std::io::Write;
    let at = |flag: &str| args.iter().position(|a| a == flag);
    let value = |i: usize| args.get(i + 1).filter(|v| !v.starts_with("--"));
    let ask = Ask::parse(args);
    if let Some(i) = at("--sort-plan") {
        let Some(out) = value(i) else { return Some(2) };
        return Some(dry_run(out, &ask, fresh_hours).is_err() as i32);
    }
    let (summary, ok) = if at("--sort-apply").is_some() {
        apply(&ask, fresh_hours)
    } else {
        let Some(which) = value(at("--sort-undo")?) else { return Some(2) };
        undo_run(which)
    };
    let written = ask.report.as_deref().is_none_or(|path| write_out(path, &summary).is_ok());
    // There may be nobody listening: a program without a console has nowhere to print.
    let _ = writeln!(std::io::stdout(), "{}", serde_json::to_string_pretty(&summary).unwrap_or_default());
    Some(!(ok && written) as i32)
}
