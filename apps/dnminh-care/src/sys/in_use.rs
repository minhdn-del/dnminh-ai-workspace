//! Gathers the paths that something on this computer starts or points at, so that tidying
//! leaves them where they are. Read once before a plan is made; every source only reads, and a
//! source that cannot be read is left out without stopping the others.

use super::reg::{expand, Key, HKCU, HKLM};
use super::{dock, files, from_wide, startup, Com, W};
use crate::core::in_use::{self, InUse};
use std::time::{Duration, Instant};
use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// What one source gave: its name, how long it took in milliseconds, and how many paths.
/// None for the count when it could not be read.
pub type Source = (&'static str, u64, Option<usize>);

#[derive(Clone, Debug, Default)]
pub struct Gathered {
    pub set: InUse,
    /// Milliseconds for all sources together.
    pub ms: u64,
    pub sources: Vec<Source>,
}

impl Gathered {
    /// Names of the sources that could not be read.
    pub fn skipped(&self) -> Vec<&'static str> {
        self.sources.iter().filter(|s| s.2.is_none()).map(|s| s.0).collect()
    }
}

/// Folders whose shortcuts count: both desktops, both Start menus, and what is pinned.
pub fn link_folders() -> Vec<String> {
    let mut v: Vec<String> = [
        files::desktop(),
        // Public desktop, the user's Start menu, the Start menu of all users.
        files::known_by_guid("C4AA340D-F20F-4863-AFEF-F87EF2E6BA25"),
        files::known_by_guid("625B53C3-AB48-4EC1-BA1F-A1EF4146FC19"),
        files::known_by_guid("A4115719-D62E-491D-AA7C-E74B8BE3B067"),
    ]
    .into_iter()
    .flatten()
    .collect();
    let roaming = files::roaming();
    if !roaming.is_empty() {
        v.push(format!(r"{roaming}\Microsoft\Internet Explorer\Quick Launch\User Pinned"));
    }
    v
}

/// Target, working folder and arguments of a shortcut. None when it cannot be read.
pub fn link(at: &str) -> Option<(String, String, String)> {
    // SAFETY: COM is ready on this thread; the buffers carry their length.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(W::new(at).p(), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        let target = if l.GetPath(&mut b, std::ptr::null_mut(), 0).is_ok() { from_wide(&b) } else { String::new() };
        let mut b = [0u16; 1024];
        let dir = if l.GetWorkingDirectory(&mut b).is_ok() { from_wide(&b) } else { String::new() };
        let mut b = [0u16; 2048];
        let args = if l.GetArguments(&mut b).is_ok() { from_wide(&b) } else { String::new() };
        Some((target, dir, args))
    }
}

/// Shortcuts in these folders and below them. None when no folder could be read at all.
fn links(folders: &[String], set: &mut InUse) -> Option<usize> {
    fn walk(dir: &str, depth: u32, set: &mut InUse, n: &mut usize) -> bool {
        let mut subs = Vec::new();
        let ok = files::each(dir, |i| {
            if i.is_dir() {
                if !i.is_link() && depth < 6 {
                    subs.push(format!(r"{dir}\{}", i.name));
                }
            } else if i.name.to_lowercase().ends_with(".lnk") {
                if let Some((target, work, args)) = link(&format!(r"{dir}\{}", i.name)) {
                    set.add_path(&expand(&target));
                    set.add_path(&expand(&work));
                    set.add_command(&expand(&args));
                    *n += 1;
                }
            }
        });
        for s in subs {
            walk(&s, depth + 1, set, n);
        }
        ok
    }
    let mut n = 0;
    let mut any = false;
    for f in folders {
        any |= walk(f.trim_end_matches('\\'), 0, set, &mut n);
    }
    any.then_some(n)
}

fn run_keys(set: &mut InUse) -> Option<usize> {
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    let mut n = 0;
    let mut any = false;
    for (root, path) in [(HKCU, RUN), (HKLM, RUN), (HKLM, RUN32)] {
        let Some(k) = Key::read(root, path) else { continue };
        any = true;
        for name in k.names() {
            if let Some(v) = k.string(&name) {
                set.add_command(&expand(&v));
                n += 1;
            }
        }
    }
    any.then_some(n)
}

fn services(set: &mut InUse) -> Option<usize> {
    let k = Key::read(HKLM, r"SYSTEM\CurrentControlSet\Services")?;
    let mut n = 0;
    for name in k.subkeys() {
        if let Some(v) = k.sub(&name).and_then(|s| s.string("ImagePath")) {
            set.add_command(&expand(&v));
            n += 1;
        }
    }
    Some(n)
}

/// What every scheduled task runs: program, arguments and working folder.
fn tasks(set: &mut InUse) -> Option<usize> {
    unsafe fn folder(f: &ITaskFolder, set: &mut InUse, n: &mut usize, depth: u32) -> windows::core::Result<()> {
        // SAFETY: indexes are 1-based and below the reported counts; plain COM getters.
        unsafe {
            let list = f.GetTasks(TASK_ENUM_HIDDEN.0)?;
            for i in 1..=list.Count()? {
                let Ok(t) = list.get_Item(&VARIANT::from(i)) else { continue };
                let Ok(actions) = t.Definition().and_then(|d| d.Actions()) else { continue };
                let mut count = 0;
                if actions.Count(&mut count).is_err() {
                    continue;
                }
                for k in 1..=count {
                    let Ok(exec) = actions.get_Item(k).and_then(|a| a.cast::<IExecAction>()) else { continue };
                    let (mut path, mut args, mut dir) = (BSTR::new(), BSTR::new(), BSTR::new());
                    if exec.Path(&mut path).is_ok() {
                        set.add_command(&expand(&path.to_string()));
                        set.add_path(&expand(&path.to_string()));
                    }
                    if exec.Arguments(&mut args).is_ok() {
                        set.add_command(&expand(&args.to_string()));
                    }
                    if exec.WorkingDirectory(&mut dir).is_ok() {
                        set.add_path(&expand(&dir.to_string()));
                    }
                    *n += 1;
                }
            }
            if depth < 8 {
                let subs = f.GetFolders(0)?;
                for i in 1..=subs.Count()? {
                    if let Ok(s) = subs.get_Item(&VARIANT::from(i)) {
                        let _ = folder(&s, set, n, depth + 1);
                    }
                }
            }
        }
        Ok(())
    }
    let mut n = 0;
    // SAFETY: COM is ready on this thread.
    unsafe {
        let root = startup::service().ok()?.GetFolder(&BSTR::from(r"\")).ok()?;
        folder(&root, set, &mut n, 0).ok()?;
    }
    Some(n)
}

/// Apps pinned on Lụa Dock, from the list it keeps beside its program.
fn dock_pins(set: &mut InUse) -> Option<usize> {
    // No Dock on this computer is not a failure, only nothing to add.
    let Some(exe) = dock::find() else { return Some(0) };
    let dir = exe.rsplit_once('\\')?.0;
    let file = format!(r"{dir}\ghim.tsv");
    if !files::exists(&file) {
        return Some(0);
    }
    let text = std::fs::read(super::long(&file)).ok()?;
    let pins = in_use::pins(&String::from_utf8_lossy(&text));
    for p in &pins {
        set.add_path(&expand(p));
    }
    Some(pins.len())
}

/// Everything in use, with shortcuts looked for in these folders.
pub fn gather_from(link_folders: &[String]) -> Gathered {
    let _com = Com::new();
    let began = Instant::now();
    let mut g = Gathered::default();
    let timed = |name: &'static str, set: &mut InUse, f: &dyn Fn(&mut InUse) -> Option<usize>| {
        let t = Instant::now();
        let n = f(set);
        (name, t.elapsed().as_millis() as u64, n)
    };
    let mut set = InUse::new();
    let sources = vec![
        timed("tien_trinh", &mut set, &|s| {
            let all = dock::images();
            all.iter().for_each(|p| s.add_path(p));
            (!all.is_empty()).then_some(all.len())
        }),
        timed("loi_tat", &mut set, &|s| links(link_folders, s)),
        timed("khoa_run", &mut set, &run_keys),
        timed("tac_vu", &mut set, &tasks),
        timed("dich_vu", &mut set, &services),
        timed("ghim_dock", &mut set, &dock_pins),
    ];
    set.seal();
    g.set = set;
    g.sources = sources;
    g.ms = began.elapsed().as_millis() as u64;
    g
}

/// Everything in use on this computer right now.
pub fn gather() -> Gathered {
    gather_from(&link_folders())
}

/// Asked right before each item is moved. A plan may have been on screen for hours, and a run
/// over a large folder takes a while: what was free when the plan was made may be in use by now.
pub struct Watch<'a> {
    gather: &'a dyn Fn() -> InUse,
    all: InUse,
    running: InUse,
    /// When everything, and when only the running programs, were read last.
    read: (Instant, Instant),
    /// How old each of the two may get.
    age: (Duration, Duration),
}

impl<'a> Watch<'a> {
    /// Reading everything takes a good part of a second, the running programs a few milliseconds.
    pub const AGE: (Duration, Duration) = (Duration::from_secs(5), Duration::from_millis(200));

    pub fn new(gather: &'a dyn Fn() -> InUse, age: (Duration, Duration)) -> Self {
        let all = gather();
        let now = Instant::now();
        Watch { gather, all, running: InUse::new(), read: (now, now), age }
    }

    /// Does something on this computer run from this file or folder, or point at it?
    pub fn holds(&mut self, path: &str) -> bool {
        if self.read.0.elapsed() >= self.age.0 {
            self.all = (self.gather)();
            self.running = InUse::new();
            let now = Instant::now();
            self.read = (now, now);
        } else if self.read.1.elapsed() >= self.age.1 {
            let mut now = InUse::new();
            dock::images().iter().for_each(|p| now.add_path(p));
            now.seal();
            self.running = now;
            self.read.1 = Instant::now();
        }
        self.all.holds(path) || self.running.holds(path)
    }
}
