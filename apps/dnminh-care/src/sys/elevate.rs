//! Runs single, fixed tasks with administrator rights after Windows asks the user.
//!
//! The app itself never runs elevated. It starts a short-lived copy with one of the task names
//! below. The copy answers through its exit code, so nothing can be tampered with; only the
//! reading of the file tables answers through a pipe, and tells nothing the asker could not see.

use super::reg::HKLM;
use super::{junk, startup, Com, Handle, W};
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

const FAILED: u32 = 0xE000_0001;

/// Quotes one argument following the rules CommandLineToArgvW reverses.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in s.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                slashes = 0;
                out.push('"');
                continue;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', slashes));
                slashes = 0;
            }
        }
        if c != '\\' {
            out.push(c);
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

/// Starts a program. None when that failed or the user declined; the handle can be missing.
fn begin(exe: &str, args: &str, admin: bool, hide: bool) -> Option<Option<Handle>> {
    let (f, a) = (W::new(exe), W::new(args));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: HWND::default(),
        lpVerb: if admin { w!("runas") } else { w!("open") },
        lpFile: f.p(),
        lpParameters: a.p(),
        nShow: if hide { SW_HIDE.0 } else { SW_SHOWNORMAL.0 },
        ..Default::default()
    };
    // SAFETY: strings outlive the call; the process handle is owned by the guard.
    unsafe {
        ShellExecuteExW(&mut i).ok()?;
        Some((!i.hProcess.is_invalid()).then_some(Handle(i.hProcess)))
    }
}

fn launch(exe: &str, args: &str, admin: bool, wait: bool) -> Option<u32> {
    let Some(h) = begin(exe, args, admin, wait)?.filter(|_| wait) else { return Some(0) };
    // SAFETY: the handle is alive.
    unsafe {
        WaitForSingleObject(h.0, INFINITE);
        let mut code = FAILED;
        GetExitCodeProcess(h.0, &mut code).ok()?;
        Some(code)
    }
}

/// Does this process have administrator rights already?
pub fn is_admin() -> bool {
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut t = Default::default();
    let mut e = TOKEN_ELEVATION::default();
    let mut n = 0;
    // SAFETY: buffer and size match; the token is closed by the guard.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() {
            return false;
        }
        let t = Handle(t);
        GetTokenInformation(t.0, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok()
            && e.TokenIsElevated != 0
    }
}

/// Starts another program normally; it may ask for elevation by itself.
pub fn start(exe: &str, args: &str) -> bool {
    !exe.is_empty() && launch(exe, args, false, false).is_some()
}

/// Runs a task as administrator. None when the user declined.
fn run(args: &[&str]) -> Option<u32> {
    let exe = std::env::current_exe().ok()?;
    let line: Vec<String> = args.iter().map(|a| quote(a)).collect();
    launch(exe.to_str()?, &line.join(" "), true, true).filter(|c| *c < 0xC000_0000)
}

/// Starts a task as administrator without waiting for it. None when the user declined.
pub fn spawn(args: &[&str]) -> Option<Handle> {
    let exe = std::env::current_exe().ok()?;
    let line: Vec<String> = args.iter().map(|a| quote(a)).collect();
    begin(exe.to_str()?, &line.join(" "), true, true)?
}

/// Cleans the system folders and returns the bytes freed.
pub fn clean(ids: &[&str]) -> Option<u64> {
    let mut a = vec!["--admin", "clean"];
    a.extend(ids);
    run(&a).map(|mb| mb as u64 * 1024 * 1024)
}

/// Switches a machine-wide startup entry.
pub fn startup(e: &startup::Entry, on: bool) -> bool {
    let (part, id) = match &e.source {
        startup::Source::Machine(false) => ("Run", e.id.as_str()),
        startup::Source::Machine(true) => ("Run32", e.id.as_str()),
        startup::Source::Folder(true) => ("StartupFolder", e.id.as_str()),
        startup::Source::Task(p) => ("Task", p.as_str()),
        _ => return false,
    };
    run(&["--admin", "startup", part, if on { "on" } else { "off" }, id]) == Some(0)
}

/// Entry point of the elevated copy. Only the tasks listed here exist.
pub fn main(args: &[String]) -> u32 {
    let _com = Com::new();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["clean", ids @ ..] => {
            let mut bytes = 0;
            for id in ids {
                if junk::KINDS.iter().any(|k| k.id == *id && k.admin) {
                    bytes += junk::clean(id).bytes;
                }
            }
            (bytes / (1024 * 1024)).min(0x3FFF_FFFF) as u32
        }
        ["startup", part @ ("Run" | "Run32" | "StartupFolder"), sw @ ("on" | "off"), id] => {
            startup::approve(HKLM, part, id, *sw == "on").map_or(FAILED, |_| 0)
        }
        ["startup", "Task", sw @ ("on" | "off"), path] => startup::set_task(path, *sw == "on").map_or(FAILED, |_| 0),
        ["mft", pipe] => {
            if super::mft::serve(pipe) {
                0
            } else {
                FAILED
            }
        }
        _ => FAILED,
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quoting() {
        assert_eq!(quote("a b"), r#""a b""#);
        assert_eq!(quote(r"C:\x\"), r#""C:\x\\""#);
        assert_eq!(quote(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quote(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(quote(r"\a\b"), r#""\a\b""#);
    }
}
