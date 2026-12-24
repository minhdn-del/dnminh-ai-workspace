//! Puts the app in place and takes it away again.
//!
//! The installer is this same program under a name that contains "setup": one small file,
//! nothing to unpack, no administrator rights.

use super::window::{CLASS, WM_LEAVE};
use crate::sys::reg::{Key, HKCU};
use crate::sys::{data_dir, elevate, files, startup, Com, Handle, W};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Interface};
use windows::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Storage::FileSystem::{DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, CREATE_NO_WINDOW, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW};

const NAME: &str = "DNMINH Care";
const EXE: &str = "dnminh-care.exe";
const LINK: &str = "DNMINH Care.lnk";
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\DNMINH Care";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Choice {
    pub autostart: bool,
    pub desktop: bool,
}

fn dir() -> PathBuf {
    PathBuf::from(files::user_programs()).join(NAME)
}
fn exe() -> PathBuf {
    dir().join(EXE)
}
fn menu_link() -> Option<PathBuf> {
    files::start_menu().map(|d| Path::new(&d).join(LINK))
}
fn desktop_link() -> Option<PathBuf> {
    files::desktop().map(|d| Path::new(&d).join(LINK))
}
pub fn has_desktop_link() -> bool {
    desktop_link().is_some_and(|l| l.exists())
}

/// Version on this computer, if any.
pub fn installed() -> Option<String> {
    if !exe().exists() {
        return None;
    }
    Key::read(HKCU, ENTRY)?.string("DisplayVersion")
}

/// Was this copy started as an installer? Browsers may have added " (1)" to its name.
pub fn is_setup() -> bool {
    let me = std::env::current_exe().unwrap_or_default();
    me.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup"))
}

/// Asks a running copy to finish what it is doing, and waits for it.
fn stop_running() {
    // SAFETY: plain calls on our own window and process.
    unsafe {
        for _ in 0..5 {
            let Ok(h) = FindWindowW(CLASS, None) else { return };
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let p = Handle::ok(OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid));
            let _ = PostMessageW(Some(h), WM_LEAVE, WPARAM(0), LPARAM(0));
            match p {
                Some(p) if WaitForSingleObject(p.0, 25_000) != WAIT_OBJECT_0 => {
                    let _ = TerminateProcess(p.0, 1);
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(800)),
            }
        }
    }
}

/// Tries again for a while: virus scanners like to hold a new program for a moment.
fn patiently<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..40 {
        if let Ok(v) = f() {
            return Ok(v);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    f()
}

/// Writes the new program beside the old one, then swaps them.
fn place(bytes: &[u8], to: &Path) -> std::io::Result<()> {
    let (new, old) = (to.with_extension("new"), to.with_extension("old"));
    std::fs::write(&new, bytes)?;
    if to.exists() {
        // A copy that still runs can be renamed, but not replaced.
        let _ = std::fs::remove_file(&old);
        patiently(|| std::fs::rename(to, &old))?;
    }
    patiently(|| std::fs::rename(&new, to))?;
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Clears away the copy an update could not delete, because Windows or a virus scanner
/// still held it for a moment after it had stopped.
pub fn tidy() {
    let old = exe().with_extension("old");
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        for wait in [0, 2, 5, 15, 60] {
            std::thread::sleep(Duration::from_secs(wait));
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
        }
    });
}

fn link(at: &Path, target: &Path) -> windows::core::Result<()> {
    let text = |p: &Path| W::new(&p.to_string_lossy());
    // SAFETY: COM is ready on this thread; the strings outlive the calls.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(text(target).p())?;
        l.SetWorkingDirectory(text(target.parent().unwrap_or(target)).p())?;
        l.SetDescription(w!("Giữ máy nhẹ và gọn"))?;
        l.cast::<IPersistFile>()?.Save(text(at).p(), true)
    }
}

fn register(exe: &Path, bytes: usize) -> windows::core::Result<()> {
    let k = Key::write(HKCU, ENTRY)?;
    let path = exe.display().to_string();
    // SAFETY: no arguments.
    let t = unsafe { GetLocalTime() };
    for (name, value) in [
        ("DisplayName", NAME.to_owned()),
        ("DisplayVersion", VERSION.to_owned()),
        ("DisplayIcon", path.clone()),
        ("Publisher", "DNMINH".to_owned()),
        ("InstallDate", format!("{:04}{:02}{:02}", t.wYear, t.wMonth, t.wDay)),
        ("InstallLocation", dir().display().to_string()),
        ("UninstallString", format!("\"{path}\" --uninstall")),
        ("QuietUninstallString", format!("\"{path}\" --uninstall --silent")),
    ] {
        k.set_string(name, &value)?;
    }
    k.set_dword("EstimatedSize", (bytes / 1024) as u32)?;
    k.set_dword("NoModify", 1)?;
    k.set_dword("NoRepair", 1)
}

/// Copies this program into place. Settings from an earlier version stay.
pub fn install(c: &Choice) -> Result<(), String> {
    let _com = Com::new();
    let me = std::env::current_exe().and_then(std::fs::read).map_err(|e| format!("Không đọc được file cài: {e}"))?;
    stop_running();
    let exe = exe();
    std::fs::create_dir_all(dir()).and_then(|_| place(&me, &exe)).map_err(|e| format!("Không ghi được: {e}"))?;
    register(&exe, me.len()).map_err(|e| format!("Windows từ chối: {}", e.message()))?;
    if let Some(l) = menu_link() {
        link(&l, &exe).map_err(|e| format!("Không tạo được lối tắt: {}", e.message()))?;
    }
    if let Some(l) = desktop_link() {
        if c.desktop {
            let _ = link(&l, &exe);
        } else {
            let _ = std::fs::remove_file(l);
        }
    }
    startup::set_own_to(c.autostart.then(|| exe.display().to_string()).as_deref());
    Ok(())
}

/// Starts the installed app and waits until its window is there.
pub fn open() {
    let path = exe().display().to_string();
    if elevate::is_admin() {
        // Through Explorer the app starts with normal rights.
        elevate::start(&format!(r"{}\explorer.exe", crate::sys::windir()), &elevate::quote(&path));
    } else {
        elevate::start(&path, "");
    }
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(50));
        // SAFETY: plain queries.
        if unsafe { FindWindowW(CLASS, None).is_ok_and(|h| IsWindowVisible(h).as_bool()) } {
            break;
        }
    }
}

/// First half of removing: a program cannot delete itself while it runs, so a copy outside
/// the folder does it.
pub fn leave(wipe: bool) -> std::io::Result<()> {
    let copy = std::env::temp_dir().join(format!("dnminh-care-remove-{}.exe", std::process::id()));
    std::fs::write(&copy, std::fs::read(std::env::current_exe()?)?)?;
    // The copy keeps this handle, and Windows deletes the file once the last one is closed.
    let hold = std::fs::OpenOptions::new()
        .access_mode(FILE_GENERIC_READ.0 | DELETE.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(&copy)?;
    // SAFETY: the handle is open for the duration of the call.
    unsafe { SetHandleInformation(HANDLE(hold.as_raw_handle()), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    Command::new(&copy).args(["--remove", if wipe { "all" } else { "keep" }]).current_dir(std::env::temp_dir()).spawn()?;
    Ok(())
}

/// Windows deletes this copy when the last handle to it closes, but not while it still runs.
/// So a small system tool inherits one and ends right after us, when its input closes.
fn outlive() {
    let tool = format!(r"{}\System32\sort.exe", crate::sys::windir());
    let quiet = Stdio::null;
    let child = Command::new(tool).stdin(Stdio::piped()).stdout(quiet()).stderr(quiet()).creation_flags(CREATE_NO_WINDOW.0).spawn();
    std::mem::forget(child);
}

/// Second half, in that copy.
pub fn remove(wipe: bool) -> bool {
    let _com = Com::new();
    stop_running();
    let exe = exe();
    let gone = patiently(|| if exe.exists() { std::fs::remove_file(&exe) } else { Ok(()) }).is_ok();
    for part in ["new", "old"] {
        let _ = std::fs::remove_file(exe.with_extension(part));
    }
    // Only when empty: anything else in there is not ours.
    let _ = patiently(|| if dir().exists() { std::fs::remove_dir(dir()) } else { Ok(()) });
    for l in [menu_link(), desktop_link()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    startup::set_own_to(None);
    outlive();
    if gone {
        Key::remove(HKCU, ENTRY);
        if wipe {
            let _ = std::fs::remove_dir_all(data_dir());
        }
    }
    gone
}
