//! The icon next to the clock.

use super::mail::WM_TRAY;
use crate::sys::wide;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Tray {
    hwnd: HWND,
    there: bool,
    tip: String,
}

fn copy(to: &mut [u16], text: &str) {
    let w = wide(text);
    let n = w.len().min(to.len());
    to[..n].copy_from_slice(&w[..n]);
    if let Some(last) = to.last_mut() {
        *last = 0;
    }
}

impl Tray {
    pub fn new(hwnd: HWND) -> Tray {
        Tray { hwnd, there: false, tip: "DNMINH Care".into() }
    }

    pub fn is_there(&self) -> bool {
        self.there
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() };
        copy(&mut d.szTip, &self.tip);
        d
    }

    /// Adds the icon, or adds it again after Explorer restarted.
    pub fn add(&mut self) {
        let mut d = self.data();
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = WM_TRAY;
        // SAFETY: the struct carries its size; the shared icon is never destroyed.
        unsafe {
            let size = GetSystemMetrics(SM_CXSMICON);
            let me = GetModuleHandleW(None).map(Into::into).ok();
            d.hIcon = LoadImageW(me, PCWSTR(std::ptr::without_provenance(1)), IMAGE_ICON, size, size, LR_SHARED)
                .map(|h| HICON(h.0))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default();
            self.there = Shell_NotifyIconW(NIM_ADD, &d).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &d).as_bool();
            d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
        }
    }

    pub fn tip(&mut self, text: &str) {
        if self.tip != text {
            self.tip = text.to_owned();
            let mut d = self.data();
            d.uFlags = NIF_TIP | NIF_SHOWTIP;
            // SAFETY: as above.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
            }
        }
    }

    /// One short Windows notification.
    pub fn say(&self, title: &str, text: &str) {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        // Without a body Windows shows nothing, so a lone title moves there.
        let (head, body) = if text.is_empty() { ("", title) } else { (title, text) };
        copy(&mut d.szInfoTitle, head);
        copy(&mut d.szInfo, body);
        d.dwInfoFlags = NIIF_NONE | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
        // SAFETY: as above.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn remove(&mut self) {
        // SAFETY: as above.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
        self.there = false;
    }
}

/// Shows the menu and returns what was picked: 1 open, 2 free memory, 3 quit.
pub fn menu(hwnd: HWND, x: i32, y: i32) -> u32 {
    // SAFETY: the menu is destroyed before returning.
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Mở DNMINH Care"));
        let _ = AppendMenuW(m, MF_STRING, 2, w!("Tối ưu RAM"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(m, MF_STRING, 3, w!("Thoát"));
        let _ = SetMenuDefaultItem(m, 1, 0);
        // The menu only closes on an outside click when our window is in front.
        let _ = SetForegroundWindow(hwnd);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, x, y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, Default::default(), Default::default());
        let _ = DestroyMenu(m);
        r.0 as u32
    }
}
