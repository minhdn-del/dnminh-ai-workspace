//! Which apps have windows, which one is in front, and closing them.

use super::from_wide;
use std::collections::{HashMap, HashSet};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug)]
pub struct WindowInfo {
    /// Every window of this process is minimised.
    pub minimized: bool,
}

fn class_of(h: HWND) -> String {
    let mut b = [0u16; 128];
    // SAFETY: buffer carries its length.
    let n = unsafe { GetClassNameW(h, &mut b) };
    from_wide(&b[..n.max(0) as usize])
}

pub fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: valid out pointer.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// Store apps sit inside a frame owned by another process; find the real one.
fn owner_pid(h: HWND) -> u32 {
    let frame = pid_of(h);
    if class_of(h) != "ApplicationFrameWindow" {
        return frame;
    }
    unsafe extern "system" fn child(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l points at the array below for the whole enumeration.
        let s = unsafe { &mut *(l.0 as *mut [u32; 2]) };
        let p = pid_of(h);
        if p != s[0] && class_of(h) == "Windows.UI.Core.CoreWindow" {
            s[1] = p;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut s = [frame, 0];
    // SAFETY: callback only runs during this call.
    unsafe {
        let _ = EnumChildWindows(Some(h), Some(child), LPARAM(&mut s as *mut _ as isize));
    }
    if s[1] != 0 {
        s[1]
    } else {
        frame
    }
}

/// Would this window show up on the taskbar?
fn on_taskbar(h: HWND) -> bool {
    // SAFETY: read-only queries on a window handle.
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if ex & WS_EX_TOOLWINDOW.0 != 0 || owned && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        // Asking one of our own windows would wait for the interface thread, and that thread
        // waits for this one while the app is closing.
        if pid_of(h) != GetCurrentProcessId() && GetWindowTextLengthW(h) == 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 {
            // The shell also hides windows on other virtual desktops; those still count.
            let other_desktop = cloaked == 2 && !matches!(class_of(h).as_str(), "ApplicationFrameWindow" | "Windows.UI.Core.CoreWindow");
            if !other_desktop {
                return false;
            }
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).is_ok() && (IsIconic(h).as_bool() || r.right - r.left > 1 && r.bottom - r.top > 1)
    }
}

pub fn windows() -> HashMap<u32, WindowInfo> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if on_taskbar(h) {
            // SAFETY: l points at the map below for the whole enumeration.
            let m = unsafe { &mut *(l.0 as *mut HashMap<u32, WindowInfo>) };
            // SAFETY: read-only query.
            let min = unsafe { IsIconic(h) }.as_bool();
            m.entry(owner_pid(h)).and_modify(|w| w.minimized &= min).or_insert(WindowInfo { minimized: min });
        }
        BOOL(1)
    }
    let mut m: HashMap<u32, WindowInfo> = HashMap::new();
    // SAFETY: callback only runs during this call.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut m as *mut _ as isize));
    }
    m
}

pub fn foreground_pid() -> Option<u32> {
    // SAFETY: no arguments.
    let h = unsafe { GetForegroundWindow() };
    (!h.is_invalid()).then(|| owner_pid(h))
}

/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: struct carries its size.
    unsafe {
        if GetLastInputInfo(&mut i).as_bool() {
            windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) / 1000
        } else {
            0
        }
    }
}

/// `background`: also use the shutdown handshake that tray apps understand.
pub fn ask_to_close(pids: &[(u32, u64)], background: bool) {
    struct Job {
        pids: HashSet<u32>,
        windows: Vec<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: l points at the job below for the whole enumeration.
        let j = unsafe { &mut *(l.0 as *mut Job) };
        if j.pids.contains(&owner_pid(h)) {
            j.windows.push(h);
        }
        BOOL(1)
    }
    let mut j = Job { pids: pids.iter().map(|p| p.0).collect(), windows: vec![] };
    const CLOSE_APP: LPARAM = LPARAM(1); // ENDSESSION_CLOSEAPP
                                         // SAFETY: messages carry no pointers; the callback only runs during EnumWindows.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut j as *mut _ as isize));
        for &h in &j.windows {
            if on_taskbar(h) {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            } else if background {
                let mut ok = 0usize;
                let flags = SMTO_ABORTIFHUNG | SMTO_BLOCK;
                let sent = SendMessageTimeoutW(h, WM_QUERYENDSESSION, WPARAM(0), CLOSE_APP, flags, 700, Some(&mut ok));
                if sent.0 != 0 && ok != 0 {
                    let _ = SendMessageTimeoutW(h, WM_ENDSESSION, WPARAM(1), CLOSE_APP, flags, 700, None);
                }
            }
        }
    }
}
