//! Window ownership is verified from native process identity, never page content.
use super::{command_profile, launch_arguments};
use crate::models::ai_browser::{BrowserKind, BrowserLaunchMode, BrowserOpenAction};
use ::windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone)]
struct ProcessIdentity {
    pid: Pid,
    started_at: u64,
    executable: PathBuf,
    directory: PathBuf,
}

#[derive(Default)]
struct ProfileRuntime {
    process: Option<ProcessIdentity>,
    hwnd: Option<isize>,
    pending_since: Option<Instant>,
    last_request: Option<(String, BrowserLaunchMode, Instant)>,
}

static RUNTIMES: LazyLock<Mutex<HashMap<PathBuf, Arc<Mutex<ProfileRuntime>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static EXECUTABLES: LazyLock<Mutex<HashMap<BrowserKind, PathBuf>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn browser_executable(kind: BrowserKind) -> Option<PathBuf> {
    let mut cached = EXECUTABLES.lock().ok()?;
    if let Some(path) = cached.get(&kind).filter(|path| path.is_file()) {
        return Some(path.clone());
    }
    cached.remove(&kind);
    let relative = match kind {
        BrowserKind::Chrome => "Google/Chrome/Application/chrome.exe",
        BrowserKind::Edge => "Microsoft/Edge/Application/msedge.exe",
    };
    let selected = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join(relative))
        .find(|path| path.is_file())?;
    cached.insert(kind, selected.clone());
    Some(selected)
}

fn process_details() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_cmd(UpdateKind::Always)
}

fn canonical_key(path: &Path) -> Option<String> {
    // Windows uses case-insensitive paths. Canonicalize first to resolve aliases.
    path.canonicalize()
        .ok()
        .map(|path| path.to_string_lossy().to_lowercase())
}

fn same_path(left: &Path, right: &Path) -> bool {
    match (canonical_key(left), canonical_key(right)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn matching_process(process: &Process, executable: &Path, directory: &Path) -> bool {
    process
        .exe()
        .is_some_and(|path| same_path(path, executable))
        && command_profile(process.cmd()).is_some_and(|path| same_path(&path, directory))
}

fn identity(process: &Process, executable: &Path, directory: &Path) -> ProcessIdentity {
    ProcessIdentity {
        pid: process.pid(),
        started_at: process.start_time(),
        executable: executable.into(),
        directory: directory.into(),
    }
}

fn validate_process(cached: &ProcessIdentity) -> bool {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[cached.pid]),
        true,
        process_details(),
    );
    system.process(cached.pid).is_some_and(|process| {
        process.start_time() == cached.started_at
            && matching_process(process, &cached.executable, &cached.directory)
    })
}

fn find_process(executable: &Path, directory: &Path) -> Option<ProcessIdentity> {
    let mut system = System::new();
    // Only native process metadata; no PowerShell, browser automation, or HTTP endpoint.
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let filename = executable.file_name()?;
    let candidates: Vec<_> = system
        .processes()
        .values()
        .filter(|process| {
            process
                .name()
                .to_string_lossy()
                .eq_ignore_ascii_case(&filename.to_string_lossy())
        })
        .map(Process::pid)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&candidates),
        true,
        process_details(),
    );
    candidates
        .into_iter()
        .filter_map(|pid| system.process(pid))
        .find(|process| matching_process(process, executable, directory))
        .map(|process| identity(process, executable, directory))
}

fn owned_window(hwnd: HWND, pid: Pid) -> bool {
    unsafe {
        if !IsWindow(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
        if owner != pid.as_u32() {
            return false;
        }
        let mut class = [0_u16; 128];
        let length = GetClassNameW(hwnd, &mut class);
        length > 0 && String::from_utf16_lossy(&class[..length as usize]) == "Chrome_WidgetWin_1"
    }
}

struct WindowSearch {
    pid: Pid,
    hwnd: Option<HWND>,
}

unsafe extern "system" fn visit_window(hwnd: HWND, parameter: LPARAM) -> BOOL {
    // EnumWindows invokes this synchronously; the search value remains on the caller's stack.
    let search = &mut *(parameter.0 as *mut WindowSearch);
    if owned_window(hwnd, search.pid) {
        search.hwnd = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

fn find_window(pid: Pid, cached: Option<isize>) -> Option<HWND> {
    // Prefer the frontmost valid window in this profile; a bookmark can create another window.
    let foreground = unsafe { GetForegroundWindow() };
    if owned_window(foreground, pid) {
        return Some(foreground);
    }
    let mut search = WindowSearch { pid, hwnd: None };
    unsafe {
        // A false callback return intentionally ends enumeration after finding a match.
        let _ = EnumWindows(
            Some(visit_window),
            LPARAM(&mut search as *mut WindowSearch as isize),
        );
    }
    // EnumWindows follows Z order, so a recently used bookmark window wins over an older cached one.
    search.hwnd.or_else(|| {
        cached
            .map(|raw| HWND(raw as *mut std::ffi::c_void))
            .filter(|hwnd| owned_window(*hwnd, pid))
    })
}

fn focus(hwnd: HWND) -> Result<(), String> {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        if GetForegroundWindow() == hwnd || SetForegroundWindow(hwnd).as_bool() {
            return Ok(());
        }
    }
    Err("AI_BROWSER_FOCUS_FAILED: Windows did not allow bringing this window forward. Select it from the taskbar, then retry.".into())
}

fn existing_window(
    state: &mut ProfileRuntime,
    executable: &Path,
    directory: &Path,
) -> Option<HWND> {
    if state
        .process
        .as_ref()
        .is_some_and(|cached| same_path(&cached.executable, executable) && validate_process(cached))
    {
        return state
            .process
            .as_ref()
            .and_then(|process| find_window(process.pid, state.hwnd));
    }
    state.process = find_process(executable, directory);
    state.hwnd = None;
    state
        .process
        .as_ref()
        .and_then(|process| find_window(process.pid, None))
}

pub(super) fn open(
    kind: BrowserKind,
    directory: &Path,
    requested_url: Option<&str>,
    mode: BrowserLaunchMode,
) -> Result<BrowserOpenAction, String> {
    use std::os::windows::process::CommandExt;
    let requested_at = Instant::now();
    let executable = browser_executable(kind).ok_or_else(|| format!(
        "AI_BROWSER_UNAVAILABLE: Install {} in its standard location, then try again. Your personal browser profile will not be opened.", kind.display_name()
    ))?;
    let runtime = RUNTIMES
        .lock()
        .map_err(|_| "AI_BROWSER_LAUNCH_FAILED: Profile manager is busy.".to_string())?
        .entry(directory.to_path_buf())
        .or_default()
        .clone();
    // This lock is held by a blocking worker, never the app UI thread. Different profiles remain independent.
    let mut state = runtime
        .lock()
        .map_err(|_| "AI_BROWSER_LAUNCH_FAILED: This profile is busy.".to_string())?;
    let url = requested_url.unwrap_or("https://chatgpt.com/");
    let repeated_link = state
        .last_request
        .as_ref()
        .is_some_and(|(last, last_mode, at)| {
            requested_url.is_some()
                && last == url
                && *last_mode == mode
                && requested_at.saturating_duration_since(*at) < Duration::from_millis(900)
        });
    let existing = existing_window(&mut state, &executable, directory);
    if requested_url.is_none() || repeated_link {
        if let Some(hwnd) = existing {
            focus(hwnd)?;
            state.hwnd = Some(hwnd.0 as isize);
            state.pending_since = None;
            return Ok(BrowserOpenAction::Focused);
        }
    }
    if state
        .pending_since
        .is_some_and(|since| since.elapsed() < Duration::from_secs(15))
    {
        return Err(
            "AI_BROWSER_WINDOW_PENDING: This profile is still opening. Wait a moment, then retry."
                .into(),
        );
    }
    let child = Command::new(&executable)
        .args(launch_arguments(directory, url, mode))
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            format!(
                "AI_BROWSER_LAUNCH_FAILED: Could not open {}: {error}",
                kind.display_name()
            )
        })?;
    let launched_pid = Pid::from_u32(child.id());
    drop(child); // The browser owns its lifetime; closing the manager does not terminate chats.
    let started = Instant::now();
    state.pending_since = Some(started);
    state.last_request = Some((url.into(), mode, requested_at));
    // Browser launches may hand off to a pre-existing process. Do not trust spawn().id() alone.
    // Explicit links can legitimately create another window in the same verified profile.
    let mut system = System::new();
    while started.elapsed() < Duration::from_secs(6) {
        if state.process.is_none() {
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[launched_pid]),
                true,
                process_details(),
            );
            state.process = system
                .process(launched_pid)
                .filter(|process| matching_process(process, &executable, directory))
                .map(|process| identity(process, &executable, directory));
            if state.process.is_none() {
                state.process = find_process(&executable, directory);
            }
        }
        if let Some(process) = &state.process {
            if let Some(hwnd) = find_window(process.pid, None) {
                state.hwnd = Some(hwnd.0 as isize);
                state.pending_since = None;
                // The browser performs its normal activation for a newly opened link/window.
                return Ok(BrowserOpenAction::Opened);
            }
            if !validate_process(process) {
                state.process = None;
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err("AI_BROWSER_WINDOW_PENDING: The browser was started, but its window is not ready. Complete any browser setup and retry.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_process_identity_is_not_accepted() {
        let process = ProcessIdentity {
            pid: Pid::from_u32(std::process::id()),
            started_at: u64::MAX,
            executable: std::env::current_exe().unwrap(),
            directory: std::env::temp_dir(),
        };
        assert!(!validate_process(&process));
    }

    #[test]
    fn window_ownership_rejects_null_and_invalid_handles() {
        assert!(!owned_window(
            HWND(std::ptr::null_mut()),
            Pid::from_u32(std::process::id())
        ));
        assert!(!owned_window(
            HWND(1_usize as *mut std::ffi::c_void),
            Pid::from_u32(std::process::id())
        ));
    }
}
