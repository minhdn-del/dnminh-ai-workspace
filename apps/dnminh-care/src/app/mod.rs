//! The application: what is known, what is being shown, and what happens on a click.

#[cfg(feature = "demo")]
mod demo;
pub mod install;
pub mod jobs;
pub mod mail;
pub mod monitor;
mod pages;
pub mod setup;
pub mod state;
pub mod tray;
pub mod window;

use crate::core::advisor::{self, Tip};
use crate::core::apps::{Group, Verdict};
use crate::core::boot::{self, Boot};
use crate::core::dock;
use crate::core::fmt::{self, DAY, GB, MB};
use crate::core::growth::{Grower, Growth, Period};
use crate::core::journal::Record;
use crate::core::knowledge::Role;
use crate::core::organize::Action;
use crate::core::personal::{self, Owner};
use crate::core::places;
use crate::core::settings::{Look, Settings};
use crate::sys::installed::App as Program;
use crate::sys::junk::{self, Tally};
use crate::sys::organizer::{self, Job};
use crate::sys::sensors::{self, Reading};
use crate::sys::twins::Spare;
use crate::sys::{battery, disk, files, startup};
use crate::ui::{id, Align, Color, Font, Icon, Kind, Rect, Tone, Ui};
use mail::{Live, Mail, Msg, Notice, Power};
use monitor::Cmd;
use setup::Setup;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Tabs of the disk space page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Disk {
    Growing,
    Map,
    Large,
    Junk,
    List,
}
impl Disk {
    pub const ALL: [Disk; 5] = [Disk::Growing, Disk::Map, Disk::Large, Disk::Junk, Disk::List];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Perf,
    Memory,
    Background,
    Space,
    Sort,
    Apps,
    Dock,
    Settings,
}

impl Page {
    pub const ALL: [Page; 9] =
        [Page::Home, Page::Perf, Page::Memory, Page::Background, Page::Space, Page::Sort, Page::Apps, Page::Dock, Page::Settings];

    /// "space" or, with a tab, "space:2".
    pub fn from_name(n: &str) -> Option<(Page, Option<usize>)> {
        let names = ["home", "perf", "memory", "background", "space", "sort", "apps", "dock", "settings"];
        // Battery and power used to be a page of their own; shortcuts to it keep working.
        let (page, tab) = if n == "power" { ("perf", "1") } else { n.split_once(':').unwrap_or((n, "")) };
        names.iter().position(|x| *x == page).map(|i| (Page::ALL[i], tab.parse().ok()))
    }
    fn icon(self) -> Icon {
        [Icon::Home, Icon::Cpu, Icon::Memory, Icon::Layers, Icon::Disk, Icon::Sort, Icon::Apps, Icon::Dock, Icon::Settings][self as usize]
    }
    fn label(self) -> &'static str {
        ["Tổng quan", "Hiệu năng", "Bộ nhớ", "Chạy ngầm", "Dung lượng", "Sắp xếp", "Ứng dụng", "Dock", "Cài đặt"][self as usize]
    }
}

pub enum ToastAct {
    Undo(i64),
    Reopen(Vec<String>),
}

struct Toast {
    text: String,
    act: Option<(&'static str, ToastAct)>,
    good: bool,
    born: Instant,
}

/// Something in front of the page that needs an answer.
pub enum Sheet {
    History,
    Restart,
    Trash { title: String, detail: String, items: Vec<(String, u64)>, spares: Vec<Spare> },
}

/// Destination picked by hand for one file of the plan.
#[derive(Default)]
pub struct SortState {
    pub roots: Vec<String>,
    pub at: usize,
    pub reading: Option<Arc<organizer::Progress>>,
    pub job: Option<Box<Job>>,
    pub failed: bool,
    pub running: bool,
    pub tab: usize,
    pub open: HashSet<String>,
    pub learned: Vec<(usize, String)>,
    pub made: Option<Instant>,
    /// Decision whose "move to" menu is open, and the area picked in it so far.
    pub menu: Option<(usize, Option<usize>)>,
}

pub struct App {
    pub mail: Mail,
    rx: Receiver<Msg>,
    monitor: Option<monitor::Handle>,
    pub set: Settings,
    pub page: Page,
    entered: Instant,
    pub shown: bool,
    pub home: String,

    pub live: Live,
    pub groups: Arc<Vec<Group>>,
    pub ram: VecDeque<f32>,
    pub cpu: VecDeque<f32>,
    /// What the sensors said last, and the processor they belong to.
    pub vitals: Option<Reading>,
    pub chip: (String, u32),
    /// Load of each graphics chip, share of time the disk worked, bytes received per second.
    pub gpu: Vec<VecDeque<f32>>,
    pub disk: VecDeque<f32>,
    pub net: VecDeque<f32>,
    pub optimizing: bool,

    /// Live figures, or battery and power.
    pub perf_tab: usize,
    pub bg_tab: usize,
    /// Suggested apps the user wants to spare this time.
    pub spared: HashSet<String>,
    pub show_rest: bool,
    pub startup: Option<Vec<startup::Entry>>,
    /// What apps cost the last time Windows started.
    pub boot: Boot,
    pub closing: bool,

    pub space_tab: Disk,
    pub map: pages::Map,
    pub growth: Option<Box<Growth>>,
    pub scan: Option<Arc<disk::Progress>>,
    pub period: Period,
    pub growers: Vec<Grower>,
    pub big: Vec<(String, u64, u32)>,
    pub big_on: HashSet<String>,
    /// Second copies of large files.
    pub spares: Vec<Spare>,
    pub comparing: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub junk: HashMap<&'static str, Tally>,
    junk_at: Option<Instant>,
    /// Does this app start with Windows? Read when settings open.
    own_startup: bool,
    pub cleaning: bool,
    pub trashing: bool,

    pub sort: SortState,
    pub mess: HashMap<String, usize>,
    pub history: Vec<Record>,

    pub programs: Option<Vec<Program>>,
    pub apps_tab: usize,
    pub query: String,

    pub power: Option<Power>,
    power_at: Option<Instant>,
    pub dock: pages::Dock,

    pub tips: Vec<Tip>,
    pub sheet: Option<Sheet>,
    toast: Option<Toast>,
    /// Pictures that arrived and still have to be handed to the renderer.
    pub pictures: Vec<(String, crate::sys::icons::Pixels)>,
    /// Note for the notification area and the page it is about.
    pub notice: Option<Notice>,
    /// Installing or removing instead of running.
    pub setup: Option<Setup>,
    /// The window should close.
    pub leave: bool,
    pub demo: bool,
}

impl App {
    pub fn new(page: Page, setup: Option<Setup>) -> App {
        let (tx, rx) = channel();
        let mail = Mail::new(tx);
        let set = state::load_settings();
        let mut roots: Vec<String> = files::downloads().into_iter().chain(files::desktop()).collect();
        roots.extend(set.folders.iter().filter(|f| files::exists(f)).cloned());
        #[allow(unused_mut)]
        let mut app = App {
            monitor: None,
            mail,
            rx,
            page,
            entered: Instant::now(),
            shown: false,
            home: files::home(),
            live: Live::default(),
            groups: Arc::default(),
            ram: VecDeque::new(),
            cpu: VecDeque::new(),
            vitals: None,
            chip: Default::default(),
            gpu: vec![],
            disk: VecDeque::new(),
            net: VecDeque::new(),
            optimizing: false,
            perf_tab: 0,
            bg_tab: 0,
            spared: HashSet::new(),
            show_rest: false,
            startup: None,
            boot: Boot::default(),
            closing: false,
            space_tab: Disk::Growing,
            map: Default::default(),
            growth: None,
            scan: None,
            period: Period::Week,
            growers: vec![],
            big: vec![],
            big_on: HashSet::new(),
            spares: vec![],
            comparing: None,
            junk: HashMap::new(),
            junk_at: None,
            own_startup: false,
            cleaning: false,
            trashing: false,
            sort: SortState { roots, ..Default::default() },
            mess: HashMap::new(),
            history: vec![],
            programs: None,
            apps_tab: 0,
            query: String::new(),
            power: None,
            power_at: None,
            dock: Default::default(),
            tips: vec![],
            sheet: None,
            toast: None,
            pictures: vec![],
            notice: None,
            setup,
            leave: false,
            demo: false,
            set,
        };
        #[cfg(feature = "demo")]
        if app.setup.is_none() {
            demo::fill(&mut app);
        }
        if !app.demo && app.setup.is_none() {
            app.monitor = Some(monitor::start(app.mail.clone(), app.set.clone()));
        }
        app
    }

    /// Finishes work on files, then lets go of other programs.
    pub fn quit(&mut self, most: Duration) {
        jobs::settle(most);
        if let Some(m) = &mut self.monitor {
            m.quit();
        }
    }

    pub fn tell(&self, c: Cmd) {
        if let Some(m) = &self.monitor {
            m.send(c);
        }
    }

    /// The window appeared or went away.
    pub fn set_shown(&mut self, on: bool) {
        if self.shown == on {
            return;
        }
        self.shown = on;
        self.tell(Cmd::Visible(on));
        if on {
            self.entered = Instant::now();
            self.enter();
        } else {
            self.scan = jobs::watch_scan(true);
            // Lists are rebuilt on return; no reason to hold them in memory.
            self.programs = None;
            self.startup = None;
            self.growth = None;
            self.growers = vec![];
            self.big = vec![];
            self.spares = vec![];
            self.big_on.clear();
            self.stop_compare();
            self.map.view = None;
            self.map.listing = None;
            self.sheet = None;
            self.query.clear();
            if !self.sort.running {
                self.sort.job = None;
            }
            self.ram.clear();
            self.cpu.clear();
            jobs::sense(&self.mail, false);
            self.vitals = None;
            self.gpu.clear();
            self.disk.clear();
            self.net.clear();
        }
    }

    /// Minimised: keep everything on screen as it was, but stop sampling every second.
    pub fn rest(&self, on: bool) {
        if self.shown {
            self.tell(Cmd::Visible(!on));
            if !self.demo {
                jobs::sense(&self.mail, !on && self.is_live());
            }
        }
    }

    /// Are the live figures being looked at?
    fn is_live(&self) -> bool {
        self.page == Page::Perf && self.perf_tab == 0
    }

    pub fn go(&mut self, p: Page) {
        if self.page != p {
            self.page = p;
            self.entered = Instant::now();
            self.query.clear();
            self.enter();
        }
    }

    pub fn open(&mut self, p: Page, tab: Option<usize>) {
        if let Some(n) = tab {
            match p {
                Page::Perf if self.page == p => self.show_perf(n),
                Page::Perf => self.perf_tab = n.min(1),
                Page::Background => self.bg_tab = n.min(1),
                Page::Space => self.space_tab = Disk::ALL[n.min(Disk::ALL.len() - 1)],
                Page::Apps => self.apps_tab = n.min(1),
                _ => {}
            }
        }
        self.go(p);
    }

    /// Live figures (0), or battery and power (1).
    pub fn show_perf(&mut self, tab: usize) {
        self.perf_tab = tab.min(1);
        self.enter();
    }

    /// Goes where a notification points.
    pub fn follow(&mut self, n: &Notice) {
        if let Some(d) = n.drive {
            self.map = pages::Map::of(d);
        }
        self.open(n.page, n.tab);
    }

    /// Has everything the advice rests on been looked at?
    pub fn is_checked(&self) -> bool {
        self.junk.len() == junk::KINDS.len() && self.growth.is_some() && self.startup.is_some() && self.programs.is_some()
    }

    /// Reads everything on this page again.
    fn refresh(&mut self) {
        (self.junk_at, self.power_at) = (None, None);
        match self.page {
            Page::Sort if !self.sort.running => self.analyse(),
            Page::Space if self.scan.is_none() => self.scan = jobs::scan(&self.mail, false),
            _ => {}
        }
        self.enter();
    }

    /// Loads what the page needs, keeping what is still fresh.
    fn enter(&mut self) {
        if self.demo || self.setup.is_some() {
            return;
        }
        let lists = matches!(self.page, Page::Memory | Page::Background) || self.page == Page::Perf && self.perf_tab == 1;
        self.tell(Cmd::Detail(lists));
        jobs::sense(&self.mail, self.shown && self.is_live());
        self.watch_dock();
        // Hurry only while someone watches.
        self.scan = jobs::watch_scan(self.page != Page::Space);
        let m = &self.mail.clone();
        match self.page {
            Page::Home => {
                if self.junk_at.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) {
                    self.junk_at = Some(Instant::now());
                    jobs::measure_junk(m);
                }
                jobs::count_mess(m, self.sort.roots.clone());
                if self.growth.is_none() {
                    jobs::load_growth(m);
                }
                if self.startup.is_none() {
                    jobs::startup(m);
                }
                if self.programs.is_none() {
                    jobs::programs(m);
                }
                if self.power.is_none() {
                    jobs::power(m);
                }
                self.boot = state::load().boot;
            }
            Page::Perf => {
                if self.chip.0.is_empty() {
                    self.chip = sensors::chip();
                }
                jobs::power(m);
            }
            Page::Memory => {}
            Page::Background => {
                jobs::startup(m);
                self.boot = state::load().boot;
            }
            Page::Space => {
                if self.growth.is_none() {
                    jobs::load_growth(m);
                }
                if jobs::scan_due(12) {
                    self.scan = jobs::scan(m, false);
                }
                if self.junk_at.is_none_or(|t| t.elapsed() > Duration::from_secs(120)) {
                    self.junk_at = Some(Instant::now());
                    jobs::measure_junk(m);
                }
            }
            Page::Sort => {
                let stale = self.sort.made.is_none_or(|t| t.elapsed() > Duration::from_secs(180));
                if (self.sort.job.is_none() || stale) && self.sort.reading.is_none() && !self.sort.running {
                    self.analyse();
                }
                jobs::count_mess(m, self.sort.roots.clone());
                jobs::history(m);
            }
            Page::Apps => jobs::programs(m),
            Page::Dock => {}
            Page::Settings => self.own_startup = startup::own_on(),
        }
    }

    /// Asks the Dock how it is while someone can see the answer and the last one is old.
    fn watch_dock(&mut self) {
        let watch = match self.page {
            Page::Dock => dock::Watch::Page,
            Page::Home => dock::Watch::Overview,
            _ => dock::Watch::Elsewhere,
        };
        if !self.demo && dock::is_due(watch, self.shown, self.dock.asked.map(|t| t.elapsed().as_secs())) {
            self.dock.asked = Some(Instant::now());
            jobs::dock(&self.mail, self.dock.made);
        }
    }

    /// Changes a setting of the Dock: shown at once, carried out beside the window.
    pub fn set_dock(&mut self, s: dock::Setting) {
        let d = &mut self.dock;
        let (Some(state), Some(exe)) = (&mut d.state, &d.exe) else { return };
        state.apply(s);
        d.made += 1;
        d.asked = Some(Instant::now());
        if !self.demo {
            jobs::set_dock(&self.mail, exe.clone(), s);
        }
    }

    pub fn own_startup(&self) -> bool {
        self.own_startup
    }
    pub fn set_own_startup(&mut self, on: bool) {
        if self.demo || startup::set_own(on) {
            self.own_startup = on;
        } else {
            self.say("Windows chưa cho đổi mục này", false, None);
        }
    }

    pub fn analyse(&mut self) {
        let Some(root) = self.sort.roots.get(self.sort.at).cloned() else { return };
        if let Some(p) = &self.sort.reading {
            p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.sort.job = None;
        self.sort.failed = false;
        self.sort.open.clear();
        self.sort.learned.clear();
        self.sort.menu = None;
        // Chats still open lately received files by their old place, so those rest for a week.
        let hours = if files::chat_of(&root).is_some() { self.set.fresh_hours.max(24 * 7) } else { self.set.fresh_hours };
        self.sort.reading = Some(jobs::analyse(&self.mail, root, hours));
    }

    pub fn change(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.set);
        if !self.demo {
            state::save_settings(&self.set);
        }
        self.tell(Cmd::Settings(Box::new(self.set.clone())));
    }

    pub fn say(&mut self, text: impl Into<String>, good: bool, act: Option<(&'static str, ToastAct)>) {
        self.toast = Some(Toast { text: text.into(), act, good, born: Instant::now() });
    }

    pub fn optimize(&mut self) {
        if !self.optimizing {
            self.optimizing = true;
            self.tell(Cmd::Optimize);
        }
    }

    /// Closes the background apps nobody needs, except those spared this time.
    pub fn close_unneeded(&mut self) {
        let extra = |g: &&Group| g.verdict == Verdict::Unneeded && !self.spared.contains(&g.key);
        let keys: Vec<String> = self.groups.iter().filter(extra).map(|g| g.key.clone()).collect();
        if !keys.is_empty() && !self.demo {
            self.closing = true;
            self.tell(Cmd::Close(keys));
        }
    }

    pub fn close_app(&mut self, g: &Group) {
        self.closing = true;
        self.tell(Cmd::Close(vec![g.key.clone()]));
    }

    /// Shows the change at once; the real state follows when Windows confirms it.
    pub fn set_startup(&mut self, e: &startup::Entry, on: bool) {
        for x in self.startup.iter_mut().flatten().filter(|x| x.id == e.id && x.source == e.source) {
            x.on = on;
        }
        if !self.demo {
            jobs::set_startup(&self.mail, e.clone(), on);
        }
    }

    pub fn ask_trash(&mut self, items: Vec<(String, u64)>) {
        if self.demo || self.trashing {
            return;
        }
        if self.comparing.is_some() && self.page == Page::Space {
            self.say("Chờ so xong để bảo vệ bản cần giữ", false, None);
            return;
        }
        let picked: HashSet<_> = items.iter().map(|i| i.0.as_str()).collect();
        if self.spares.iter().any(|s| picked.contains(s.kept.as_str())) {
            self.say("Đang giữ bản này cho nhóm file trùng", false, None);
            return;
        }
        let spares = self.spares.iter().filter(|s| picked.contains(s.path.as_str())).cloned().collect();
        self.sheet = Some(pages::trash_sheet(items, spares));
    }

    pub fn clean(&mut self) {
        let ids: Vec<&'static str> = junk::KINDS.iter().filter(|k| self.junk_is_on(k)).map(|k| k.id).collect();
        if !ids.is_empty() && !self.cleaning {
            self.cleaning = true;
            jobs::clean_junk(&self.mail, ids);
        }
    }

    pub fn toggle_junk(&mut self, k: &junk::Kind) {
        let on = !self.junk_is_on(k);
        let (id, default) = (k.id, k.on);
        self.change(|s| {
            s.junk_on.retain(|x| x != id);
            s.junk_off.retain(|x| x != id);
            // Only differences from the default are stored.
            match (on, default) {
                (true, false) => s.junk_on.push(id.to_owned()),
                (false, true) => s.junk_off.push(id.to_owned()),
                _ => {}
            }
        });
    }

    pub fn remove_folder(&mut self, path: &str) {
        self.change(|s| s.folders.retain(|f| f != path));
        if let Some(i) = self.sort.roots.iter().position(|r| r == path) {
            self.sort.roots.remove(i);
            self.sort.at = 0;
            self.sort.job = None;
        }
    }

    pub fn junk_is_on(&self, k: &junk::Kind) -> bool {
        let named = |v: &[String]| v.iter().any(|x| x == k.id);
        named(&self.set.junk_on) || k.on && !named(&self.set.junk_off)
    }

    /// Bytes that the ticked kinds of junk would give back.
    pub fn junk_total(&self) -> u64 {
        junk::KINDS.iter().filter(|k| self.junk_is_on(k)).filter_map(|k| self.junk.get(k.id)).map(|t| t.bytes).sum()
    }

    fn stop_compare(&mut self) {
        if let Some(c) = self.comparing.take() {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn compare_drive(&mut self) {
        self.stop_compare();
        self.big_on.clear();
        self.spares.clear();
        self.refresh_growth();
        if !self.demo {
            if let Some(g) = self.growth.as_ref().filter(|g| !g.is_empty()) {
                self.comparing = Some(jobs::compare(&self.mail, g, self.set.duplicate_drive));
            }
        }
    }

    pub fn refresh_growth(&mut self) {
        let Some(g) = &self.growth else { return };
        self.growers = g.report(self.period, 60);
        let hidden = &self.set.ignore_growth;
        self.growers.retain(|x| !hidden.iter().any(|h| h.eq_ignore_ascii_case(&x.path)));
        self.growers.sort_by_key(|x| personal::owner(&x.path) == Owner::Windows);
        // Windows and programs own many large files; removing those by hand only breaks things.
        let paired: HashSet<&str> = self.spares.iter().flat_map(|s| [s.path.as_str(), s.kept.as_str()]).collect();
        self.big = g.big_files(200 * MB, 200, |p| {
            self.set.duplicate_drive.is_none_or(|d| p.starts_with(d)) && !paired.contains(p) && personal::is_users(p)
        });
        self.big_on.retain(|p| self.big.iter().any(|b| b.0 == *p) || self.spares.iter().any(|s| s.path == *p));
        self.map.view = None;
        self.map.listing = None;
    }

    /// Programs that have not been opened for three months.
    pub fn is_forgotten(a: &Program, now: i64) -> bool {
        const LONG: i64 = 90 * DAY;
        !a.component && a.last_used.is_some_and(|t| now - t > LONG)
    }

    /// What an entry's app cost the last time Windows started: processor milliseconds and bytes.
    pub fn startup_cost(&self, e: &startup::Entry) -> Option<(u32, u64)> {
        self.boot.cost(&e.path).filter(|_| e.on)
    }

    /// Turned-on startup entries that rarely earn their place.
    pub fn is_startup_waste(&self, e: &startup::Entry) -> bool {
        e.on && !e.is_protected() && e.role.is_some_and(|r| r.is_dead_weight())
    }

    fn advise(&mut self) {
        let now = crate::sys::now();
        let hog = self.live.hog.as_ref().map(|h| (h.name.clone(), h.minutes));
        let mut f = advisor::Facts {
            memory_load: self.live.memory.load,
            leak: self.live.leak.clone(),
            hog,
            short: self.live.short,
            ..Default::default()
        };
        for g in self.groups.iter().filter(|g| g.verdict == Verdict::Unneeded) {
            f.unneeded.0 += 1;
            f.unneeded.1 += g.memory;
        }
        f.junk = self.junk_total();
        f.messy = self.sort.roots.first().and_then(|r| self.mess.get(r)).copied().unwrap_or(0);
        if let Some(j) = &self.sort.job {
            f.removable = j.plan.decisions.iter().filter(|d| matches!(d.action, Action::Trash(_))).map(|d| j.entries[d.entry].size).sum();
        }
        if let Some(g) = &self.growth {
            // What Windows manages by itself is nothing to act on.
            let week = g.report(Period::Week, 12).into_iter().filter(|w| personal::owner(&w.path) != Owner::Windows);
            f.grower = week.map(|w| (places::title(&w.path), w.delta)).next();
        }
        f.spares = (self.spares.len(), self.spares.iter().map(|s| s.bytes).sum());
        f.tight = self
            .live
            .drives
            .iter()
            .map(|d| (d.letter, d.free, d.total, self.growth.as_ref().and_then(|g| g.days_left(d.letter))))
            .min_by(|a, b| (a.1 as f64 / a.2 as f64).total_cmp(&(b.1 as f64 / b.2 as f64)));
        for a in self.programs.iter().flatten().filter(|a| Self::is_forgotten(a, now)) {
            f.forgotten.0 += 1;
            f.forgotten.1 += a.bytes;
        }
        f.uptime = battery::uptime();
        f.worn = self.power.as_ref().and_then(|p| p.ssd).filter(|s| s.is_worrying()).map(|s| s.life);
        f.startup = self.startup.iter().flatten().filter(|e| self.is_startup_waste(e)).count();
        // Chat, sync and the tools that work unseen are there for a reason, however much they take.
        let wanted = |r: Role| matches!(r, Role::Chat | Role::Cloud | Role::Signer) || r.is_quiet_worker();
        let mut counted = HashSet::new();
        for e in self.startup.iter().flatten().filter(|e| !e.is_protected() && !e.role.is_some_and(wanted)) {
            match self.startup_cost(e) {
                Some((cpu, io)) if boot::is_heavy(cpu, io) && counted.insert(e.path.to_lowercase()) => {
                    f.slow_start = (f.slow_start.0 + 1, f.slow_start.1.saturating_add(cpu));
                }
                _ => {}
            }
        }
        self.tips = advisor::tips(&f, 4);
    }

    /// Takes in finished work.
    pub fn read_mail(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            self.receive(m);
        }
        if self.shown && !self.demo {
            self.advise();
        }
    }

    fn receive(&mut self, m: Msg) {
        // Nobody is looking; lists are read again when the window returns.
        if !self.shown && matches!(m, Msg::Growth(_) | Msg::Spares(..) | Msg::Installed(_) | Msg::Startup(_)) {
            return;
        }
        match m {
            Msg::Live(mut l) => {
                if let Some(g) = l.groups.take() {
                    self.groups = g;
                }
                for (q, v) in [(&mut self.ram, l.memory.load as f32), (&mut self.cpu, l.cpu)] {
                    q.push_back(v);
                    while q.len() > 121 {
                        q.pop_front();
                    }
                }
                self.live = *l;
                self.watch_dock();
                if self.page == Page::Perf && self.power_at.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                    self.power_at = Some(Instant::now());
                    jobs::power(&self.mail);
                }
            }
            Msg::Vitals(v) => {
                let keep = |q: &mut VecDeque<f32>, x: f32| {
                    q.push_back(x);
                    while q.len() > 121 {
                        q.pop_front();
                    }
                };
                self.gpu.resize(v.gpus.len(), VecDeque::new());
                for (q, g) in self.gpu.iter_mut().zip(&v.gpus) {
                    keep(q, g.load);
                }
                if let Some(d) = v.disk {
                    keep(&mut self.disk, d.2);
                }
                if let Some(n) = v.net {
                    keep(&mut self.net, n.0 as f32);
                }
                // A page left meanwhile no longer wants them.
                self.vitals = self.is_live().then_some(*v);
            }
            Msg::Optimized { freed, .. } if !self.shown => {
                self.optimizing = false;
                let text = if freed >= 30 * MB {
                    format!("Trả lại {} RAM", fmt::bytes(freed))
                } else {
                    "Không có ứng dụng nền phù hợp để thu gọn".to_owned()
                };
                self.notice = Some(Notice::new(text, String::new(), Page::Memory));
            }
            Msg::Optimized { freed, trimmed, closed } => {
                self.optimizing = false;
                let names: Vec<&str> = closed.iter().map(|c| c.name.as_str()).collect();
                let act = (!closed.is_empty()).then(|| ("Mở lại", ToastAct::Reopen(closed.iter().map(|c| c.target.clone()).collect())));
                // Below this it is measuring noise, so do not claim a gain.
                let back = freed >= 30 * MB;
                let text = match (back, closed.len()) {
                    (true, 0) => format!("RAM khả dụng tăng {} · thu gọn {trimmed} ứng dụng", fmt::bytes(freed)),
                    (true, 1) => format!("Trả lại {} RAM · đã đóng {}", fmt::bytes(freed), names[0]),
                    (true, n) => format!("Trả lại {} RAM · đã đóng {n} app", fmt::bytes(freed)),
                    (false, 0) if trimmed == 0 => "Không có ứng dụng nền phù hợp để thu gọn".to_owned(),
                    (false, 0) => "Đã thu gọn, RAM gần như không đổi".to_owned(),
                    (false, n) => format!("Đã đóng {n} app"),
                };
                self.say(text, true, act);
            }
            Msg::Closed { done, failed, freed } => {
                self.closing = false;
                self.spared.clear();
                let act = (!done.is_empty()).then(|| ("Mở lại", ToastAct::Reopen(done.iter().map(|c| c.target.clone()).collect())));
                let what = if done.len() == 1 { done[0].name.clone() } else { format!("{} app", done.len()) };
                let text = match (done.is_empty(), failed) {
                    (true, _) => "App chưa đóng, có thể đang hỏi lưu file".to_owned(),
                    (false, 0) if freed >= 20 * MB => format!("Đã đóng {what} · trả lại {}", fmt::bytes(freed)),
                    (false, 0) => format!("Đã đóng {what}"),
                    (false, n) => format!("Đã đóng {what}, còn {n} app chưa đóng"),
                };
                self.say(text, failed == 0, act);
            }
            Msg::Junk(id, t) => {
                self.junk.insert(id, t);
            }
            Msg::Cleaned { bytes, declined } => {
                self.cleaning = false;
                let text = match (bytes >= MB, declined) {
                    (true, false) => format!("Đã dọn {}", fmt::bytes(bytes)),
                    (true, true) => format!("Đã dọn {}, bỏ qua phần cần quyền quản trị", fmt::bytes(bytes)),
                    (false, true) => "Chưa dọn vì chưa được cấp quyền".to_owned(),
                    (false, false) => "Không còn gì để dọn".to_owned(),
                };
                self.say(text, !declined, None);
            }
            Msg::Growth(g) => {
                self.growth = Some(g);
                self.compare_drive();
            }
            Msg::Spares(token, v) => {
                if !self.comparing.as_ref().is_some_and(|t| Arc::ptr_eq(t, &token)) {
                    return;
                }
                self.comparing = None;
                self.big_on.clear();
                self.spares = v;
                self.refresh_growth();
            }
            Msg::ScanEnded => self.scan = None,
            Msg::Notice(n) if !self.shown => self.notice = Some(n),
            Msg::Notice(_) => {}
            Msg::Mess(root, n) => {
                // Folders of chat apps show up on their own once they are messy.
                if !self.sort.roots.contains(&root) && files::chat_of(&root).is_some() {
                    self.sort.roots.push(root.clone());
                }
                self.mess.insert(root, n);
            }
            Msg::Analysed(root, job) => {
                if self.sort.roots.get(self.sort.at) == Some(&root) {
                    self.sort.reading = None;
                    self.sort.failed = job.is_none();
                    self.sort.job = job;
                    self.sort.made = Some(Instant::now());
                    // Start with the first pile that holds something.
                    self.sort.tab = self.sort.job.as_ref().map_or(0, |j| {
                        let has = |f: fn(&Action) -> bool| j.plan.decisions.iter().any(|d| f(&d.action));
                        if has(|a| *a == Action::Move) {
                            0
                        } else if has(|a| matches!(a, Action::Trash(_))) {
                            1
                        } else {
                            2 * has(|a| matches!(a, Action::Review(_))) as usize
                        }
                    });
                }
            }
            Msg::Sorted(o) => {
                self.sort.running = false;
                let mut parts = Vec::new();
                if o.moved > 0 {
                    parts.push(format!("xếp {} mục", fmt::count(o.moved)));
                }
                if o.trashed > 0 {
                    parts.push(format!("bỏ {} ({})", fmt::count(o.trashed), fmt::bytes(o.freed)));
                }
                let mut text = if parts.is_empty() { "Chưa có gì thay đổi".to_owned() } else { format!("Đã {}", parts.join(", ")) };
                text.push_str(&o.aside());
                let act = (o.id != 0).then_some(("Hoàn tác", ToastAct::Undo(o.id)));
                self.say(text, o.moved + o.trashed > 0, act);
                if self.shown {
                    self.analyse();
                } else {
                    self.sort.job = None;
                }
            }
            Msg::AutoSorted(root, n) => {
                let name = root.rsplit('\\').next().unwrap_or(&root).to_owned();
                self.notice = Some(Notice::new("Đã xếp gọn".into(), format!("{n} file trong {name}"), Page::Sort));
            }
            Msg::Undone(good, bad) => {
                self.sheet = None;
                let text = match (good, bad) {
                    (0, 0) => "Không còn gì để hoàn tác".to_owned(),
                    (g, 0) => format!("Đã đưa {} mục về chỗ cũ", fmt::count(g)),
                    (g, b) => format!("Đã đưa về {g} mục, {b} mục không khôi phục được"),
                };
                self.say(text, bad == 0, None);
                jobs::count_mess(&self.mail, self.sort.roots.clone());
                if self.page == Page::Sort {
                    self.analyse();
                }
            }
            Msg::History(h) => self.history = h,
            Msg::Installed(v) => self.programs = Some(v),
            Msg::Startup(v) => self.startup = Some(v),
            Msg::StartupFailed(n) => self.say(format!("Chưa đổi được {n}"), false, None),
            Msg::Power(p) => self.power = Some(p),
            Msg::Dock(exe, state, made) => {
                let d = &mut self.dock;
                (d.known, d.starting, d.exe) = (true, false, exe);
                // Asked before the last change was made: its switches would jump back.
                if made == d.made {
                    d.state = state;
                }
            }
            Msg::DockRefused(end) => {
                self.dock.asked = None;
                if let Some(why) = end.complaint() {
                    self.say(why, false, None);
                }
            }
            Msg::Icon(k, Some(p)) => self.pictures.push((k, p)),
            Msg::Icon(..) => {}
            Msg::Folder(p) => {
                if !organizer::is_allowed(&p) {
                    self.say("Thư mục này không nên sắp xếp", false, None);
                } else if let Some(i) = self.sort.roots.iter().position(|r| r.eq_ignore_ascii_case(&p)) {
                    self.sort.at = i;
                    self.analyse();
                } else {
                    self.sort.roots.push(p.clone());
                    self.sort.at = self.sort.roots.len() - 1;
                    self.change(|s| s.folders.push(p));
                    self.analyse();
                }
            }
            Msg::Trashed(v) => {
                self.trashing = false;
                let (mut n, mut bytes) = (0, 0);
                let total = v.len();
                for (p, size, ok) in v {
                    if ok {
                        n += 1;
                        bytes += size;
                        if let Some(g) = &mut self.growth {
                            g.forget(&p);
                        }
                        // Without its twin, the other copy is the only one left.
                        self.spares.retain(|s| s.path != p && s.kept != p);
                    }
                }
                if let Some(g) = self.growth.as_ref().filter(|_| n > 0) {
                    jobs::save_growth(g);
                }
                if n > 0 && self.comparing.is_some() {
                    self.compare_drive();
                } else {
                    self.refresh_growth();
                }
                let text = if n == 0 {
                    "Đã giữ lại vì file thay đổi, đang mở hoặc không thể vào Thùng rác".to_owned()
                } else if n < total {
                    format!("Đã bỏ {n}/{total} mục vào Thùng rác")
                } else {
                    format!("Đã bỏ {} vào Thùng rác", fmt::bytes(bytes))
                };
                self.say(text, n > 0, None);
            }
        }
    }

    // ---- frame -----------------------------------------------------------------------

    pub fn is_dark(&self, system_dark: bool) -> bool {
        match self.set.look {
            Look::Auto => system_dark,
            Look::Light => false,
            Look::Dark => true,
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        if let Some(s) = &mut self.setup {
            self.leave |= s.draw(ui);
            return;
        }
        for (k, p) in self.pictures.drain(..) {
            ui.g.add_image(&k, &p);
        }
        for k in ui.i.keys.clone() {
            match k {
                crate::ui::Key::Page(n) => {
                    if let Some(p) = Page::ALL.get(n) {
                        self.go(*p);
                    }
                }
                crate::ui::Key::Refresh if !self.demo => self.refresh(),
                _ => {}
            }
        }
        let mut body = ui.area;
        let rail = body.left(92.0);
        self.rail(ui, rail);

        body.skip(44.0);
        body.end(22.0);
        // Very wide windows keep lines short enough to read across.
        let w = (body.w - 34.0).min(1180.0);
        let body = Rect { x: body.x + 6.0 + (body.w - 34.0 - w) / 2.0, w, ..body };
        // New pages rise into place.
        let age = self.entered.elapsed().as_secs_f32();
        let t = if ui.m.still { 1.0 } else { (age / 0.2).min(1.0) };
        let ease = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
        if t < 1.0 {
            ui.again();
        }
        ui.g.fade = ease;
        let body = body.shift(0.0, (1.0 - ease) * 10.0);
        pages::draw(self, ui, body);
        ui.g.fade = 1.0;
        self.draw_sheet(ui);
        self.draw_toast(ui);
        let want = std::mem::take(&mut ui.m.want);
        if !want.is_empty() && !self.demo {
            jobs::pictures(&self.mail, want);
        }
    }

    fn rail(&mut self, ui: &mut Ui, r: Rect) {
        let accent = ui.t.accent;
        let mut c = r.pad(8.0, 0.0);
        c.skip(18.0);
        logo(ui, c.top(30.0).middle(30.0, 30.0));
        c.skip(18.0);
        let step = ((r.h - 66.0 - 70.0) / 8.0).clamp(50.0, 64.0);
        let slot = |p: Page| -> Rect {
            if p == Page::Settings {
                Rect::new(c.x, r.bottom() - 66.0, c.w, 58.0)
            } else {
                Rect::new(c.x, c.y + p as usize as f32 * step, c.w, 58.0)
            }
        };
        let y = ui.anim(id("rail"), slot(self.page).y, 20.0);
        let soft = ui.t.accent_soft;
        ui.g.fill(Rect::new(r.x + r.w / 2.0 - 27.0, y + 3.0, 54.0, 31.0), 15.5, soft);
        for p in Page::ALL {
            let b = slot(p);
            let me = id(("rail", p as usize));
            let q = ui.touch(me, b);
            let on = p == self.page;
            let h = ui.anim(
                me ^ 1,
                if on {
                    1.0
                } else if q.hover {
                    0.7
                } else {
                    0.0
                },
                20.0,
            );
            let base = if on { ui.t.accent } else { ui.t.text };
            let color = ui.t.muted.mix(base, h);
            ui.icon(p.icon(), Rect::new(b.x, b.y + 3.0, b.w, 31.0), 22.0, color);
            ui.text_mid(p.label(), Font::Tiny, Rect::new(b.x - 6.0, b.y + 37.0, b.w + 12.0, 16.0), color);
            if q.focus {
                ui.g.stroke(b, 12.0, accent, 2.0);
            }
            // A quiet dot where something waits.
            let badge = match p {
                Page::Background => self.groups.iter().any(|g| g.verdict == Verdict::Unneeded),
                _ => false,
            };
            if badge && !on {
                let warn = ui.t.warn;
                ui.g.dot(b.x + b.w / 2.0 + 13.0, b.y + 9.0, 3.0, warn);
            }
            if q.click {
                self.go(p);
            }
        }
    }

    fn draw_toast(&mut self, ui: &mut Ui) {
        let Some(t) = &self.toast else { return };
        let life = if t.act.is_some() { 9.0 } else { 4.5 };
        let age = t.born.elapsed().as_secs_f32();
        if age > life {
            self.toast = None;
            return;
        }
        let show = if ui.m.still { 1.0 } else { ((age / 0.18).min(1.0)).min((life - age) / 0.25).clamp(0.0, 1.0) };
        if show < 1.0 {
            ui.again();
        }
        ui.wake_in((((life - 0.25 - age).max(0.02)) * 1000.0) as u32);
        let (bg, fg, act) = if ui.t.dark {
            (ui.t.line.mix(ui.t.text, 0.1), ui.t.text, ui.t.accent)
        } else {
            (ui.t.text, ui.t.surface, Color::hex(0x7FD9C2))
        };
        let label = t.act.as_ref().map(|a| a.0);
        let act_w = label.map_or(0.0, |l| ui.g.width(l, Font::Strong) + 28.0);
        let w = (ui.g.width(&t.text, Font::Body) + 62.0 + act_w).min(ui.area.w - 120.0);
        let mid = 92.0 + (ui.area.w - 92.0) / 2.0;
        let r = Rect::new(mid - w / 2.0, ui.area.h - 66.0 + (1.0 - show) * 14.0, w, 44.0);
        ui.g.fade = show;
        ui.g.fill(r, 14.0, bg);
        let mut c = r.pad(16.0, 0.0);
        let at = c.left(18.0);
        let (i, tint) = if t.good { (Icon::Check, act) } else { (Icon::Warn, Color::hex(0xF0B678)) };
        ui.icon(i, at, 18.0, tint);
        c.left(10.0);
        let mut hit = false;
        if let Some(l) = label {
            let b = Rect { w: act_w, ..c.tail(act_w - 8.0) }.pad(0.0, 5.0);
            let me = id("toast");
            let layer = ui.layer;
            ui.layer = 1;
            let q = ui.touch(me, b);
            ui.layer = layer;
            let h = ui.anim(me ^ 1, if q.hover { 1.0 } else { 0.0 }, 20.0);
            ui.g.fill(b, 9.0, act.alpha(0.1 + 0.1 * h));
            ui.text_mid(l, Font::Strong, b, act);
            hit = q.click;
            c.tail(10.0);
        }
        let text = t.text.clone();
        ui.g.text(&text, Font::Body, Rect { w: c.w + 4.0, ..c }, fg, Align::Left);
        ui.g.fade = 1.0;
        if hit {
            match self.toast.take().and_then(|t| t.act).map(|a| a.1) {
                Some(ToastAct::Undo(id)) => jobs::undo(&self.mail, id),
                Some(ToastAct::Reopen(v)) => jobs::open(&self.mail, v),
                None => {}
            }
        }
    }

    fn draw_sheet(&mut self, ui: &mut Ui) {
        let Some(sheet) = self.sheet.take() else { return };
        ui.block_below(crate::ui::ctx::LAYER_SHEET);
        ui.layer = crate::ui::ctx::LAYER_SHEET;
        let show = ui.anim_from(id("sheet"), 0.0, 1.0, 18.0);
        let scrim = ui.t.scrim;
        ui.g.fade = show;
        ui.g.fill(ui.area, 0.0, scrim);
        let (w, h) = match &sheet {
            Sheet::History => (520.0, (98.0 + self.history.len().max(2) as f32 * 56.0).min(ui.area.h - 96.0).min(500.0)),
            Sheet::Trash { .. } | Sheet::Restart => (420.0, 212.0),
        };
        let r = ui.area.middle(w, h).shift(0.0, (1.0 - show) * 14.0);
        let (bg, line, hair) = (ui.t.surface, ui.t.line, ui.g.hair());
        ui.g.fill(r, 18.0, bg);
        ui.g.stroke(r, 18.0, line, hair);
        let outside = ui.i.pressed && ui.i.mouse.is_some_and(|p| !r.contains(p)) && show > 0.6;
        let mut open = !(outside || ui.take_key(crate::ui::Key::Escape));
        match &sheet {
            Sheet::History => open &= pages::history(self, ui, r.inset(22.0)),
            Sheet::Trash { title, detail, items, spares } => match ask(ui, r, Icon::Trash, title, detail, "Vào Thùng rác", "Để lại")
            {
                Some(true) => {
                    self.trashing = true;
                    jobs::trash(&self.mail, items.clone(), spares.clone());
                    open = false;
                }
                Some(false) => open = false,
                None => {}
            },
            Sheet::Restart => {
                match ask(ui, r, Icon::Power, "Khởi động lại máy?", "Nhớ lưu việc đang làm trước", "Khởi động lại", "Để sau")
                {
                    Some(true) => {
                        jobs::restart(&self.mail);
                        open = false;
                    }
                    Some(false) => open = false,
                    None => {}
                }
            }
        }
        ui.g.fade = 1.0;
        ui.layer = 0;
        if open && self.sheet.is_none() {
            self.sheet = Some(sheet);
        } else if !open {
            ui.again();
        }
    }
}

/// The app's own mark, the same in light and dark.
fn logo(ui: &mut Ui, r: Rect) {
    const GREEN: Color = Color::hex(0x128C71);
    ui.g.fill(r, r.w * 0.27, GREEN);
    let (x, y) = r.center();
    ui.g.icon(Icon::Drop, x, y, r.w * 0.8, Color::WHITE, 0.0);
    if r.w >= 28.0 {
        ui.g.icon(Icon::Shine, x, y, r.w * 0.8, GREEN, r.w * 0.045);
    }
}

/// Short question with a way out. Some(true) means go ahead.
fn ask(ui: &mut Ui, r: Rect, icon: Icon, title: &str, detail: &str, yes: &str, no: &str) -> Option<bool> {
    let mut c = r.inset(24.0);
    let tone = if icon == Icon::Trash { Tone::Danger } else { Tone::Accent };
    ui.badge(icon, c.top(40.0).left(40.0), tone);
    c.skip(14.0);
    let (text, muted) = (ui.t.text, ui.t.muted);
    ui.text(title, Font::Head, c.top(22.0), text);
    c.skip(2.0);
    ui.text(detail, Font::Small, c.top(20.0), muted);
    let mut b = c.end(38.0);
    let w = ui.button_width(yes, None);
    let kind = if icon == Icon::Trash { Kind::Danger } else { Kind::Primary };
    let go = ui.button(id("sheet yes"), b.tail(w), yes, None, kind);
    b.tail(10.0);
    let w = ui.button_width(no, None);
    let back = ui.button(id("sheet no"), b.tail(w), no, None, Kind::Quiet);
    if go {
        Some(true)
    } else if back {
        Some(false)
    } else {
        None
    }
}

/// Is a drive nearly full?
pub fn is_tight(free: u64, total: u64) -> bool {
    free < 8 * GB || free * 10 < total
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn pages_are_found_by_name_and_old_names_still_lead_somewhere() {
        assert_eq!(Page::from_name("dock"), Some((Page::Dock, None)));
        assert_eq!(Page::from_name("space:2"), Some((Page::Space, Some(2))));
        assert_eq!(Page::from_name("power"), Some((Page::Perf, Some(1))), "battery and power moved in with the live figures");
        assert_eq!(Page::from_name("nowhere"), None);
    }
}
