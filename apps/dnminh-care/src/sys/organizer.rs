//! Looks through a messy folder, carries out the approved plan, and can take it back.

use super::files::{self, Item};
use super::reg::{Key, HKCU, HKLM};
use super::twins::hash;
use super::{data_dir, long, now, now_ms, recycle};
use crate::core::category;
use crate::core::journal::{self, Record, Step, Writer};
use crate::core::organize::{self, Action, Decision, Entry, Facts, Options, Plan, Rules, Twins, Why};
use crate::core::text::{fold, split_ext};
use crate::core::{pack, rar, store, zip};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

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
}

fn at(root: &str, name: &str) -> String {
    format!(r"{}\{name}", root.trim_end_matches('\\'))
}

fn rules_path() -> PathBuf {
    data_dir().join("rules.json")
}
pub fn load_rules() -> Rules {
    store::load_json(&rules_path())
}
pub fn save_rules(r: &Rules) {
    let _ = store::save_json(&rules_path(), r);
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

/// Files inside folders this app has sorted before, as paths relative to the root.
fn sorted_files(root: &str, dirs: &[&str], out: &mut Vec<(String, u64)>) {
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
        if depth < 3 {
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
fn twins(root: &str, entries: &[Entry], p: &Progress) -> Vec<Twins> {
    let own: Vec<&str> =
        entries.iter().filter(|e| e.is_dir && !e.hidden && !e.cloud && category::is_own_folder(&e.name)).map(|e| e.name.as_str()).collect();
    let mut sorted = Vec::new();
    sorted_files(root, &own, &mut sorted);

    enum Who {
        Here(usize),
        There(String),
    }
    let mut by_size: HashMap<u64, Vec<Who>> = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        let (_, ext) = split_ext(&e.name);
        if !e.is_dir && !e.hidden && !e.cloud && !e.locked && e.size > 0 && !category::is_partial(&ext) {
            by_size.entry(e.size).or_default().push(Who::Here(i));
        }
    }
    for (rel, size) in sorted {
        if let Some(v) = by_size.get_mut(&size) {
            v.push(Who::There(rel));
        }
    }
    let path = |w: &Who| match w {
        Who::Here(i) => at(root, &entries[*i].name),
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

/// Has this archive already been unpacked next to itself?
fn extracted(root: &str, entries: &[Entry], i: usize, packages: &mut HashMap<usize, &'static str>) -> Option<(String, bool)> {
    let e = &entries[i];
    let (stem, ext) = split_ext(&e.name);
    let folder = |name: &str| {
        let key = fold(name);
        entries.iter().find(|x| x.is_dir && !x.empty_dir && fold(&x.name) == key).map(|x| x.name.clone())
    };
    match ext.as_str() {
        "zip" => {
            let mut f = File::open(long(&at(root, &e.name))).ok()?;
            let list = zip::list(&mut f).ok().filter(|l| !l.is_empty() && l.len() <= 50_000)?;
            if let Some(folder) = pack::contents(list.iter().map(|x| x.path.as_str())) {
                packages.insert(i, folder);
            }
            // Untrusted member names must never become absolute or parent paths.
            if list.iter().any(|x| x.path.contains(':') || x.path.split('/').any(|p| p.is_empty() || matches!(p, "." | ".."))) {
                return None;
            }
            let mut tries: Vec<String> = folder(stem).into_iter().collect();
            let (clean, _) = organize::strip_copy_mark(stem);
            tries.extend(folder(clean));
            if let Some(top) = list[0].path.split_once('/').map(|x| x.0) {
                if list.iter().all(|x| x.path.starts_with(&format!("{top}/"))) {
                    tries.extend(folder(top));
                }
            }
            tries.dedup();
            for t in tries {
                let base = at(root, &t);
                if zip::coverage(&list, &t, |rel| size_of(&at(&base, &rel.replace('/', r"\")))) >= 0.95 {
                    return Some((t, true));
                }
            }
            // A handful of loose files unpacked right here.
            let loose = list.len() <= 5 && list.iter().all(|x| !x.path.contains('/') && size_of(&at(root, &x.path)) == Some(x.size));
            loose.then(|| (list[0].path.clone(), true))
        }
        "rar" | "7z" | "tar" | "tgz" | "gz" | "bz2" | "xz" => {
            if ext == "rar" {
                let f = File::open(long(&at(root, &e.name))).ok()?;
                if let Some(names) = rar::names(std::io::BufReader::new(f)) {
                    if let Some(folder) = pack::contents(names.iter().map(String::as_str)) {
                        packages.insert(i, folder);
                    }
                }
            }
            // Contents cannot be compared cheaply, so this is only ever a suggestion.
            let name = stem.strip_suffix(".tar").unwrap_or(stem);
            let name = name.strip_suffix(".part1").or_else(|| name.strip_suffix(".part01")).unwrap_or(name);
            folder(name).map(|f| (f, false))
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

/// Reads one folder and works out what to do with everything lying loose in it.
pub fn analyse(root: &str, rules: &Rules, fresh_hours: u32, p: &Progress) -> Option<Job> {
    if !is_allowed(root) {
        return None;
    }
    let items = files::list(root);
    let total = items.len().max(1);
    let mut entries = Vec::with_capacity(items.len());
    for (k, i) in items.into_iter().enumerate() {
        if p.cancel.load(Ordering::Relaxed) {
            return None;
        }
        p.part.store((k * 200 / total) as u32, Ordering::Relaxed);
        let path = at(root, &i.name);
        let (_, ext) = split_ext(&i.name);
        let (dir, cloud) = (i.is_dir(), i.is_online());
        let mut e = Entry {
            is_dir: dir,
            size: i.size,
            created: i.created,
            modified: i.modified,
            accessed: i.accessed,
            // Links are left alone just like hidden items.
            hidden: i.is_hidden() || i.is_link(),
            cloud,
            ..Default::default()
        };
        if !e.hidden && !cloud {
            if dir {
                let mut any = false;
                e.empty_dir = files::each(&path, |_| any = true) && !any;
            } else {
                e.locked = files::is_locked(&path);
                e.host = files::origin(&path);
                if ext == "exe" && !e.locked {
                    let v = files::version(&path);
                    e.installer = is_setup(&v);
                    e.product = if v.product.is_empty() { v.description } else { v.product };
                }
            }
        }
        e.name = i.name;
        entries.push(e);
    }
    let mut facts = Facts { twins: twins(root, &entries, p), recent: recent(), installed: installed_names(), ..Default::default() };
    if p.cancel.load(Ordering::Relaxed) {
        return None;
    }
    for i in 0..entries.len() {
        p.part.store((900 + 95 * i / total) as u32, Ordering::Relaxed);
        if p.cancel.load(Ordering::Relaxed) {
            return None;
        }
        if !entries[i].is_dir && !entries[i].hidden && !entries[i].cloud && !entries[i].locked {
            if let Some(x) = extracted(root, &entries, i, &mut facts.packages) {
                facts.extracted.insert(i, x);
            }
        }
    }
    p.part.store(1000, Ordering::Relaxed);
    let plan = organize::plan(&entries, &facts, rules, &Options { now: now(), fresh_hours });
    Some(Job { root: root.to_owned(), entries, plan })
}

/// Manual preview can reclaim bundles already sorted by extension in Downloads.
/// Only one level of download inboxes is inspected. Never add a deletion here.
pub fn include_inboxes(job: &mut Job, rules: &Rules, fresh_hours: u32, p: &Progress) {
    let mut incoming = vec![];
    let mut facts = Facts::default();
    let mut sources = vec![];
    for dir in job.entries.iter().filter(|d| d.is_dir && !d.hidden && !d.cloud) {
        let key = fold(&dir.name);
        if !matches!(key.as_str(), "file nen" | "compressed" | "downloads" | "download" | "archives")
            && !key.ends_with(" download")
            && !key.ends_with(" downloads")
        {
            continue;
        }
        let base = at(&job.root, &dir.name);
        if !is_allowed(&base) {
            continue;
        }
        for i in files::list(&base) {
            if p.cancel.load(Ordering::Relaxed) {
                return;
            }
            if i.is_dir() || i.is_link() || i.is_hidden() || i.is_online() || i.size == 0 {
                continue;
            }
            let (_, ext) = split_ext(&i.name);
            if !matches!(ext.as_str(), "zip" | "rar" | "7z" | "md" | "txt" | "json") {
                continue;
            }
            let path = at(&base, &i.name);
            if files::is_locked(&path) {
                continue;
            }
            let k = incoming.len();
            incoming.push(Entry {
                name: i.name,
                size: i.size,
                created: i.created,
                modified: i.modified,
                accessed: i.accessed,
                ..Default::default()
            });
            sources.push(&dir.name);
            if matches!(ext.as_str(), "zip" | "rar") {
                // These already-filed archives are only candidates for moving.
                let Ok(file) = File::open(long(&path)) else { continue };
                let topic = if ext == "zip" {
                    zip::list(&mut std::io::BufReader::new(file))
                        .ok()
                        .and_then(|names| pack::contents(names.iter().map(|x| x.path.as_str())))
                } else {
                    rar::names(std::io::BufReader::new(file)).and_then(|names| pack::contents(names.iter().map(String::as_str)))
                };
                if let Some(topic) = topic {
                    facts.packages.insert(k, topic);
                }
            }
        }
    }
    let plan = organize::plan(&incoming, &facts, rules, &Options { now: now(), fresh_hours });
    let mut add = Vec::new();
    for mut d in plan.decisions {
        if d.action != Action::Move || !matches!(d.reason, organize::Reason::Contents | organize::Reason::Topic | organize::Reason::Learned)
        {
            continue;
        }
        let mut e = incoming[d.entry].clone();
        if d.dest.eq_ignore_ascii_case(sources[d.entry]) {
            continue;
        }
        e.name = at(sources[d.entry], &e.name);
        d.entry = job.entries.len() + add.len();
        add.push(e);
        job.plan.decisions.push(d);
    }
    job.entries.extend(add);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub moved: usize,
    pub trashed: usize,
    pub freed: u64,
    /// Items that were in use, changed meanwhile, or did not fit the Recycle Bin.
    pub skipped: usize,
    /// Record to undo, 0 when nothing happened.
    pub id: i64,
}

fn unchanged(root: &str, e: &Entry) -> bool {
    if let Some((sub, _)) = e.name.split_once('\\') {
        if !std::fs::symlink_metadata(long(&at(root, sub))).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0) {
            return false;
        }
    }
    match std::fs::symlink_metadata(long(&at(root, &e.name))) {
        Ok(m) if e.is_dir => m.is_dir(),
        Ok(m) => m.is_file() && m.len() == e.size && (super::ticks_to_unix(m.last_write_time()) - e.modified).abs() <= 2,
        Err(_) => false,
    }
}

/// Is what makes this file unnecessary still true at the last moment?
fn still_needless(root: &str, e: &Entry, w: &Why) -> bool {
    // Someone may have worked on it while the plan was on screen.
    let edited = !e.is_dir
        && std::fs::metadata(long(&at(root, &e.name))).is_ok_and(|m| (super::ticks_to_unix(m.last_write_time()) - e.modified).abs() > 2);
    if edited {
        return false;
    }
    match w {
        Why::Duplicate(other) => super::twins::identical(&at(root, &e.name), &at(root, other), e.size),
        Why::Extracted(to) => files::exists(&at(root, to)),
        Why::Empty if e.is_dir => {
            let mut any = false;
            files::each(&at(root, &e.name), |_| any = true) && !any
        }
        _ => true,
    }
}

/// Carries out the decisions given. Items to throw away go to the Recycle Bin first,
/// while the copies that make them unnecessary are still where the plan saw them.
pub fn run(root: &str, entries: &[Entry], todo: &[Decision], auto: bool) -> Outcome {
    let mut o = Outcome::default();
    if !is_allowed(root) {
        o.skipped = todo.len();
        return o;
    }
    let mut id = now_ms();
    while history_dir().join(format!("{id}.log")).exists() {
        id += 1;
    }
    let Ok(mut log) = Writer::create(&history_dir(), id, root, auto) else {
        // Without a record there is no way back, so do nothing.
        o.skipped = todo.len();
        return o;
    };

    let mut bin: Vec<(String, u64)> = Vec::new();
    for d in todo {
        if let Action::Trash(w) | Action::Review(w) = &d.action {
            let e = &entries[d.entry];
            if d.on && unchanged(root, e) && still_needless(root, e, w) {
                bin.push((at(root, &e.name), e.size));
            } else {
                o.skipped += 1;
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
            o.skipped += 1;
        }
    }

    let mut ready: HashSet<String> = HashSet::new();
    let mut taken: HashMap<String, HashSet<String>> = HashMap::new();
    for d in todo.iter().filter(|d| d.on && d.action == Action::Move) {
        let e = &entries[d.entry];
        if d.dest.is_empty() || !unchanged(root, e) || !make_dirs(root, &d.dest, &mut ready, &mut log) {
            o.skipped += 1;
            continue;
        }
        let dir = at(root, &d.dest);
        let used =
            taken.entry(d.dest.to_lowercase()).or_insert_with(|| files::list(&dir).into_iter().map(|i| i.name.to_lowercase()).collect());
        let leaf = e.name.rsplit('\\').next().unwrap_or(&e.name);
        let name = organize::free_name(leaf, |n| used.contains(&n.to_lowercase()));
        let (from, to) = (at(root, &e.name), at(&dir, &name));
        match files::rename(&from, &to) {
            Ok(()) => {
                used.insert(name.to_lowercase());
                o.moved += 1;
                if log.push(Step::Move(from.clone(), to.clone())).is_err() {
                    // Never leave a move that cannot be undone.
                    let _ = files::rename(&to, &from);
                    o.moved -= 1;
                    o.skipped += 1;
                }
            }
            Err(_) => o.skipped += 1,
        }
    }
    o.id = id;
    if o.moved + o.trashed == 0 {
        for s in log.record.steps.iter().rev() {
            if let Step::Dir(d) = s {
                let _ = std::fs::remove_dir(long(d));
            }
        }
        drop(log);
        journal::forget(&history_dir(), id);
        o.id = 0;
    }
    o
}

fn make_dirs(root: &str, dest: &str, ready: &mut HashSet<String>, log: &mut Writer) -> bool {
    let mut path = root.trim_end_matches('\\').to_owned();
    for part in dest.split('\\').filter(|s| !s.is_empty()) {
        if part == ".." || part == "." {
            return false;
        }
        path = at(&path, part);
        if ready.contains(&path) {
            continue;
        }
        match std::fs::symlink_metadata(long(&path)) {
            Ok(m) if m.is_dir() => {}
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
    let mut bin = Vec::new();
    let mut dirs = Vec::new();
    for s in r.steps.drain(..).rev() {
        match &s {
            Step::Move(from, to) => {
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
            Step::Dir(d) => dirs.push(d.clone()),
        }
    }
    let paths: Vec<String> = bin.iter().filter_map(|s| if let Step::Trash(p, _) = s { Some(p.clone()) } else { None }).collect();
    for (ok, s) in recycle::restore(&paths).into_iter().zip(bin) {
        if ok {
            good += 1;
        } else {
            left.push(s);
        }
    }
    for d in dirs {
        // Only empty folders go; anything the user added stays.
        let _ = std::fs::remove_dir(long(&d));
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
