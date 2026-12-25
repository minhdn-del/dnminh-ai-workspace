//! Work that takes longer than a frame. Each job runs on its own thread and mails the result.

use super::mail::{Mail, Msg, Notice, Power};
use super::{state, Disk, Page};
use crate::core::areas::Book;
use crate::core::dock::{Outcome, Queue, Setting};
use crate::core::fmt;
use crate::core::growth::Growth;
use crate::core::growth::Period;
use crate::core::organize::{Action, Decision, Entry};
use crate::core::settings::Settings;
use crate::core::watch::{self, Met};
use crate::core::{personal, places, store};
use crate::sys::sensors::Sensors;
use crate::sys::twins::{self, Spare};
use crate::sys::{battery, data_dir, disk, dock, elevate, files, icons, installed, junk, now, organizer, recycle, startup, usage, Com};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_PRIORITY, THREAD_PRIORITY_BELOW_NORMAL,
};

/// Jobs that are changing files right now.
static WRITING: AtomicUsize = AtomicUsize::new(0);

struct Writing;
impl Writing {
    fn new() -> Writing {
        WRITING.fetch_add(1, Ordering::AcqRel);
        Writing
    }
}
impl Drop for Writing {
    fn drop(&mut self) {
        WRITING.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Lets work on files come to an end before the process does.
pub fn settle(most: Duration) {
    let t = Instant::now();
    while WRITING.load(Ordering::Acquire) > 0 && t.elapsed() < most {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn pace(p: THREAD_PRIORITY) {
    // SAFETY: pseudo handle to this thread.
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), p);
    }
}

fn job(name: &str, mail: &Mail, f: impl FnOnce(&Mail) + Send + 'static) {
    let mail = mail.clone();
    let _ = std::thread::Builder::new().name(name.into()).spawn(move || {
        // The window and the app in front come first.
        pace(THREAD_PRIORITY_BELOW_NORMAL);
        let _com = Com::new();
        f(&mail);
    });
}

// ---- junk ----------------------------------------------------------------------------

pub fn measure_junk(mail: &Mail) {
    job("junk", mail, |m| {
        for k in junk::KINDS {
            m.send(Msg::Junk(k.id, junk::measure(k.id)));
        }
    });
}

pub fn clean_junk(mail: &Mail, ids: Vec<&'static str>) {
    let busy = Writing::new();
    job("clean", mail, move |m| {
        let _busy = busy;
        let is_admin = |id: &&'static str| junk::KINDS.iter().any(|k| k.id == *id && k.admin);
        let (admin, plain): (Vec<_>, Vec<_>) = ids.into_iter().partition(is_admin);
        let mut bytes = 0;
        let mut declined = false;
        for id in &plain {
            bytes += junk::clean(id).bytes;
            m.send(Msg::Junk(id, junk::measure(id)));
        }
        if !admin.is_empty() {
            match elevate::clean(&admin) {
                Some(n) => bytes += n,
                None => declined = true,
            }
            for id in &admin {
                m.send(Msg::Junk(id, junk::measure(id)));
            }
        }
        m.send(Msg::Cleaned { bytes, declined });
    });
}

// ---- growth --------------------------------------------------------------------------

fn growth_path() -> PathBuf {
    data_dir().join("growth-local.json")
}

/// Tells the thread that reads the sensors to stop, by being dropped.
static SENSE: Mutex<Option<Sender<()>>> = Mutex::new(None);

/// Starts or stops reading the sensors once a second. Only their page asks for them.
pub fn sense(mail: &Mail, on: bool) {
    let mut s = SENSE.lock().unwrap_or_else(|e| e.into_inner());
    if on == s.is_some() {
        return;
    }
    if s.take().is_some() {
        return;
    }
    let (tx, rx) = channel();
    *s = Some(tx);
    let mail = mail.clone();
    let _ = std::thread::Builder::new().name("sensors".into()).spawn(move || {
        let mut sensors = Sensors::new();
        // Names and temperatures are there at once; speeds follow with the second reading.
        let mut wait = Duration::from_millis(500);
        loop {
            mail.send(Msg::Vitals(Box::new(sensors.read())));
            if !matches!(rx.recv_timeout(wait), Err(RecvTimeoutError::Timeout)) {
                break;
            }
            wait = Duration::from_millis(1000);
        }
    });
}

/// The scan that is running now.
static SCAN: Mutex<Option<Arc<disk::Progress>>> = Mutex::new(None);

fn current() -> std::sync::MutexGuard<'static, Option<Arc<disk::Progress>>> {
    SCAN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Has it been this many hours since the disks were last measured?
pub fn scan_due(hours: u64) -> bool {
    if current().is_some() {
        return false;
    }
    let age = std::fs::metadata(growth_path()).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok());
    age.is_none_or(|a| a > Duration::from_secs(hours * 3600))
}

/// Looks whether something happened that is worth a notification; says one thing at most.
pub fn look_around(mail: &Mail, hidden: Vec<String>) {
    job("look", mail, move |m| {
        let (now, s) = (now(), state::load());
        let drives = disk::drives();
        let entries = startup::list();
        let met: Met = entries.iter().flat_map(|e| [e.id.to_lowercase(), e.name.to_lowercase()]).collect();
        if s.met.is_none() {
            state::update(|s| s.met = Some(met.clone()));
        }
        // Files about to be lost come before everything else.
        if battery::ssd().is_some_and(|d| d.is_worrying()) && s.said.rested("ssd", now, 7) {
            state::update(|s| s.said.note("ssd", now));
            let text = "Ổ đĩa báo đã mòn hoặc có lỗi. Hãy sao lưu những gì quan trọng.".to_owned();
            return m.send(Msg::Notice(Notice::new("Ổ SSD yếu, nên sao lưu ngay".into(), text, Page::Perf).at(1)));
        }
        let full = |d: &&disk::Drive| watch::is_nearly_full(d.free, d.total) && s.said.rested(&format!("full {}", d.letter), now, 7);
        if let Some(d) = drives.iter().find(full) {
            state::update(|s| s.said.note(&format!("full {}", d.letter), now));
            let text = format!("Còn {}. Bấm để xem thứ gì đang chiếm chỗ.", fmt::bytes(d.free));
            let n = Notice::new(format!("Ổ {} sắp đầy", d.letter), text, Page::Space);
            return m.send(Msg::Notice(Notice { tab: Some(Disk::Map as usize), drive: Some(d.letter), ..n }));
        }
        let free = |l: char| drives.iter().find(|d| d.letter == l).map_or(u64::MAX, |d| d.free);
        let g: Growth = store::load_json(&growth_path());
        if let Some((w, p)) = watch::swelling(&g, free, &s.said, &hidden, now) {
            state::update(|s| s.said.note(&w.path, now));
            let title = format!("{} phình thêm {}", places::title(&w.path), fmt::bytes(w.delta));
            let text = if p == Period::Day { "Trong 24 giờ qua. Bấm để xem." } else { "Trong 7 ngày qua. Bấm để xem." };
            return m.send(Msg::Notice(Notice { tab: Some(Disk::Growing as usize), ..Notice::new(title, text.into(), Page::Space) }));
        }
        let Some(old) = s.met else { return };
        let new = entries.iter().find(|e| e.on && !e.is_protected() && watch::is_newcomer(&old, &e.id, &e.name));
        state::update(|s| s.met = Some(old.union(&met).cloned().collect()));
        if let Some(e) = new {
            let n = Notice::new(format!("{} vừa thêm mình vào khởi động", e.name), "Bấm để xem hoặc tắt.".into(), Page::Background);
            m.send(Msg::Notice(Notice { tab: Some(1), ..n }));
        }
    });
}

pub fn load_growth(mail: &Mail) {
    job("growth", mail, |m| {
        let g: Growth = store::load_json(&growth_path());
        m.send(Msg::Growth(Box::new(g)));
    });
}

/// Scope is applied before metadata access, sampling and full comparison.
pub fn compare(mail: &Mail, g: &Growth, selected: Option<char>) -> Arc<AtomicBool> {
    let cancel = Arc::new(AtomicBool::new(false));
    let watch = cancel.clone();
    let paths: Vec<String> = g.files().filter(|p| selected.is_none_or(|d| p.starts_with(d))).map(str::to_owned).collect();
    job("duplicates", mail, move |m| {
        pace(THREAD_MODE_BACKGROUND_BEGIN);
        static ONE: Mutex<()> = Mutex::new(());
        let _held = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if watch.load(Ordering::Relaxed) {
            return;
        }
        let drives: Vec<char> = disk::drives().iter().map(|d| d.letter).collect();
        let home = files::home();
        let list: Vec<_> =
            paths.into_iter().filter(|p| personal::in_scope(p, &drives, selected) && personal::is_copy_waste(p, &home)).collect();
        let mut known = twins::Known::load();
        let found = twins::find_in(&list, &mut known, true, &watch, selected);
        if !watch.load(Ordering::Relaxed) {
            known.save();
            m.send(Msg::Spares(watch, found));
        }
    });
    cancel
}

pub fn save_growth(g: &Growth) {
    let _ = store::save_json(&growth_path(), g);
}

/// The running scan, if any, at the pace that suits the caller.
pub fn watch_scan(quiet: bool) -> Option<Arc<disk::Progress>> {
    let p = current().clone();
    if let Some(p) = &p {
        p.quiet.store(quiet, Ordering::Relaxed);
    }
    p
}

/// Measures the disks, or joins the scan that is already doing so.
pub fn scan(mail: &Mail, quiet: bool) -> Option<Arc<disk::Progress>> {
    scan_how(mail, quiet, false)
}

/// The same from the file tables of the drives, after Windows asked for administrator rights.
pub fn scan_fast(mail: &Mail) -> Option<Arc<disk::Progress>> {
    scan_how(mail, false, true)
}

fn scan_how(mail: &Mail, quiet: bool, fast: bool) -> Option<Arc<disk::Progress>> {
    if let Some(p) = watch_scan(quiet) {
        return Some(p);
    }
    let p = Arc::new(disk::Progress::default());
    p.quiet.store(quiet, Ordering::Relaxed);
    *current() = Some(p.clone());
    let (watch, mail) = (p.clone(), mail.clone());
    let _ = std::thread::Builder::new().name("scan".into()).spawn(move || {
        // Asking Windows for administrator rights goes through the shell.
        let _com = fast.then(Com::new);
        if let Some(s) = if fast { disk::scan_fast(&watch) } else { disk::scan(&watch) } {
            let mut g: Growth = store::load_json(&growth_path());
            g.ingest(s);
            save_growth(&g);
            mail.send(Msg::Growth(Box::new(g)));
        }
        *current() = None;
        mail.send(Msg::ScanEnded);
    });
    Some(p)
}

/// Sends items to the Recycle Bin. Second copies only go while the first one is still there.
pub fn trash(mail: &Mail, items: Vec<(String, u64)>, spares: Vec<Spare>) {
    let busy = Writing::new();
    job("trash", mail, move |m| {
        let _busy = busy;
        let known = if spares.is_empty() { Default::default() } else { twins::Known::load() };
        let drives: Vec<char> = disk::drives().iter().map(|d| d.letter).collect();
        let pairs: std::collections::HashMap<_, _> = spares.iter().map(|s| (s.path.as_str(), s)).collect();
        let kept: std::collections::HashSet<_> = spares.iter().map(|s| s.kept.as_str()).collect();
        let (go, stay): (Vec<_>, Vec<_>) = items.into_iter().partition(|(path, bytes)| {
            !kept.contains(path.as_str())
                && personal::in_scope(path, &drives, None)
                && pairs
                    .get(path.as_str())
                    .is_none_or(|s| personal::in_scope(&s.kept, &drives, None) && known.holds(s) && twins::identical(path, &s.kept, *bytes))
        });
        // Recheck the keeper after the whole batch, immediately before invoking the Shell.
        let (go, changed): (Vec<_>, Vec<_>) = go.into_iter().partition(|(p, _)| pairs.get(p.as_str()).is_none_or(|s| known.holds(s)));
        let ok = recycle::send(&go);
        let sent = go.into_iter().zip(ok).map(|((p, n), k)| (p, n, k));
        m.send(Msg::Trashed(sent.chain(stay.into_iter().chain(changed).map(|(p, n)| (p, n, false))).collect()));
    });
}

// ---- sorting -------------------------------------------------------------------------

pub fn count_mess(mail: &Mail, roots: Vec<String>) {
    job("mess", mail, move |m| {
        // Only folders the user chose. What a chat app keeps for itself is never opened unasked.
        for r in &roots {
            m.send(Msg::Mess(r.clone(), organizer::mess(r)));
        }
    });
}

pub fn analyse(mail: &Mail, root: String, fresh_hours: u32) -> Arc<organizer::Progress> {
    let p = Arc::new(organizer::Progress::default());
    let watch = p.clone();
    job("analyse", mail, move |m| {
        let rules = organizer::load_rules();
        let r = organizer::analyse(&root, &rules, Arc::new(organizer::load_book()), fresh_hours, &watch);
        if !watch.cancel.load(Ordering::Relaxed) {
            m.send(Msg::Analysed(root, r.map(Box::new)));
        }
    });
    p
}

pub fn sort(mail: &Mail, root: String, entries: Vec<Entry>, todo: Vec<Decision>, learned: Vec<(usize, String)>, book: Arc<Book>) {
    let busy = Writing::new();
    job("sort", mail, move |m| {
        let _busy = busy;
        if !learned.is_empty() {
            let mut rules = organizer::load_rules();
            for (i, dest) in &learned {
                rules.learn(&entries[*i], dest);
            }
            organizer::save_rules(&rules);
        }
        m.send(Msg::Sorted(organizer::run(&root, &entries, &todo, false, &book)));
        m.send(Msg::History(organizer::history()));
        m.send(Msg::Mess(root.clone(), organizer::mess(&root)));
    });
}

/// The weekly tidy-up: moves only, nothing is ever thrown away unasked.
pub fn auto_sort(mail: &Mail, set: &Settings) {
    let mut roots: Vec<String> = files::downloads().into_iter().collect();
    roots.extend(set.folders.iter().cloned());
    let hours = set.fresh_hours.max(24 * 7);
    let busy = Writing::new();
    job("auto sort", mail, move |m| {
        let _busy = busy;
        let rules = organizer::load_rules();
        let book = Arc::new(organizer::load_book());
        for r in roots {
            let Some(j) = organizer::analyse(&r, &rules, book.clone(), hours, &organizer::Progress::default()) else { continue };
            let todo: Vec<Decision> = j.plan.decisions.iter().filter(|d| d.action == Action::Move).cloned().collect();
            let o = organizer::run(&r, &j.entries, &todo, true, &book);
            if o.moved > 0 {
                m.send(Msg::AutoSorted(r, o.moved));
            }
        }
        m.send(Msg::History(organizer::history()));
    });
}

pub fn undo(mail: &Mail, id: i64) {
    let busy = Writing::new();
    job("undo", mail, move |m| {
        let _busy = busy;
        let (good, bad) = organizer::undo(id);
        m.send(Msg::Undone(good, bad));
        m.send(Msg::History(organizer::history()));
    });
}

pub fn history(mail: &Mail) {
    job("history", mail, |m| m.send(Msg::History(organizer::history())));
}

pub fn pick_folder(mail: &Mail) {
    job("folder", mail, |m| {
        if let Some(p) = files::pick_folder(super::mail::window().unwrap_or_default()) {
            m.send(Msg::Folder(p));
        }
    });
}

// ---- programs ------------------------------------------------------------------------

pub fn programs(mail: &Mail) {
    job("programs", mail, |m| {
        let u = usage::Usage::load();
        m.send(Msg::Installed(installed::list(&u, false)));
        // Folder sizes that Windows does not know take a little longer.
        m.send(Msg::Installed(installed::list(&u, true)));
    });
}

pub fn uninstall(mail: &Mail, a: installed::App) {
    job("uninstall", mail, move |_| {
        installed::uninstall(&a);
    });
}

pub fn startup(mail: &Mail) {
    job("startup", mail, |m| m.send(Msg::Startup(startup::list())));
}

pub fn set_startup(mail: &Mail, e: startup::Entry, on: bool) {
    job("startup", mail, move |m| {
        let done = match startup::set(&e, on) {
            startup::Outcome::Done => true,
            startup::Outcome::NeedsAdmin => elevate::startup(&e, on),
            startup::Outcome::Failed => false,
        };
        if !done {
            m.send(Msg::StartupFailed(e.name.clone()));
        }
        m.send(Msg::Startup(startup::list()));
    });
}

/// Opens files, folders, settings pages or apps without holding up the window.
pub fn open(mail: &Mail, targets: Vec<String>) {
    job("open", mail, move |_| {
        for t in targets {
            files::open(&t);
        }
    });
}

/// Restarts Windows. Programs still get to ask about unsaved work.
pub fn restart(mail: &Mail) {
    job("restart", mail, |_| {
        elevate::start(&format!(r"{}\System32\shutdown.exe", crate::sys::windir()), "/r /t 0");
    });
}

pub fn reveal(mail: &Mail, path: String) {
    job("reveal", mail, move |_| files::reveal(&path));
}

// ---- power and pictures --------------------------------------------------------------

pub fn power(mail: &Mail) {
    job("power", mail, |m| {
        m.send(Msg::Power(Power { battery: battery::read(), mode: battery::mode(), ssd: battery::ssd(), uptime: battery::uptime() }));
    });
}

pub fn set_mode(mail: &Mail, mode: battery::Mode) {
    job("mode", mail, move |m| {
        battery::set_mode(mode);
        m.send(Msg::Power(Power { battery: battery::read(), mode: battery::mode(), ssd: battery::ssd(), uptime: battery::uptime() }));
    });
}

// ---- Lụa Dock ------------------------------------------------------------------------

static CHANGES: Mutex<Queue> = Mutex::new(Queue::new());

fn changes() -> std::sync::MutexGuard<'static, Queue> {
    CHANGES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Looks for the Dock and asks what it is doing; `made` counts the changes made so far.
pub fn dock(mail: &Mail, made: u64) {
    job("dock", mail, move |m| ask_dock(m, made));
}

fn ask_dock(m: &Mail, made: u64) {
    let exe = dock::find();
    let state = exe.as_deref().and_then(dock::state);
    m.send(Msg::Dock(exe, state, made));
}

/// Passes a change on. One thread at a time carries them, in order.
pub fn set_dock(mail: &Mail, exe: String, s: Setting) {
    if !changes().push(s) {
        return;
    }
    job("dock set", mail, move |m| loop {
        let Some(s) = changes().take() else { break };
        let end = dock::set(&exe, s);
        if end != Outcome::Done {
            m.send(Msg::DockRefused(end));
        }
        // Lets the places of a moving slider gather, instead of one run for each.
        std::thread::sleep(Duration::from_millis(60));
    });
}

/// Opens the Dock's own settings.
pub fn dock_panel(mail: &Mail, exe: String) {
    job("dock panel", mail, move |m| {
        let end = dock::panel(&exe);
        if end != Outcome::Done {
            m.send(Msg::DockRefused(end));
        }
    });
}

/// Starts the Dock and tells how it is once it answers.
pub fn start_dock(mail: &Mail, exe: String, made: u64) {
    job("dock start", mail, move |m| {
        let began = Instant::now();
        let up = dock::start(&exe);
        while up && dock::running().is_none() && began.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(250));
        }
        // Running is not yet ready: the bar is still being put in place.
        std::thread::sleep(Duration::from_millis(700));
        ask_dock(m, made);
    });
}

/// `wanted` entries look like "32|C:\path\app.exe".
pub fn pictures(mail: &Mail, wanted: Vec<String>) {
    job("pictures", mail, move |m| {
        for full in wanted {
            let Some((px, key)) = full.split_once('|') else { continue };
            let p = icons::load(key, px.parse().unwrap_or(32));
            m.send(Msg::Icon(full, p));
        }
    });
}
