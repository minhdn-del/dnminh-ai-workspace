//! Turns a raw process list into apps, and decides which background apps are worth closing.

use super::fmt::{DAY, MB};
use super::knowledge::{self, Role};
use std::collections::HashMap;

/// One process with everything the grouping needs already resolved.
#[derive(Clone, Debug, Default)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub session: u32,
    /// "chrome.exe"
    pub name: String,
    /// Full path, empty when Windows does not let us read it.
    pub path: String,
    /// File description, e.g. "Google Chrome".
    pub description: String,
    pub company: String,
    /// Package family name for Store apps.
    pub package: String,
    pub created: u64,
    pub memory: u64,
    /// Percent of the whole machine.
    pub cpu: f32,
    /// Bytes read and written per second.
    pub io: u64,
    pub foreground: bool,
    /// Has at least one window on the taskbar.
    pub window: bool,
    /// All of its windows are minimised.
    pub minimized: bool,
    pub audio: bool,
    pub microphone: bool,
    pub suspended: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum State {
    /// The window being used right now.
    Active,
    Calling,
    Playing,
    /// Has windows, but another app is in front.
    Open,
    Minimized,
    /// No window, but clearly busy.
    Working,
    /// No window and nothing going on.
    Idle,
    /// Frozen by Windows already.
    Suspended,
}

impl State {
    pub fn is_background(self) -> bool {
        matches!(self, State::Working | State::Idle | State::Suspended | State::Playing | State::Calling)
    }

    pub fn label(self) -> &'static str {
        match self {
            State::Active => "Đang dùng",
            State::Calling => "Đang gọi",
            State::Playing => "Đang phát",
            State::Open => "Đang mở",
            State::Minimized => "Thu nhỏ",
            State::Working => "Đang xử lý",
            State::Idle => "Chạy nền",
            State::Suspended => "Tạm dừng",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Verdict {
    /// Safe and worthwhile to close.
    Unneeded,
    /// Depends on the user.
    Optional,
    /// In use, or the user asked to keep it.
    Keep,
    /// Closing it would break something.
    Protected,
}

#[derive(Clone, Debug)]
pub struct Group {
    /// Stable identity across restarts: lowercase exe path or package family.
    pub key: String,
    pub name: String,
    pub company: String,
    /// Main executable, for the icon and for "open folder".
    pub path: String,
    pub package: String,
    pub pids: Vec<(u32, u64)>,
    pub memory: u64,
    pub cpu: f32,
    /// The part of `cpu` that nobody started from a window they still have open.
    pub stray_cpu: f32,
    pub io: u64,
    pub state: State,
    pub role: Option<Role>,
    pub verdict: Verdict,
    /// Seconds since this app was last in front, if ever seen.
    pub unused: Option<i64>,
    pub kept: bool,
}

impl Group {
    pub fn is_windows(&self) -> bool {
        self.key == WINDOWS_KEY
    }

    /// Can its memory be handed back without the user noticing? Unasked, only after a longer rest.
    pub fn can_trim(&self, asked: bool) -> bool {
        // A minimised editor may well be busy with an export.
        if self.kept || self.verdict == Verdict::Protected || self.memory < 24 * MB || is_at_work(self.cpu, self.io) {
            return false;
        }
        if !asked && self.works_quietly() {
            return false;
        }
        let rest = if asked { 60 } else { 240 };
        match self.state {
            State::Idle => true,
            State::Minimized => self.unused.is_none_or(|s| s > 3 * rest),
            State::Open => self.unused.is_some_and(|s| s > 15 * rest),
            _ => false,
        }
    }

    /// Fit for low-power mode while it sits in the background.
    pub fn can_eco(&self) -> bool {
        !self.kept && self.verdict != Verdict::Protected && self.state == State::Idle && !self.works_quietly()
    }

    /// A slowed-down VPN or sound mixer would be felt at once.
    fn works_quietly(&self) -> bool {
        self.role.is_some_and(Role::is_quiet_worker)
    }

    pub fn can_close(&self) -> bool {
        self.verdict != Verdict::Protected
    }

    /// Without a window, and nobody said to leave it alone: its work goes unseen.
    pub fn is_unseen(&self) -> bool {
        matches!(self.state, State::Working | State::Idle) && !self.kept && self.verdict != Verdict::Protected
    }
}

/// Clearly busy, by percent of the whole machine and bytes per second.
fn is_at_work(cpu: f32, io: u64) -> bool {
    cpu >= 2.0 || io >= 512 * 1024
}

pub const WINDOWS_KEY: &str = "windows";

pub struct Context<'a> {
    /// Windows folder in lowercase, e.g. `c:\windows`.
    pub windir: String,
    pub own_pid: u32,
    pub session: u32,
    pub kept: &'a dyn Fn(&str) -> bool,
    /// Seconds since an app key was last in front.
    pub unused: &'a dyn Fn(&str) -> Option<i64>,
}

fn stem_of(name: &str) -> String {
    let n = name.to_lowercase();
    n.strip_suffix(".exe").map(str::to_owned).unwrap_or(n)
}

/// Folder that belongs to one product, so its helper processes can be tied together.
pub fn install_root(path: &str) -> Option<String> {
    /// Folders that hold several unrelated products.
    const SHARED: &[&str] = &[
        "google",
        "microsoft",
        "adobe",
        "common files",
        "nvidia corporation",
        "amd",
        "intel",
        "apple",
        "coccoc",
        "microsoft office",
        "jetbrains",
        "packages",
        "programs",
        "temp",
        "hp",
        "dell",
        "lenovo",
        "asus",
        "acer",
    ];
    let p = path.to_lowercase();
    let parts: Vec<&str> = p.split('\\').collect();
    let at = |name: &str| parts.iter().position(|x| *x == name);
    let mut i = if let Some(i) = at("windowsapps") {
        i + 1
    } else if let Some(i) = at("appdata") {
        i + 2 // skip Local / Roaming / LocalLow
    } else if let Some(i) = at("program files").or_else(|| at("program files (x86)")).or_else(|| at("programdata")) {
        i + 1
    } else {
        // Portable app: its own folder.
        return (parts.len() >= 3).then(|| parts[..parts.len() - 1].join("\\"));
    };
    while i + 2 < parts.len() && SHARED.contains(&parts[i]) {
        i += 1;
    }
    (i + 1 < parts.len()).then(|| parts[..=i].join("\\"))
}

/// Groups processes into apps, largest first.
pub fn group(procs: &[Proc], cx: &Context) -> Vec<Group> {
    let by_pid: HashMap<u32, usize> = procs.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
    let paths: Vec<String> = procs.iter().map(|p| p.path.to_lowercase()).collect();
    let stems: Vec<String> = procs.iter().map(|p| stem_of(&p.name)).collect();
    let roots: Vec<Option<String>> = paths.iter().map(|p| install_root(p)).collect();
    let windir = format!("{}\\", cx.windir.trim_end_matches('\\'));

    let is_windows = |i: usize| -> bool {
        if !procs[i].package.is_empty() {
            return matches!(knowledge::lookup(&stems[i], &paths[i]), Some(k) if k.role == Role::System);
        }
        paths[i].starts_with(&windir)
            || paths[i].is_empty()
                && (procs[i].session != cx.session || knowledge::lookup(&stems[i], "").is_some_and(|k| k.role == Role::System))
    };
    // A recycled PID can make a child look older than its "parent".
    let parent = |i: usize| -> Option<usize> {
        let j = *by_pid.get(&procs[i].ppid)?;
        (j != i && procs[j].created <= procs[i].created).then_some(j)
    };

    // Which process represents the app each process belongs to.
    let mut leader = vec![0usize; procs.len()];
    for (i, slot) in leader.iter_mut().enumerate() {
        let mut at = i;
        for _ in 0..12 {
            let Some(up) = parent(at) else { break };
            let hosted = stems[at] == "msedgewebview2";
            let same_product = paths[at] == paths[up] && !paths[at].is_empty()
                || roots[at].is_some() && roots[at] == roots[up]
                || !procs[at].package.is_empty() && procs[at].package == procs[up].package;
            if is_windows(up) && !hosted || !(hosted || same_product) {
                break;
            }
            at = up;
        }
        *slot = at;
    }

    // Parts of one known product that no process ties together belong together too: a service and
    // the helpers Windows starts for it, as with Lenovo Vantage. The oldest speaks for all.
    let mut named: HashMap<usize, Option<&'static str>> = HashMap::new();
    let mut name_of = |l: usize| *named.entry(l).or_insert_with(|| knowledge::lookup(&stems[l], &paths[l]).and_then(|k| k.name));
    let mut eldest: HashMap<&'static str, usize> = HashMap::new();
    for (i, &l) in leader.iter().enumerate() {
        if procs[i].pid == 0 || is_windows(l) {
            continue;
        }
        if let Some(n) = name_of(l) {
            let e = eldest.entry(n).or_insert(l);
            if (procs[l].created, procs[l].pid) < (procs[*e].created, procs[*e].pid) {
                *e = l;
            }
        }
    }
    for l in leader.iter_mut() {
        if !is_windows(*l) {
            if let Some(e) = name_of(*l).and_then(|n| eldest.get(n)) {
                *l = *e;
            }
        }
    }

    // Started from a terminal or an editor that is still open: the user knows what it is doing.
    let watched: Vec<bool> = (0..procs.len())
        .map(|i| {
            let mut at = i;
            for _ in 0..12 {
                let Some(up) = parent(at) else { break };
                // Everything on the desktop descends from the shell.
                if procs[up].window && stems[up] != "explorer" {
                    return true;
                }
                at = up;
            }
            false
        })
        .collect();

    let mut map: HashMap<String, Vec<usize>> = HashMap::new();
    let mut lead_of: HashMap<String, usize> = HashMap::new();
    for i in 0..procs.len() {
        if procs[i].pid == 0 {
            continue;
        }
        let l = leader[i];
        let key = if is_windows(l) {
            WINDOWS_KEY.to_owned()
        } else if !procs[l].package.is_empty() {
            procs[l].package.to_lowercase()
        } else if !paths[l].is_empty() {
            paths[l].clone()
        } else {
            stems[l].clone()
        };
        let e = lead_of.entry(key.clone()).or_insert(l);
        if procs[l].created < procs[*e].created {
            *e = l;
        }
        map.entry(key).or_default().push(i);
    }

    let mut out: Vec<Group> = map
        .into_iter()
        .map(|(key, members)| {
            let l = lead_of[&key];
            build(key, l, &members, procs, &stems, &paths, &watched, cx)
        })
        .collect();
    out.sort_by(|a, b| b.memory.cmp(&a.memory).then_with(|| a.name.cmp(&b.name)));
    out
}

#[allow(clippy::too_many_arguments)]
fn build(
    key: String,
    l: usize,
    members: &[usize],
    procs: &[Proc],
    stems: &[String],
    paths: &[String],
    watched: &[bool],
    cx: &Context,
) -> Group {
    let m = || members.iter().map(|&i| &procs[i]);
    let lead = &procs[l];
    let known = knowledge::lookup(&stems[l], &paths[l]);
    let is_win = key == WINDOWS_KEY;
    let role = if is_win { Some(Role::System) } else { known.map(|k| k.role).or_else(|| knowledge::guess(&stems[l], &lead.description)) };
    let name = if is_win {
        "Windows".to_owned()
    } else if let Some(n) = known.and_then(|k| k.name) {
        n.to_owned()
    } else {
        display_name(&lead.description, &lead.name)
    };

    let cpu: f32 = m().map(|p| p.cpu).sum();
    let io: u64 = m().map(|p| p.io).sum();
    let windows = m().filter(|p| p.window).count();
    let state = if m().any(|p| p.foreground) {
        State::Active
    } else if m().any(|p| p.microphone) {
        State::Calling
    } else if m().any(|p| p.audio) {
        State::Playing
    } else if windows > 0 {
        if m().filter(|p| p.window).all(|p| p.minimized) {
            State::Minimized
        } else {
            State::Open
        }
    } else if m().all(|p| p.suspended) {
        State::Suspended
    } else if is_at_work(cpu, io) {
        State::Working
    } else {
        State::Idle
    };

    let kept = (cx.kept)(&key);
    let unused = (cx.unused)(&key);
    let own = m().any(|p| p.pid == cx.own_pid);
    // Services run in session 0 and need an administrator to stop.
    let service = m().all(|p| p.session != cx.session);
    let verdict = if is_win || own || service || role.is_some_and(Role::is_protected) {
        Verdict::Protected
    } else if kept {
        Verdict::Keep
    } else {
        judge(state, role, unused)
    };

    Group {
        name,
        company: lead.company.clone(),
        path: lead.path.clone(),
        package: lead.package.clone(),
        pids: members.iter().map(|&i| (procs[i].pid, procs[i].created)).collect(),
        memory: m().map(|p| p.memory).sum(),
        cpu,
        stray_cpu: members.iter().filter(|&&i| !watched[i]).map(|&i| procs[i].cpu).sum(),
        io,
        state,
        role,
        verdict,
        unused,
        kept,
        key,
    }
}

/// The heart of "is this background app needed?".
pub fn judge(state: State, role: Option<Role>, unused: Option<i64>) -> Verdict {
    match state {
        State::Active | State::Calling | State::Playing | State::Open | State::Minimized => return Verdict::Keep,
        // Windows already froze it; closing gains nothing.
        State::Suspended => return Verdict::Optional,
        _ => {}
    }
    let dead = role.is_some_and(Role::is_dead_weight);
    if state == State::Working {
        // Busy updaters finish by themselves; do not interrupt.
        return Verdict::Optional;
    }
    if dead {
        return Verdict::Unneeded;
    }
    let forgotten = match role {
        Some(r) if r.is_quiet_worker() => return Verdict::Optional,
        // Chat and sync are kept for their notifications, so be patient. So too with the unknown.
        Some(Role::Chat | Role::Cloud | Role::Signer) | None => 14 * DAY,
        _ => 7 * DAY,
    };
    match unused {
        Some(s) if s > forgotten => Verdict::Unneeded,
        _ => Verdict::Optional,
    }
}

/// Cleans a file description into something short enough for a list.
pub fn display_name(description: &str, exe: &str) -> String {
    let d = description.trim().trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if d.is_empty() || d.len() > 60 || d.contains('\\') {
        let stem = exe.strip_suffix(".exe").or_else(|| exe.strip_suffix(".EXE")).unwrap_or(exe);
        let mut c = stem.chars();
        return match c.next() {
            Some(f) => f.to_uppercase().chain(c).collect(),
            None => "?".into(),
        };
    }
    d.replace("(R)", "").replace("(TM)", "").replace(['®', '™'], "").trim().to_owned()
}

/// Watches one app's memory over time and spots steady growth.
#[derive(Clone, Debug, Default)]
pub struct LeakWatch {
    /// (minutes, bytes), oldest first.
    points: Vec<(u32, u64)>,
}

impl LeakWatch {
    const KEEP: u32 = 6 * 60;

    pub fn push(&mut self, minute: u32, memory: u64) {
        self.points.push((minute, memory));
        self.points.retain(|p| p.0 + Self::KEEP >= minute);
    }

    /// Bytes gained when memory has only been climbing for two hours or more.
    pub fn leaking(&self) -> Option<u64> {
        let (first, last) = (self.points.first()?, self.points.last()?);
        if last.0 - first.0 < 120 || self.points.len() < 12 {
            return None;
        }
        // Compare eight equal slices: a leak rises in nearly all of them.
        let n = 8;
        let mean = |k: usize| {
            let (a, b) = (k * self.points.len() / n, (k + 1) * self.points.len() / n);
            let s = &self.points[a..b.max(a + 1)];
            s.iter().map(|p| p.1 as f64).sum::<f64>() / s.len() as f64
        };
        let m: Vec<f64> = (0..n).map(mean).collect();
        let rising = m.windows(2).filter(|w| w[1] > w[0] * 1.01).count();
        let gain = m[n - 1] - m[0];
        (rising >= n - 2 && gain > 400.0 * MB as f64 && m[n - 1] > m[0] * 1.5).then_some(gain as u64)
    }
}

/// A background app that keeps the processor busy: what to call it and how bad it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Hog {
    pub name: String,
    pub key: String,
    /// Percent of the whole machine, on average.
    pub cpu: f32,
    pub minutes: u32,
}

/// Watches the processor use of an app without a window and spots one that will not calm down.
#[derive(Clone, Copy, Debug, Default)]
pub struct HogWatch {
    /// The minute it was last seen at work, how many in a row, and the sum of their readings.
    last: u32,
    run: u32,
    sum: f32,
    /// Readings of the minute that is still going on.
    now: (f32, u32),
}

impl HogWatch {
    /// Long enough to rule out an update or a scan that finishes by itself.
    pub const MINUTES: u32 = 15;

    /// One reading, in percent of the whole machine. A minute may have one or many.
    pub fn add(&mut self, cpu: f32) {
        self.now = (self.now.0 + cpu, self.now.1 + 1);
    }

    /// Ends a minute on a machine with `cores` processors.
    pub fn close(&mut self, minute: u32, cores: u32) {
        let (sum, n) = std::mem::take(&mut self.now);
        if n > 0 {
            self.push(minute, sum / n as f32, cores);
        }
    }

    /// `cpu` in percent of the whole machine, which has `cores` processors.
    pub fn push(&mut self, minute: u32, cpu: f32, cores: u32) {
        // Half a processor flat out is what warms a laptop up and shortens its battery.
        let busy = cpu * cores.max(1) as f32 >= 50.0;
        if !busy {
            (self.run, self.sum) = (0, 0.0);
        } else if self.run > 0 && minute == self.last + 1 {
            self.run += 1;
            self.sum += cpu;
        } else if self.run == 0 || minute != self.last {
            // The first minute, or the first after the machine slept.
            (self.run, self.sum) = (1, cpu);
        }
        self.last = minute;
    }

    /// Minutes and average percent of the whole machine, once it has gone on long enough.
    pub fn burning(&self) -> Option<(u32, f32)> {
        (self.run >= Self::MINUTES).then(|| (self.run, self.sum / self.run as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, path: &str, mem: u64) -> Proc {
        Proc {
            pid,
            ppid,
            session: 1,
            name: path.rsplit('\\').next().unwrap().into(),
            path: path.into(),
            created: pid as u64,
            memory: mem * MB,
            ..Default::default()
        }
    }

    fn run(procs: &[Proc]) -> Vec<Group> {
        run_with(procs, &|_| None, &|_| false)
    }

    fn run_with(procs: &[Proc], unused: &dyn Fn(&str) -> Option<i64>, kept: &dyn Fn(&str) -> bool) -> Vec<Group> {
        group(procs, &Context { windir: r"c:\windows".into(), own_pid: 9999, session: 1, kept, unused })
    }

    const CHROME: &str = r"C:\Program Files\Google\Chrome\Application\chrome.exe";

    #[test]
    fn merges_browser_processes() {
        let g = run(&[p(10, 1, CHROME, 200), p(11, 10, CHROME, 300), p(12, 10, CHROME, 100)]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].name.as_str(), g[0].memory, g[0].pids.len()), ("Google Chrome", 600 * MB, 3));
    }

    #[test]
    fn parts_of_a_known_product_are_one_app() {
        // A service starts its helpers through Windows, each from a folder of its own.
        let mut service = p(40, 4, r"C:\Program Files (x86)\Lenovo\VantageService\4.2\LenovoVantageService.exe", 60);
        service.session = 0;
        let addin =
            |pid: u32, name: &str| p(pid, 900, &format!(r"C:\ProgramData\Lenovo\Vantage\Addins\{name}\1.0\LenovoVantage-({name}).exe"), 12);
        let mut all = vec![service.clone(), addin(50, "BoostAddin"), addin(51, "BatteryAddin"), addin(52, "MessagingAddin")];
        all.push(p(60, 1, r"C:\Program Files\Zalo\Zalo.exe", 300));
        let g = run(&all);
        let vantage: Vec<&Group> = g.iter().filter(|g| g.name == "Lenovo Vantage").collect();
        assert_eq!(vantage.len(), 1, "{:?}", g.iter().map(|g| &g.name).collect::<Vec<_>>());
        assert_eq!((vantage[0].pids.len(), vantage[0].memory, vantage[0].key.as_str()), (4, 96 * MB, service.path.to_lowercase().as_str()));
        // What the user may close is offered; the service alone is not theirs to stop.
        assert_eq!(vantage[0].verdict, Verdict::Unneeded);
        let g = run(&[service]);
        assert_eq!(g[0].verdict, Verdict::Protected);
    }

    #[test]
    fn helper_joins_its_launcher() {
        let g = run(&[
            p(10, 1, r"C:\Program Files (x86)\Steam\steam.exe", 100),
            p(11, 10, r"C:\Program Files (x86)\Steam\bin\cef\cef.win7x64\steamwebhelper.exe", 400),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "Steam");
        assert_eq!(g[0].verdict, Verdict::Unneeded);
    }

    #[test]
    fn office_apps_stay_apart() {
        let dir = r"C:\Program Files\Microsoft Office\root\Office16\";
        let g = run(&[
            p(5, 1, r"C:\Windows\explorer.exe", 80),
            p(10, 5, &format!("{dir}WINWORD.EXE"), 100),
            p(11, 5, &format!("{dir}EXCEL.EXE"), 90),
        ]);
        let names: Vec<_> = g.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Word", "Excel", "Windows"]);
    }

    #[test]
    fn webview_counts_towards_its_host() {
        let host = r"C:\Users\a\AppData\Local\Programs\Notes\notes.exe";
        let wv = r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\120.0\msedgewebview2.exe";
        let g = run(&[p(10, 1, host, 50), p(11, 10, wv, 100), p(12, 11, wv, 150)]);
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].name.as_str(), g[0].memory), ("Notes", 300 * MB));
    }

    #[test]
    fn recycled_parent_pid_is_ignored() {
        let mut child = p(20, 30, r"C:\Apps\Steam\helper.exe", 10);
        child.created = 5;
        let mut newer = p(30, 1, r"C:\Apps\Steam\steam.exe", 10);
        newer.created = 50;
        assert_eq!(run(&[child, newer]).len(), 2);
    }

    #[test]
    fn windows_and_typing_tools_are_protected() {
        let g = run(&[p(4, 0, r"C:\Windows\System32\svchost.exe", 30), p(8, 1, r"D:\Tools\UniKey\UniKeyNT.exe", 5)]);
        assert!(g.iter().all(|g| g.verdict == Verdict::Protected && !g.can_trim(true) && !g.can_close()));
    }

    #[test]
    fn services_and_ourselves_are_protected() {
        let mut svc = p(10, 1, r"C:\Program Files\Foo\foosvc.exe", 300);
        svc.session = 0;
        let g = run(&[svc, p(9999, 1, r"C:\Users\a\AppData\Local\Programs\DNMINH Care\dnminh-care.exe", 20)]);
        assert!(g.iter().all(|g| g.verdict == Verdict::Protected));
    }

    #[test]
    fn music_and_calls_are_never_unneeded() {
        let mut s = p(10, 1, r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe", 300);
        s.audio = true;
        let mut z = p(11, 1, r"C:\Program Files\Zoom\bin\Zoom.exe", 300);
        z.microphone = true;
        let year = |_: &str| Some(365 * DAY);
        let g = run_with(&[s, z], &year, &|_| false);
        assert!(g.iter().all(|g| g.verdict == Verdict::Keep && !g.can_trim(true)));
    }

    #[test]
    fn habits_change_the_verdict() {
        let z = [p(10, 1, r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo.exe", 400)];
        assert_eq!(run_with(&z, &|_| Some(3 * DAY), &|_| false)[0].verdict, Verdict::Optional);
        assert_eq!(run_with(&z, &|_| Some(20 * DAY), &|_| false)[0].verdict, Verdict::Unneeded);
        assert_eq!(run_with(&z, &|_| Some(20 * DAY), &|_| true)[0].verdict, Verdict::Keep);
        // Never seen in front yet: we do not know, so we do not accuse.
        assert_eq!(run_with(&z, &|_| None, &|_| false)[0].verdict, Verdict::Optional);
    }

    #[test]
    fn tools_without_a_window_are_not_forgotten_apps() {
        let year = |_: &str| Some(365 * DAY);
        let of = |path: &str| run_with(&[p(10, 1, path, 80)], &year, &|_| false).remove(0);
        for path in [r"C:\Program Files\OpenVPN\bin\openvpn-gui.exe", r"C:\Program Files\PowerToys\PowerToys.exe"] {
            let g = of(path);
            assert_eq!(g.verdict, Verdict::Optional, "{path}");
            assert!(!g.can_eco() && !g.can_trim(false) && g.can_trim(true), "{path}");
        }
        let unknown = [p(10, 1, r"C:\Program Files\Foo\foo.exe", 80)];
        assert_eq!(run_with(&unknown, &|_| Some(10 * DAY), &|_| false)[0].verdict, Verdict::Optional);
        assert_eq!(run_with(&unknown, &|_| Some(15 * DAY), &|_| false)[0].verdict, Verdict::Unneeded);
    }

    #[test]
    fn lua_dock_is_spared_all_three_ways() {
        use crate::core::relief::candidates;
        // A dock has no taskbar window and is never "in front": to the rules it looks like an app
        // nobody has opened for a year.
        let year = |_: &str| Some(365 * DAY);
        let of = |proc: Proc| run_with(&[proc], &year, &|_| false).remove(0);
        for path in [r"D:\LuaDock\App\LuaDock.exe", r"C:\Users\a\AppData\Local\Programs\DNMINH Care\LuaDock.exe"] {
            let g = of(p(10, 1, path, 90));
            assert_eq!((g.name.as_str(), g.role, g.state), ("Lụa Dock", Some(Role::Resident), State::Idle), "{path}");
            // 1. Never slowed down to save power.
            assert!(!g.can_eco(), "{path}");
            // 2. Its memory is never taken back, neither unasked nor by the button.
            assert!(!g.can_trim(false), "{path}");
            assert!(
                candidates(std::slice::from_ref(&g), false).is_empty() && candidates(std::slice::from_ref(&g), true).is_empty(),
                "{path}"
            );
            // 3. Never offered for closing.
            assert_eq!(g.verdict, Verdict::Optional, "{path}");
            // Closing by hand stays possible, and a dock gone wild is still noticed.
            assert!(g.can_close() && g.is_unseen(), "{path}");
        }
        let mut wild = p(10, 1, r"D:\LuaDock\App\LuaDock.exe", 90);
        wild.cpu = 20.0;
        let g = of(wild);
        assert_eq!((g.state, g.verdict, g.stray_cpu), (State::Working, Verdict::Optional, 20.0));
        assert!(g.is_unseen() && !g.can_eco() && candidates(std::slice::from_ref(&g), true).is_empty());
        // An unknown app in the very same position gets all three.
        let g = of(p(10, 1, r"D:\Foo\foo.exe", 90));
        assert!(g.can_eco() && g.verdict == Verdict::Unneeded);
        assert!(!candidates(std::slice::from_ref(&g), false).is_empty() && !candidates(std::slice::from_ref(&g), true).is_empty());
    }

    #[test]
    fn busy_background_work_is_left_alone() {
        let mut g = p(10, 1, r"C:\Program Files (x86)\Google\Update\GoogleUpdate.exe", 60);
        assert_eq!(run(std::slice::from_ref(&g))[0].verdict, Verdict::Unneeded);
        g.io = 4 * MB;
        assert_eq!(run(&[g])[0].verdict, Verdict::Optional);
    }

    #[test]
    fn relief_ranks_idle_apps_and_spares_recent_or_busy_work() {
        use crate::core::relief::candidates;
        let mut idle = run(&[p(99, 1, r"C:\Apps\idle.exe", 160)]).remove(0);
        idle.state = State::Idle;
        idle.verdict = Verdict::Optional;
        idle.role = None;
        idle.unused = Some(1200);
        let mut large = idle.clone();
        large.memory = 900 * MB;
        let mut playing = large.clone();
        playing.state = State::Playing;
        let mut syncing = large.clone();
        syncing.role = Some(Role::Cloud);
        let mut pinned = large.clone();
        pinned.kept = true;
        let mut active = large.clone();
        active.state = State::Active;
        let mut recent = large.clone();
        recent.unused = Some(2);
        let mut busy = large.clone();
        busy.io = 1024 * 1024;
        let mut worker = large.clone();
        worker.role = Some(Role::Remote);
        let groups = [idle, playing, syncing, pinned, active, recent, busy, worker, large];
        for asked in [false, true] {
            let chosen = candidates(&groups, asked);
            assert_eq!(chosen.len(), 2);
            assert_eq!(chosen[0].memory, 900 * MB);
        }
    }

    #[test]
    fn trims_only_what_is_not_being_used() {
        let mut open = p(10, 1, CHROME, 900);
        open.window = true;
        let can = |p: &Proc, unused: i64, asked: bool| run_with(std::slice::from_ref(p), &|_| Some(unused), &|_| false)[0].can_trim(asked);
        assert!(!can(&open, 60, true));
        assert!(can(&open, 3000, true) && !can(&open, 3000, false) && can(&open, 4000, false));
        open.minimized = true;
        assert!(can(&open, 300, true) && !can(&open, 300, false) && can(&open, 800, false));
        let mut export = open.clone();
        export.cpu = 40.0;
        assert!(!can(&export, 4000, true));
        open.foreground = true;
        assert!(!can(&open, 4000, true));
    }

    #[test]
    fn a_background_app_that_will_not_calm_down_is_noticed() {
        let mut w = HogWatch::default();
        // One of eight processors flat out is 12.5 percent of the machine.
        for m in 0..14 {
            w.push(m, 12.5, 8);
        }
        assert_eq!(w.burning(), None, "an update may take this long");
        w.push(14, 12.5, 8);
        assert_eq!(w.burning(), Some((15, 12.5)));
        // A pause, and the count starts again.
        w.push(15, 1.0, 8);
        assert_eq!(w.burning(), None);
        // What is little on a large machine is still half a processor on a small one.
        let (mut small, mut large) = (HogWatch::default(), HogWatch::default());
        for m in 0..20 {
            small.push(m, 13.0, 4);
            large.push(m, 1.0, 16);
        }
        assert!(small.burning().is_some() && large.burning().is_none());
        // A burst in a calm minute is not a busy minute.
        let mut bursts = HogWatch::default();
        for m in 0..20 {
            for cpu in [40.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] {
                bursts.add(cpu);
            }
            bursts.close(m, 8);
        }
        assert_eq!(bursts.burning(), None);
        let mut steady = HogWatch::default();
        for m in 0..20 {
            for cpu in [9.0, 5.0, 8.0] {
                steady.add(cpu);
            }
            steady.close(m, 8);
        }
        assert_eq!(steady.burning().map(|b| b.0), Some(20));
        // Minutes missing because the laptop slept do not count as work.
        let mut slept = HogWatch::default();
        for m in (0..10).chain(400..410) {
            slept.push(m, 30.0, 8);
        }
        assert_eq!(slept.burning(), None);
    }

    #[test]
    fn work_started_from_an_open_window_is_the_users_own() {
        let mut term = p(10, 1, r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.0\WindowsTerminal.exe", 60);
        term.window = true;
        let shell = p(11, 10, r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", 40);
        let mut build = p(12, 11, r"C:\Program Files\nodejs\node.exe", 300);
        build.cpu = 20.0;
        let mut explorer = p(5, 1, r"C:\Windows\explorer.exe", 80);
        explorer.window = true;
        let mut alone = p(20, 5, r"C:\Program Files\Foo\foo.exe", 300);
        alone.cpu = 20.0;
        let g = run(&[term, shell, build, explorer, alone]);
        let of = |name: &str| {
            g.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("{name} in {:?}", g.iter().map(|g| &g.name).collect::<Vec<_>>()))
        };
        assert_eq!((of("Node").cpu, of("Node").stray_cpu), (20.0, 0.0));
        assert_eq!(of("Foo").stray_cpu, 20.0);
        assert!(of("Foo").is_unseen() && !of("Windows").is_unseen());
    }

    #[test]
    fn install_roots() {
        assert_eq!(install_root(CHROME).unwrap(), r"c:\program files\google\chrome");
        assert_eq!(install_root(r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo.exe").unwrap(), r"c:\users\a\appdata\local\programs\zalo");
        assert_eq!(install_root(r"C:\Users\a\AppData\Local\Discord\app-1.0\Discord.exe").unwrap(), r"c:\users\a\appdata\local\discord");
        assert_eq!(install_root(r"D:\Games\Foo\foo.exe").unwrap(), r"d:\games\foo");
    }

    #[test]
    fn leak_needs_steady_growth() {
        let mut leak = LeakWatch::default();
        let mut busy = LeakWatch::default();
        for m in 0..180u32 {
            leak.push(m, (500 + m as u64 * 8) * MB);
            busy.push(m, if m % 40 < 20 { 1500 * MB } else { 500 * MB });
        }
        assert!(leak.leaking().unwrap() > GB_1);
        assert!(busy.leaking().is_none());
        let mut short = LeakWatch::default();
        for m in 0..60u32 {
            short.push(m, (500 + m as u64 * 20) * MB);
        }
        assert!(short.leaking().is_none());
    }
    const GB_1: u64 = 1024 * MB;

    #[test]
    fn names() {
        assert_eq!(display_name("Intel(R) Foo™ ", "x.exe"), "Intel Foo");
        assert_eq!(display_name("", "foo.exe"), "Foo");
    }
}
