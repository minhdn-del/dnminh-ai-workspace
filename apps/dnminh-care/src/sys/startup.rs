//! Programs that start with Windows, switched on and off the same way Task Manager does it.

use super::reg::{expand, Key, HKCU, HKLM};
use super::{files, now, W};
use crate::core::apps::display_name;
use crate::core::knowledge::{self, Role};
use windows::core::Interface;
use windows::Win32::Foundation::{E_ACCESSDENIED, VARIANT_BOOL};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::HKEY;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PACKAGED: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Run key of this user.
    User,
    /// Run key of the machine; `true` for the 32-bit one.
    Machine(bool),
    /// Startup folder; `true` for the one shared by all users.
    Folder(bool),
    /// Store app: package family name.
    Store(String),
    /// Task Scheduler entry that runs at sign-in: its path.
    Task(String),
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Registry value, file, or task name.
    pub id: String,
    pub name: String,
    pub path: String,
    pub on: bool,
    pub source: Source,
    pub role: Option<Role>,
}

impl Entry {
    pub fn needs_admin(&self) -> bool {
        matches!(self.source, Source::Machine(_) | Source::Folder(true))
    }
    /// Turning these off breaks typing, sound or protection.
    pub fn is_protected(&self) -> bool {
        self.role.is_some_and(Role::is_protected)
    }
}

/// Pulls the program out of a command line.
pub fn exe_of(command: &str) -> String {
    let c = expand(command.trim());
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or("").to_owned();
    }
    // Unquoted paths may contain spaces: stop at the first ".exe".
    let low = c.to_lowercase();
    match low.find(".exe") {
        Some(i) if low.is_char_boundary(i + 4) && c.is_char_boundary(i + 4) => c[..i + 4].to_owned(),
        _ => c.split_whitespace().next().unwrap_or("").to_owned(),
    }
}

fn describe(id: &str, path: &str) -> (String, Option<Role>) {
    let file = path.rsplit('\\').next().unwrap_or("");
    let stem = file.to_lowercase().trim_end_matches(".exe").to_owned();
    // Launchers such as Update.exe say nothing; the folder does.
    let known = knowledge::lookup(&stem, &path.to_lowercase());
    let role = known.map(|k| k.role);
    if let Some(n) = known.and_then(|k| k.name) {
        return (n.to_owned(), role);
    }
    let v = files::version(path);
    let name = if v.description.is_empty() || matches!(stem.as_str(), "update" | "launcher" | "rundll32" | "cmd" | "powershell" | "wscript")
    {
        id.to_owned()
    } else {
        display_name(&v.description, file)
    };
    (name, role.or_else(|| knowledge::guess(&stem, &v.description)))
}

fn approved(root: HKEY, part: &str, id: &str) -> bool {
    // The lowest bit of the first byte means "off"; no record means "on".
    Key::read(root, &format!(r"{APPROVED}\{part}")).and_then(|k| k.binary(id)).is_none_or(|b| b.first().is_none_or(|x| x & 1 == 0))
}

pub fn list() -> Vec<Entry> {
    let mut v = Vec::new();
    for (root, key, part, source) in
        [(HKCU, RUN, "Run", Source::User), (HKLM, RUN, "Run", Source::Machine(false)), (HKLM, RUN32, "Run32", Source::Machine(true))]
    {
        let Some(k) = Key::read(root, key) else { continue };
        for id in k.names() {
            let Some(cmd) = k.string(&id).filter(|c| !c.trim().is_empty() && !id.is_empty()) else { continue };
            let path = exe_of(&cmd);
            let (name, role) = describe(&id, &path);
            v.push(Entry { on: approved(root, part, &id), id, name, path, source: source.clone(), role });
        }
    }
    for (dir, root, common) in [(files::startup_user(), HKCU, false), (files::startup_common(), HKLM, true)] {
        let Some(dir) = dir else { continue };
        for f in files::list(&dir) {
            if f.is_dir() || f.name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let full = format!(r"{dir}\{}", f.name);
            let path = shortcut_target(&full).unwrap_or_else(|| full.clone());
            let (stem, _) = crate::core::text::split_ext(&f.name);
            let (name, role) = describe(stem, &path);
            v.push(Entry {
                on: approved(root, "StartupFolder", &f.name),
                id: f.name.clone(),
                name,
                path,
                source: Source::Folder(common),
                role,
            });
        }
    }
    store_apps(&mut v);
    let _ = tasks(&mut v);
    v.retain(|e| !e.path.to_lowercase().ends_with("dnminh-care.exe") && !is_gone(&e.path));
    v.sort_by(|a, b| b.on.cmp(&a.on).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Entries of programs that were removed long ago start nothing.
fn is_gone(path: &str) -> bool {
    path.get(1..3) == Some(r":\") && path.to_lowercase().ends_with(".exe") && !files::exists(path)
}

fn shortcut_target(lnk: &str) -> Option<String> {
    use windows::Win32::System::Com::{IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, SLGP_RAWPATH};
    if !lnk.to_lowercase().ends_with(".lnk") {
        return None;
    }
    // SAFETY: COM is initialised by the calling thread; buffer carries its length.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(W::new(lnk).p(), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let s = expand(&super::from_wide(&b));
        (!s.is_empty()).then_some(s)
    }
}

/// Installed Store packages: family name -> (display name, folder, full name).
pub fn packages() -> Vec<(String, String, String, String)> {
    let Some(root) = Key::read(HKCU, PACKAGES) else { return vec![] };
    root.subkeys()
        .into_iter()
        .filter_map(|full| {
            let k = root.sub(&full)?;
            // Name_Version_Arch_Resource_Publisher -> Name_Publisher
            let mut parts = full.split('_');
            let name = parts.next()?;
            let publisher = parts.next_back()?;
            let shown = indirect(&k.string("DisplayName")?)?;
            Some((format!("{name}_{publisher}"), shown, k.string("PackageRootFolder").unwrap_or_default(), full.clone()))
        })
        .collect()
}

/// Resolves "@{package?ms-resource:...}" names.
fn indirect(s: &str) -> Option<String> {
    if !s.starts_with('@') {
        return (!s.is_empty() && !s.starts_with("ms-resource")).then(|| s.to_owned());
    }
    let mut b = [0u16; 256];
    // SAFETY: buffer carries its length.
    unsafe { windows::Win32::UI::Shell::SHLoadIndirectString(W::new(s).p(), &mut b, None) }.ok()?;
    let r = super::from_wide(&b);
    (!r.is_empty()).then_some(r)
}

fn store_apps(v: &mut Vec<Entry>) {
    let Some(root) = Key::read(HKCU, PACKAGED) else { return };
    let mut names: Option<Vec<(String, String, String, String)>> = None;
    for family in root.subkeys() {
        let Some(app) = root.sub(&family) else { continue };
        for task in app.subkeys() {
            let Some(state) = app.sub(&task).and_then(|k| k.dword("State")) else { continue };
            // 3 and 4 are set by an administrator's policy.
            if state > 2 {
                continue;
            }
            let all = names.get_or_insert_with(packages);
            let Some(p) = all.iter().find(|p| p.0.eq_ignore_ascii_case(&family)) else { continue };
            let role = guess_store_role(&family);
            v.push(Entry { id: task, name: p.1.clone(), path: p.2.clone(), on: state == 2, source: Source::Store(family.clone()), role });
        }
    }
}

fn guess_store_role(family: &str) -> Option<Role> {
    let f = family.to_lowercase();
    let has = |s: &str| f.contains(s);
    Some(if has("whatsapp") || has("teams") || has("skype") || has("telegram") || has("zalo") || has("messenger") {
        Role::Chat
    } else if has("spotify") || has("itunes") {
        Role::Media
    } else if has("yourphone") || has("gamingapp") || has("copilot") || has("cortana") {
        Role::Helper
    } else if has("realtek") || has("dolby") || has("intelgraphics") || has("nvidiacontrolpanel") || has("waves") {
        Role::Driver
    } else {
        return None;
    })
}

pub(crate) fn service() -> windows::core::Result<ITaskService> {
    // SAFETY: COM is initialised by the calling thread.
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        Ok(s)
    }
}

fn tasks(v: &mut Vec<Entry>) -> windows::core::Result<()> {
    unsafe fn folder(f: &ITaskFolder, v: &mut Vec<Entry>, depth: u32) -> windows::core::Result<()> {
        // SAFETY: indexes are 1-based and below the reported counts.
        unsafe {
            let list = f.GetTasks(0)?;
            for i in 1..=list.Count()? {
                let Ok(t) = list.get_Item(&VARIANT::from(i)) else { continue };
                let _ = one(&t, v);
            }
            if depth < 4 {
                let subs = f.GetFolders(0)?;
                for i in 1..=subs.Count()? {
                    let s = subs.get_Item(&VARIANT::from(i))?;
                    if s.Path()? != r"\Microsoft" {
                        let _ = folder(&s, v, depth + 1);
                    }
                }
            }
        }
        Ok(())
    }
    unsafe fn one(t: &IRegisteredTask, v: &mut Vec<Entry>) -> windows::core::Result<()> {
        // SAFETY: plain COM getters.
        unsafe {
            let d = t.Definition()?;
            let triggers = d.Triggers()?;
            let (mut n, mut at_logon) = (0, false);
            triggers.Count(&mut n)?;
            for i in 1..=n {
                let mut ty = TASK_TRIGGER_TYPE2::default();
                triggers.get_Item(i)?.Type(&mut ty)?;
                at_logon |= ty == TASK_TRIGGER_LOGON || ty == TASK_TRIGGER_BOOT;
            }
            if !at_logon {
                return Ok(());
            }
            let actions = d.Actions()?;
            let mut c = 0;
            actions.Count(&mut c)?;
            if c == 0 {
                return Ok(());
            }
            let exec: IExecAction = actions.get_Item(1)?.cast()?;
            let mut p = windows::core::BSTR::new();
            exec.Path(&mut p)?;
            let path = expand(p.to_string().trim_matches('"'));
            if path.to_lowercase().starts_with(&super::windir()) {
                return Ok(());
            }
            let id = t.Name()?.to_string();
            let (name, role) = describe(id.split('{').next().unwrap_or(&id).trim_end_matches(['_', '-', ' ']), &path);
            v.push(Entry { name, path, on: t.Enabled()?.as_bool(), source: Source::Task(t.Path()?.to_string()), role, id });
        }
        Ok(())
    }
    // SAFETY: plain COM calls.
    unsafe {
        let root = service()?.GetFolder(&windows::core::BSTR::from(r"\"))?;
        folder(&root, v, 0)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    NeedsAdmin,
    Failed,
}

/// Switches an entry on or off without removing it.
pub fn set(e: &Entry, on: bool) -> Outcome {
    let r = match &e.source {
        Source::User => approve(HKCU, "Run", &e.id, on),
        Source::Folder(false) => approve(HKCU, "StartupFolder", &e.id, on),
        Source::Machine(false) => approve(HKLM, "Run", &e.id, on),
        Source::Machine(true) => approve(HKLM, "Run32", &e.id, on),
        Source::Folder(true) => approve(HKLM, "StartupFolder", &e.id, on),
        Source::Store(family) => Key::write(HKCU, &format!(r"{PACKAGED}\{family}\{}", e.id)).and_then(|k| {
            k.set_dword("State", if on { 2 } else { 1 })?;
            if on {
                k.set_dword("UserEnabledStartupOnce", 1)
            } else {
                Ok(())
            }
        }),
        Source::Task(path) => set_task(path, on),
    };
    match r {
        Ok(()) => Outcome::Done,
        Err(e) if e.code() == E_ACCESSDENIED => Outcome::NeedsAdmin,
        Err(_) => Outcome::Failed,
    }
}

pub fn set_task(path: &str, on: bool) -> windows::core::Result<()> {
    let (dir, name) = path.rsplit_once('\\').unwrap_or(("", path));
    let dir = if dir.is_empty() { r"\" } else { dir };
    // SAFETY: plain COM calls.
    unsafe {
        let t = service()?.GetFolder(&windows::core::BSTR::from(dir))?.GetTask(&windows::core::BSTR::from(name))?;
        t.SetEnabled(VARIANT_BOOL::from(on))
    }
}

pub fn approve(root: HKEY, part: &str, id: &str, on: bool) -> windows::core::Result<()> {
    let mut b = [0u8; 12];
    b[0] = if on { 2 } else { 3 };
    if !on {
        let t = (now() as u64 + 11_644_473_600) * 10_000_000;
        b[4..].copy_from_slice(&t.to_le_bytes());
    }
    Key::write(root, &format!(r"{APPROVED}\{part}"))?.set_binary(id, &b)
}

const OWN: &str = "DNMINH Care";

/// Does this app start with Windows?
pub fn own_on() -> bool {
    Key::read(HKCU, RUN).and_then(|k| k.string(OWN)).is_some() && approved(HKCU, "Run", OWN)
}

pub fn set_own(on: bool) -> bool {
    let me = std::env::current_exe().map(|e| e.display().to_string());
    set_own_to(me.ok().as_deref().filter(|_| on))
}

/// Starts this program at sign-in, or nothing.
pub fn set_own_to(exe: Option<&str>) -> bool {
    let Ok(k) = Key::write(HKCU, RUN) else { return false };
    let Some(exe) = exe else {
        // Leave no trace of a choice about a program that is not there.
        if let Ok(a) = Key::write(HKCU, &format!(r"{APPROVED}\Run")) {
            let _ = a.delete(OWN);
        }
        return k.delete(OWN).is_ok();
    };
    k.set_string(OWN, &format!("\"{exe}\" --hidden")).is_ok() && approve(HKCU, "Run", OWN, true).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_in_a_command() {
        assert_eq!(exe_of(r#""C:\Program Files\A B\a.exe" --min"#), r"C:\Program Files\A B\a.exe");
        assert_eq!(exe_of(r"C:\Program Files\A B\a.exe /tray"), r"C:\Program Files\A B\a.exe");
        assert_eq!(exe_of("rundll32 x.dll,Start"), "rundll32");
        assert_eq!(exe_of(""), "");
    }
}
