//! Talks to Lụa Dock: finds its program, asks what it is doing, and passes on a change.
//!
//! Each question is one short run of the Dock's own program, which relays it to the Dock that
//! is running and ends at once. Nothing here is called while this app's window is hidden.

use super::{data_dir, files, from_wide, startup, Handle, W};
use crate::core::dock::{self, Machine, Outcome, Plan, Setting, State, Step, EXE, TASK};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::{Interface, BSTR, PWSTR};
use windows::Win32::Foundation::{VARIANT_BOOL, VARIANT_FALSE};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, CREATE_NO_WINDOW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

/// Spare shortcut in the Startup folder that some installs of the Dock keep beside the task.
const LINK: &str = "Lua Dock.lnk";

/// Program files of the processes this user may look at.
pub fn images() -> Vec<String> {
    let mut ids = vec![0u32; 4096];
    let mut bytes = 0u32;
    // SAFETY: the buffer carries its size in bytes.
    if unsafe { EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut bytes) }.is_err() {
        return vec![];
    }
    ids.truncate(bytes as usize / 4);
    ids.into_iter().filter(|id| *id != 0).filter_map(image).collect()
}

fn image(pid: u32) -> Option<String> {
    // SAFETY: the handle is owned; the buffer carries its length.
    unsafe {
        let h = Handle::ok(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).ok()?;
        Some(from_wide(&b[..n as usize]))
    }
}

fn is_dock(path: &str) -> bool {
    path.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(EXE))
}

/// Program file of the Dock that is running, if one is.
pub fn running() -> Option<String> {
    images().into_iter().find(|p| is_dock(p))
}

/// Folders this app may have brought a Dock into: beside the copy that runs, and where the
/// installer puts the app.
fn care_dirs() -> Vec<String> {
    let mut v = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.display().to_string())) {
        v.push(d);
    }
    let installed = format!(r"{}\DNMINH Care", files::user_programs());
    if !v.iter().any(|d| d.eq_ignore_ascii_case(&installed)) {
        v.push(installed);
    }
    v
}

/// The Dock's program on this computer: the one that runs, else a copy at a known place.
pub fn find() -> Option<String> {
    let dirs = care_dirs();
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    dock::locate(running().as_deref(), &dirs, files::exists)
}

/// Runs the Dock's program with these words and waits for it. None when it could not start or
/// did not end in time; then the process this call started is ended, and no other.
pub fn run(exe: &str, args: &[String], most: Duration) -> Option<i32> {
    let dir = Path::new(exe).parent()?;
    let mut child = Command::new(exe)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .ok()?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if began.elapsed() < most => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// Asks the Dock what it is doing. None when the program gave no answer that can be read.
pub fn state(exe: &str) -> Option<State> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(format!("dock-state-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let code = run(exe, &["--state".to_owned(), file.display().to_string()], Duration::from_secs(4));
    let text = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    // 0: a Dock runs. 3: none runs, the settings on disk are told all the same.
    matches!(code, Some(0 | 3)).then_some(text).flatten().and_then(|t| State::parse(&t))
}

pub fn set(exe: &str, s: Setting) -> Outcome {
    Outcome::of(run(exe, &s.args(), Duration::from_secs(4)))
}

/// Opens the Dock's own settings.
pub fn panel(exe: &str) -> Outcome {
    Outcome::of(run(exe, &["--panel".to_owned()], Duration::from_secs(4)))
}

/// Starts the Dock and lets it run on.
pub fn start(exe: &str) -> bool {
    let Some(dir) = Path::new(exe).parent() else { return false };
    Command::new(exe).current_dir(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

// ---- what starts the Dock at sign-in ---------------------------------------------------------

fn root() -> windows::core::Result<ITaskFolder> {
    // SAFETY: COM is initialised by the calling thread.
    unsafe { startup::service()?.GetFolder(&BSTR::from(r"\")) }
}

/// Program a sign-in task of this name starts. None when there is no such task.
pub fn task_target(name: &str) -> Option<String> {
    // SAFETY: plain COM getters.
    unsafe {
        let actions = root().ok()?.GetTask(&BSTR::from(name)).ok()?.Definition().ok()?.Actions().ok()?;
        let exec: IExecAction = actions.get_Item(1).ok()?.cast().ok()?;
        let mut p = BSTR::new();
        exec.Path(&mut p).ok()?;
        Some(p.to_string().trim_matches('"').to_owned())
    }
}

/// Makes the task of this name start `exe --auto` when this user signs in. An existing task
/// keeps its trigger and settings; only what it runs changes.
pub fn point_task(name: &str, exe: &str) -> windows::core::Result<()> {
    let dir = Path::new(exe).parent().map(|p| p.display().to_string()).unwrap_or_default();
    // SAFETY: plain COM calls; every string outlives its call.
    unsafe {
        let service = startup::service()?;
        let root = service.GetFolder(&BSTR::from(r"\"))?;
        let def = match root.GetTask(&BSTR::from(name)) {
            Ok(t) => t.Definition()?,
            Err(_) => {
                let d = service.NewTask(0)?;
                let p = d.Principal()?;
                p.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN)?;
                p.SetRunLevel(TASK_RUNLEVEL_LUA)?;
                let s = d.Settings()?;
                s.SetDisallowStartIfOnBatteries(VARIANT_FALSE)?;
                s.SetStopIfGoingOnBatteries(VARIANT_FALSE)?;
                s.SetExecutionTimeLimit(&BSTR::from("PT0S"))?;
                s.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW)?;
                s.SetPriority(4)?;
                let t: ILogonTrigger = d.Triggers()?.Create(TASK_TRIGGER_LOGON)?.cast()?;
                let user = format!(r"{}\{}", super::env("USERDOMAIN"), super::env("USERNAME"));
                t.SetUserId(&BSTR::from(user.trim_start_matches('\\')))?;
                d
            }
        };
        let actions = def.Actions()?;
        actions.Clear()?;
        let exec: IExecAction = actions.Create(TASK_ACTION_EXEC)?.cast()?;
        exec.SetPath(&BSTR::from(exe))?;
        exec.SetArguments(&BSTR::from("--auto"))?;
        exec.SetWorkingDirectory(&BSTR::from(dir))?;
        let none = VARIANT::default();
        root.RegisterTaskDefinition(&BSTR::from(name), &def, TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)?;
        root.GetTask(&BSTR::from(name))?.SetEnabled(VARIANT_BOOL::from(true))
    }
}

pub fn remove_task(name: &str) -> windows::core::Result<()> {
    // SAFETY: plain COM call.
    unsafe { root()?.DeleteTask(&BSTR::from(name), 0) }
}

fn spare_link() -> Option<String> {
    files::startup_user().map(|d| format!(r"{d}\{LINK}")).filter(|l| files::exists(l))
}

/// Where the spare shortcut leads, when it is there.
fn link_target(at: &str) -> Option<String> {
    // SAFETY: COM is ready on this thread; buffers carry their length.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(W::new(at).p(), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(from_wide(&b))
    }
}

fn point_link(at: &str, exe: &str) -> windows::core::Result<()> {
    let dir = Path::new(exe).parent().map(|p| p.display().to_string()).unwrap_or_default();
    // SAFETY: COM is ready on this thread; the strings outlive the calls.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(W::new(exe).p())?;
        l.SetArguments(W::new("--auto").p())?;
        l.SetWorkingDirectory(W::new(&dir).p())?;
        l.cast::<IPersistFile>()?.Save(W::new(at).p(), true)
    }
}

// ---- bringing the Dock in and taking it out --------------------------------------------------

/// What the installer needs to know about this computer. Reads only.
pub fn machine() -> Machine {
    let all = images();
    let running = all.iter().find(|p| is_dock(p)).cloned();
    let dirs = care_dirs();
    let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
    Machine {
        found: if running.is_some() { None } else { dock::locate(None, &dirs, files::exists) },
        rival: dock::rival(all.iter().map(String::as_str)).map(str::to_owned),
        startup: task_target(TASK),
        running,
    }
}

/// Does any process run from this program file?
pub fn runs_from(exe: &str) -> bool {
    images().iter().any(|p| p.eq_ignore_ascii_case(exe))
}

fn wait_gone(exe: &str, seconds: u32) -> bool {
    let began = Instant::now();
    loop {
        if !runs_from(exe) {
            return true;
        }
        if began.elapsed() >= Duration::from_secs(seconds as u64) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Carries a plan out, step by step. `carried` is the Dock this installer holds; `place` writes
/// a program file the careful way. When a step fails after the Dock was asked to leave, the Dock
/// that ran before is started again, so the user is never left without a bar.
pub fn carry_out(plan: &Plan, carried: Option<&[u8]>, place: impl Fn(&[u8], &Path) -> std::io::Result<()>) -> Result<(), String> {
    let mut left: Option<&str> = None;
    let back = |left: Option<&str>, why: String| -> String {
        if let Some(exe) = left.filter(|e| files::exists(e)) {
            start(exe);
        }
        why
    };
    for step in &plan.steps {
        match step {
            Step::MakeDir(d) => std::fs::create_dir_all(d).map_err(|e| back(left, format!("Không tạo được thư mục cho Lụa Dock: {e}")))?,
            Step::CopyIfMissing { from, to } => {
                if files::exists(from) && !files::exists(to) {
                    std::fs::copy(from, to).map_err(|e| back(left, format!("Không chép được cấu hình của Lụa Dock: {e}")))?;
                }
            }
            Step::Exit(exe) => {
                left = Some(exe);
                // The Dock hands the taskbar back while it leaves.
                let _ = run(exe, &["--exit".to_owned()], Duration::from_secs(10));
            }
            Step::WaitGone(seconds) => {
                if left.is_some_and(|exe| !wait_gone(exe, *seconds)) {
                    // It is still there: nothing was replaced, and nothing needs to be started again.
                    return Err("Lụa Dock chưa thoát nên chưa thay tệp".to_owned());
                }
            }
            Step::Place(to) => {
                let bytes = carried.ok_or_else(|| back(left, "Bộ cài này không mang theo Lụa Dock".to_owned()))?;
                place(bytes, Path::new(to)).map_err(|e| back(left, format!("Không ghi được Lụa Dock: {e}")))?;
            }
            Step::PointStartup(exe) => {
                // The Dock still starts by hand when Windows refuses; say so, and go on.
                let task = point_task(TASK, exe);
                if let Some(l) = spare_link() {
                    let _ = point_link(&l, exe);
                }
                if let Err(e) = task {
                    start(exe);
                    return Err(format!("Lụa Dock đã vào chỗ mới nhưng Windows chưa cho đổi tác vụ khởi động: {}", e.message()));
                }
            }
            Step::Start(exe) => {
                if !start(exe) {
                    return Err(back(left, "Không mở lại được Lụa Dock".to_owned()));
                }
                left = None;
            }
            Step::RemoveStartup(exe) => {
                if task_target(TASK).is_some_and(|t| t.eq_ignore_ascii_case(exe)) {
                    let _ = remove_task(TASK);
                }
                if let Some(l) = spare_link().filter(|l| link_target(l).is_some_and(|t| t.eq_ignore_ascii_case(exe))) {
                    let _ = std::fs::remove_file(l);
                }
            }
            Step::RemoveFile(f) => {
                // A program that has only just ended is held by Windows for a moment longer.
                for _ in 0..30 {
                    if !files::exists(f) || std::fs::remove_file(f).is_ok() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            Step::RemoveDir(d) => {
                // The Dock leaves a few notes of its own; they are of no use without it.
                if !files::exists(&format!(r"{d}\{EXE}")) {
                    for name in ["restore.txt", "kinh.txt", "kinh-tat.txt", "session.log"] {
                        let _ = std::fs::remove_file(format!(r"{d}\{name}"));
                    }
                }
                let _ = std::fs::remove_dir(d);
            }
        }
    }
    Ok(())
}
