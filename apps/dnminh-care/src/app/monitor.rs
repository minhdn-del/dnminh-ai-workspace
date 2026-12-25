//! The quiet companion: watches memory and background apps, and acts by the user's settings.
//!
//! Hidden, it wakes once a minute and when another app comes to the front.

use super::jobs;
use super::mail::{Closed, Live, Mail, Msg, Notice};
use super::state;
use super::Page;
use crate::core::apps::{Group, Hog, HogWatch, LeakWatch};
use crate::core::boot::{self, Boot, Cost};
use crate::core::relief::{self, PressureGate};
use crate::core::settings::Settings;
use crate::core::settle::Settle;
use crate::core::watch::Pressure;
use crate::sys::memory::{self, Memory};
use crate::sys::process::{self, Sampler};
use crate::sys::usage::Usage;
use crate::sys::{battery, desktop, disk, now, ticks_to_unix, Com};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{FILETIME, HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThreadId, GetSystemTimes};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Cmd {
    /// Window shown or hidden.
    Visible(bool),
    /// The open page lists processes.
    Detail(bool),
    Settings(Box<Settings>),
    /// Hand back idle memory without terminating applications.
    Optimize,
    /// Close these apps by key.
    Close(Vec<String>),
    /// Hand back the memory of one app.
    Trim(String),
    Quit,
}

pub struct Handle {
    tx: Sender<Cmd>,
    thread: u32,
    join: Option<JoinHandle<()>>,
}

impl Handle {
    pub fn send(&self, c: Cmd) {
        if self.tx.send(c).is_ok() {
            // SAFETY: a plain thread message; it only wakes the loop.
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// Undoes low-power marks and saves before the process ends.
    pub fn quit(&mut self) {
        self.send(Cmd::Quit);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

pub fn start(mail: Mail, set: Settings) -> Handle {
    let (tx, rx) = channel();
    let (id_tx, id_rx) = channel();
    let join = std::thread::Builder::new()
        .name("monitor".into())
        .spawn(move || {
            // SAFETY: creates this thread's message queue before anyone posts to it.
            unsafe {
                let _ = PeekMessageW(&mut MSG::default(), None, WM_USER, WM_USER, PM_NOREMOVE);
                let _ = id_tx.send(GetCurrentThreadId());
            }
            Monitor::new(mail, set).run(rx);
        })
        .expect("monitor thread");
    Handle { tx, thread: id_rx.recv().unwrap_or(0), join: Some(join) }
}

thread_local! {
    /// Processes that came to the front since the loop last looked.
    static FRONT: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn on_front(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    FRONT.with(|f| f.borrow_mut().push(desktop::pid_of(h)));
}

struct Cpu(Option<(u64, u64)>);
impl Cpu {
    /// Percent of the machine in use since the last call.
    fn read(&mut self) -> f32 {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // SAFETY: valid out pointers.
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return 0.0;
        }
        let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        // Kernel time already includes idle time.
        let (idle, all) = (n(idle), n(kernel) + n(user));
        let r = match self.0 {
            Some((i, a)) if all > a => (1.0 - (idle - i.min(idle)) as f32 / (all - a) as f32) * 100.0,
            _ => 0.0,
        };
        self.0 = Some((idle, all));
        r.clamp(0.0, 100.0)
    }
}

/// Is a game or presentation filling the screen?
fn is_full_screen() -> bool {
    // SAFETY: no arguments.
    matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_BUSY))
}

struct Monitor {
    mail: Mail,
    set: Settings,
    visible: bool,
    detail: bool,
    sampler: Sampler,
    usage: Usage,
    cpu: Cpu,
    groups: Arc<Vec<Group>>,
    /// Which app a process belongs to.
    owner: HashMap<u32, String>,
    eco: HashMap<String, HashSet<(u32, u64)>>,
    leaks: HashMap<String, LeakWatch>,
    hogs: HashMap<String, HogWatch>,
    cores: u32,
    pressure: Pressure,
    /// The desktop came up moments ago: when, and until when to watch what starts with it.
    boot: Option<(u64, Instant)>,
    boot_checked: bool,
    front: Option<(String, Instant)>,
    drives: Vec<disk::Drive>,
    started: Instant,
    next_quick: Instant,
    next_full: Instant,
    next_drives: Instant,
    next_save: Instant,
    /// When to look for something worth a notification.
    next_look: Instant,
    /// Memory that is on its way back.
    gain: Option<Gain>,
    /// When idle memory may be handed back without being asked again.
    next_auto: Instant,
    gate: PressureGate,
    last_relief: HashMap<String, Instant>,
    last_minute: Option<u32>,
    last_trim: Option<Instant>,
    /// Day number and bytes handed back automatically on it.
    freed: (i64, u64),
}

/// What to do once it is known how much came back.
enum Then {
    Optimized {
        trimmed: usize,
        closed: Vec<Closed>,
    },
    Closed {
        done: Vec<Closed>,
        failed: usize,
    },
    /// Nobody asked; just count it.
    Auto,
}

struct Gain {
    settle: Settle,
    began: Instant,
    next: Instant,
    then: Then,
}

impl Monitor {
    fn new(mail: Mail, set: Settings) -> Monitor {
        let t = Instant::now();
        Monitor {
            mail,
            set,
            visible: false,
            detail: false,
            sampler: Sampler::new(),
            usage: Usage::default(),
            cpu: Cpu(None),
            groups: Arc::default(),
            owner: HashMap::new(),
            eco: HashMap::new(),
            leaks: HashMap::new(),
            hogs: HashMap::new(),
            cores: std::thread::available_parallelism().map_or(4, |n| n.get() as u32),
            pressure: Pressure::default(),
            boot: None,
            boot_checked: false,
            front: None,
            drives: Vec::new(),
            started: t,
            next_quick: t,
            next_full: t,
            next_drives: t,
            next_save: t + Duration::from_secs(300),
            next_look: t + Duration::from_secs(180),
            gain: None,
            next_auto: t,
            gate: PressureGate::default(),
            last_relief: HashMap::new(),
            last_minute: None,
            last_trim: None,
            freed: (0, 0),
        }
    }

    fn run(mut self, rx: Receiver<Cmd>) {
        let _com = Com::new();
        self.usage = Usage::load();
        let st = state::load();
        self.freed = (st.freed_day, st.freed);
        self.pressure = st.pressure;
        self.cpu.read();
        // SAFETY: the callback only touches this thread's own queue; unhooked below.
        let hook =
            unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_front), 0, 0, WINEVENT_OUTOFCONTEXT) };
        if let Some(p) = desktop::foreground_pid() {
            FRONT.with(|f| f.borrow_mut().push(p));
        }
        let low = memory::low_signal();
        let mut rearm = Instant::now();
        'main: loop {
            let mut until = if self.visible { self.next_quick.min(self.next_full) } else { self.next_full };
            if let Some(g) = &self.gain {
                until = until.min(g.next);
            }
            let ms = until.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32;
            // A low-memory signal stays set until recovery. Never spin on a signalled handle.
            let watches = low
                .as_ref()
                .filter(|_| self.set.auto_ram && self.gain.is_none() && Instant::now() >= self.next_auto.max(rearm))
                .map(|h| std::slice::from_ref(&h.0));
            // SAFETY: the handle lives across the wait; pumping keeps COM and the hook alive.
            let urgent;
            unsafe {
                let result = MsgWaitForMultipleObjectsEx(watches, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                urgent = watches.is_some() && result == windows::Win32::Foundation::WAIT_OBJECT_0;
                if urgent {
                    rearm = Instant::now() + Duration::from_secs(60);
                    self.next_full = Instant::now();
                }
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            while let Ok(c) = rx.try_recv() {
                if matches!(c, Cmd::Quit) {
                    break 'main;
                }
                self.command(c);
            }
            for pid in FRONT.with(|f| std::mem::take(&mut *f.borrow_mut())) {
                self.came_to_front(pid);
            }
            let t = Instant::now();
            if self.gain.as_ref().is_some_and(|g| t >= g.next) {
                self.measure();
            }
            if t >= self.next_full {
                self.full(urgent);
            } else if self.visible && t >= self.next_quick {
                self.quick(None);
            }
            if t >= self.next_save {
                self.next_save = t + Duration::from_secs(600);
                self.save();
            }
        }
        if !hook.is_invalid() {
            // SAFETY: created above on this thread.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        self.eco_off();
        self.leave_front();
        self.save();
    }

    fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Visible(v) => {
                self.visible = v;
                self.last_trim = None;
                self.next_full = Instant::now();
                self.next_quick = self.next_full;
                if v {
                    self.cpu.read();
                }
            }
            Cmd::Detail(d) => {
                self.detail = d;
                if d {
                    self.next_full = Instant::now();
                }
            }
            Cmd::Settings(s) => {
                if s.ram_limit != self.set.ram_limit || s.auto_ram != self.set.auto_ram {
                    self.gate = PressureGate::default();
                }
                self.set = *s;
                if !self.set.eco {
                    self.eco_off();
                }
                self.next_full = Instant::now();
            }
            Cmd::Optimize => self.optimize(),
            Cmd::Close(keys) => {
                // The list on screen may be seconds old; an app opened since then is only asked.
                self.sample();
                let before = memory::read();
                let (done, failed) = self.close(&keys);
                self.follow(Settle::after_closing(before.available), Then::Closed { done, failed });
            }
            Cmd::Trim(key) => {
                self.sample();
                self.optimize_idle(Some(&key));
            }
            Cmd::Quit => {}
        }
    }

    /// Writes down what was learned since the last time.
    fn save(&mut self) {
        self.usage.save();
        let p = self.pressure.clone();
        state::update(|s| s.pressure = p);
    }

    fn sample(&mut self) {
        let (set, usage, t) = (&self.set, &self.usage, now());
        let g = self.sampler.groups(&|k| set.is_kept(k), &|k| usage.unused(k, t));
        self.owner = g.iter().flat_map(|g| g.pids.iter().map(|p| (p.0, g.key.clone()))).collect();
        self.groups = Arc::new(g);
    }

    fn quick(&mut self, groups: Option<Arc<Vec<Group>>>) {
        let t = Instant::now();
        self.next_quick = t + Duration::from_millis(1000);
        if t >= self.next_drives {
            self.next_drives = t + Duration::from_secs(10);
            self.drives = disk::drives();
        }
        let leak = self.leaks.iter().filter_map(|(k, w)| Some((k, w.leaking()?))).max_by_key(|x| x.1).and_then(|(k, n)| {
            let g = self.groups.iter().find(|g| g.key == *k && !g.kept && !g.is_windows())?;
            Some((g.name.clone(), k.clone(), n))
        });
        self.mail.send(Msg::Live(Box::new(Live {
            memory: memory::read(),
            cpu: self.cpu.read(),
            battery: battery::quick(),
            drives: self.drives.clone(),
            groups,
            leak,
            hog: self.hog(),
            short: self.pressure.share(now() / 86_400),
            freed_today: if self.freed.0 == now() / 86_400 { self.freed.1 } else { 0 },
            eco: Arc::new(self.eco.keys().cloned().collect()),
        })));
    }

    fn full(&mut self, urgent: bool) {
        let every = match (self.visible, self.detail) {
            (true, true) => 2,
            (true, false) => 6,
            _ => 60,
        };
        self.next_full = Instant::now() + Duration::from_secs(every);
        self.sample();
        // With a window, or kept on purpose, it is no longer anyone's surprise.
        self.hogs.retain(|k, _| self.groups.iter().any(|g| g.key == *k && g.is_unseen()));
        for g in self.groups.iter().filter(|g| g.is_unseen()) {
            self.hogs.entry(g.key.clone()).or_default().add(g.stray_cpu);
        }
        self.watch_startup();
        let mem = memory::read();
        let minute = (self.started.elapsed().as_secs() / 60) as u32;
        if self.last_minute != Some(minute) {
            self.last_minute = Some(minute);
            let alive: HashSet<&str> = self.groups.iter().map(|g| g.key.as_str()).collect();
            self.leaks.retain(|k, _| alive.contains(k.as_str()));
            for g in self.groups.iter().filter(|g| g.memory > 100 << 20) {
                self.leaks.entry(g.key.clone()).or_default().push(minute, g.memory);
            }
            for w in self.hogs.values_mut() {
                w.close(minute, self.cores);
            }
            // Only time with someone at the machine says how it feels to use.
            if desktop::idle_seconds() < 300 {
                self.pressure.note(now() / 86_400, mem.load);
            }
            self.warn_of_hog();
            self.chores();
        }
        self.auto_ram(&mem, urgent);
        self.eco();
        if self.visible {
            let g = self.groups.clone();
            self.quick(Some(g));
        } else if self.last_trim.is_none_or(|t| t.elapsed() > Duration::from_secs(900)) {
            // Nobody is looking: hand back what the window needed.
            self.last_trim = Some(Instant::now());
            memory::trim_self();
        }
    }

    // ---- startup ---------------------------------------------------------------------

    /// Adds up what each app cost in the first minutes after the desktop came up.
    fn watch_startup(&mut self) {
        if !self.boot_checked {
            self.boot_checked = true;
            // Opened long after signing in, there is nothing left to tell apart.
            let fresh = std::env::var("DNMINH_CARE_SIGNED_IN").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
            self.boot = self.sampler.shell_born().and_then(|born| {
                let age = now() - ticks_to_unix(born);
                (0..=fresh).contains(&age).then(|| (born, Instant::now() + Duration::from_secs((boot::WATCH - age).max(0) as u64)))
            });
        }
        let Some((born, due)) = self.boot else { return };
        if Instant::now() < due {
            self.next_full = self.next_full.min(due);
            return;
        }
        self.boot = None;
        let mut costs = Vec::new();
        for g in self.groups.iter().filter(|g| !g.is_windows() && !g.path.is_empty()) {
            // What ran before the desktop was not started by a startup entry.
            let spent = g.pids.iter().filter(|p| p.1 >= born).filter_map(|p| self.sampler.spent(p.0, p.1));
            let (cpu, io) = spent.fold((0u64, 0u64), |a, s| (a.0 + s.0, a.1 + s.1));
            if cpu > 0 || io > 0 {
                costs.push(Cost { path: g.path.to_lowercase(), cpu: cpu.min(u32::MAX as u64) as u32, io });
            }
        }
        // Nothing new since the desktop came up: it was only restarted.
        let seen = Boot::new(now(), costs);
        if !seen.costs.is_empty() {
            state::update(|s| s.boot = seen);
        }
    }

    // ---- processor -------------------------------------------------------------------

    /// The background app that has kept the processor busiest for a quarter of an hour or more.
    fn hog(&self) -> Option<Hog> {
        let worst = self.hogs.iter().filter_map(|(k, w)| Some((k, w.burning()?))).max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))?;
        let g = self.groups.iter().find(|g| g.key == *worst.0)?;
        Some(Hog { name: g.name.clone(), key: g.key.clone(), cpu: worst.1 .1, minutes: worst.1 .0 })
    }

    /// Says so once, to someone who is there and not looking at the list already.
    fn warn_of_hog(&mut self) {
        if !self.set.notify || self.visible || is_full_screen() || desktop::idle_seconds() >= 60 {
            return;
        }
        let Some(h) = self.hog() else { return };
        let (what, t) = (format!("cpu {}", h.key), now());
        if !state::load().said.rested(&what, t, 7) {
            return;
        }
        state::update(|s| s.said.note(&what, t));
        let title = format!("{} đang ngốn CPU", h.name);
        let text = format!("Chạy nền mà bận suốt {} phút, làm máy nóng và hao pin.", h.minutes);
        self.mail.send(Msg::Notice(Notice { tab: Some(0), ..Notice::new(title, text, Page::Background) }));
    }

    // ---- memory ----------------------------------------------------------------------

    fn trim_idle(&mut self, m: &Memory, asked: bool, only: Option<&str>) -> (usize, u64) {
        let budget = relief::budget(m.total, m.available, self.set.ram_limit, asked);
        let max_apps = if asked { 8 } else { 4 };
        let mut count = 0;
        let mut touched = 0u64;
        self.last_relief.retain(|_, t| t.elapsed().as_secs() < 1800);
        for g in relief::candidates(&self.groups, asked) {
            if only.is_some_and(|key| key != g.key) || self.last_relief.get(&g.key).is_some_and(|t| !asked || t.elapsed().as_secs() < 60) {
                continue;
            }
            if count >= max_apps || touched >= budget || count > 0 && memory::read().available >= m.available.saturating_add(budget) {
                break;
            }
            let mut recovered = 0u64;
            for &(pid, created) in &g.pids {
                if touched + recovered >= budget {
                    break;
                }
                // The foreground can change between sampling and the request.
                if desktop::foreground_pid().is_some_and(|fg| self.owner.get(&fg) == Some(&g.key)) {
                    break;
                }
                recovered += memory::trim_measured(pid, created).unwrap_or(0);
            }
            if recovered > 0 {
                self.last_relief.insert(g.key.clone(), Instant::now());
                count += 1;
                touched += recovered.min(g.memory);
            }
        }
        (count, touched)
    }

    fn follow(&mut self, settle: Settle, then: Then) {
        // A new request before the last one has settled: report what is known so far.
        if let Some(g) = self.gain.take() {
            self.report(g.then, g.settle.best());
        }
        let t = Instant::now();
        self.gain = Some(Gain { settle, began: t, next: t, then });
        self.next_full = t;
    }

    fn measure(&mut self) {
        let Some(mut g) = self.gain.take() else { return };
        match g.settle.look(g.began.elapsed().as_secs_f32(), memory::read().available) {
            Some(freed) => self.report(g.then, freed),
            None => {
                g.next = Instant::now() + Duration::from_millis(200);
                self.gain = Some(g);
            }
        }
    }

    fn report(&mut self, then: Then, freed: u64) {
        match then {
            Then::Optimized { trimmed, closed } => self.mail.send(Msg::Optimized { freed, trimmed, closed }),
            Then::Closed { done, failed } => self.mail.send(Msg::Closed { done, failed, freed }),
            Then::Auto => {
                // Where it hardly helps, the apps are left alone for longer.
                self.next_auto = Instant::now() + Duration::from_secs(if freed < 128 << 20 { 3600 } else { 600 });
                let day = now() / 86_400;
                self.freed = (day, freed + if self.freed.0 == day { self.freed.1 } else { 0 });
                let f = self.freed;
                state::update(|s| (s.freed_day, s.freed) = f);
            }
        }
        self.next_full = Instant::now();
    }

    fn auto_ram(&mut self, m: &Memory, urgent: bool) {
        if !self.set.auto_ram || m.total == 0 || self.gain.is_some() || Instant::now() < self.next_auto || is_full_screen() {
            self.gate = PressureGate::default();
            return;
        }
        if !self.gate.ready(self.started.elapsed().as_secs(), m.load, self.set.ram_limit, urgent) {
            if m.load >= self.set.ram_limit {
                self.next_full = self.next_full.min(Instant::now() + Duration::from_secs(15));
            }
            return;
        }
        self.gate = PressureGate::default();
        self.next_auto = Instant::now() + Duration::from_secs(60);
        let (count, cap) = self.trim_idle(m, false, None);
        if count > 0 {
            self.follow(Settle::after_trimming(m.available).capped(cap), Then::Auto);
        }
    }

    fn optimize(&mut self) {
        self.sample();
        self.optimize_idle(None);
    }

    fn optimize_idle(&mut self, only: Option<&str>) {
        let before = memory::read();
        let (trimmed, cap) = self.trim_idle(&before, true, only);
        let then = Then::Optimized { trimmed, closed: vec![] };
        if trimmed == 0 {
            self.report(then, 0);
        } else {
            self.next_auto = Instant::now() + Duration::from_secs(600);
            self.follow(Settle::after_trimming(before.available).capped(cap), then);
        }
    }

    fn close(&mut self, keys: &[String]) -> (Vec<Closed>, usize) {
        let list = self.groups.clone();
        let mut done = Vec::new();
        let mut failed = 0;
        for g in list.iter().filter(|g| keys.contains(&g.key) && g.can_close()) {
            // Apps with windows are only asked, so unsaved work gets its usual question.
            let force = g.state.is_background();
            if process::close(&g.pids, force) {
                let target = if g.package.is_empty() { g.path.clone() } else { format!(r"shell:AppsFolder\{}!App", g.package) };
                done.push(Closed { name: g.name.clone(), target });
                self.eco.remove(&g.key);
            } else {
                failed += 1;
            }
        }
        (done, failed)
    }

    // ---- low power -------------------------------------------------------------------

    fn eco(&mut self) {
        let list = self.groups.clone();
        let mut seen = HashSet::new();
        for g in list.iter() {
            if self.set.eco && g.can_eco() {
                seen.insert(g.key.clone());
                let had = self.eco.entry(g.key.clone()).or_default();
                had.retain(|p| g.pids.contains(p));
                for p in &g.pids {
                    if !had.contains(p) && memory::set_eco(p.0, p.1, true) {
                        had.insert(*p);
                    }
                }
            }
        }
        let gone: Vec<String> = self.eco.keys().filter(|k| !seen.contains(*k)).cloned().collect();
        for k in gone {
            self.eco_end(&k);
        }
        self.eco.retain(|_, v| !v.is_empty());
    }

    fn eco_end(&mut self, key: &str) {
        for p in self.eco.remove(key).into_iter().flatten() {
            memory::set_eco(p.0, p.1, false);
        }
    }

    fn eco_off(&mut self) {
        for k in self.eco.keys().cloned().collect::<Vec<_>>() {
            self.eco_end(&k);
        }
    }

    // ---- who is in front -------------------------------------------------------------

    fn came_to_front(&mut self, pid: u32) {
        self.leave_front();
        if pid == std::process::id() || pid == 0 {
            return;
        }
        let key = self.owner.get(&pid).cloned().or_else(|| process::key_of(pid));
        if let Some(k) = key {
            // Full speed again before the user notices.
            self.eco_end(&k);
            self.usage.touch(&k, 0, now());
            self.front = Some((k, Instant::now()));
        }
    }

    fn leave_front(&mut self) {
        if let Some((k, since)) = self.front.take() {
            self.usage.touch(&k, since.elapsed().as_secs() as i64, now());
        }
    }

    // ---- rare chores -----------------------------------------------------------------

    fn chores(&mut self) {
        let idle = desktop::idle_seconds();
        let plugged = battery::quick().is_none_or(|b| b.plugged);
        if idle >= 240 && plugged && jobs::scan_due(20) && !is_full_screen() {
            jobs::scan(&self.mail, true);
        }
        // A notification only helps someone who is there to see it.
        if self.set.notify && !self.visible && idle < 60 && Instant::now() >= self.next_look && !is_full_screen() {
            self.next_look = Instant::now() + Duration::from_secs(2 * 3600);
            self.last_trim = None;
            jobs::look_around(&self.mail, self.set.ignore_growth.clone());
        }
        if self.set.auto_sort && idle >= 120 && now() - state::load().auto_sorted > 7 * 86_400 {
            state::update(|s| s.auto_sorted = now());
            jobs::auto_sort(&self.mail, &self.set);
        }
    }
}
