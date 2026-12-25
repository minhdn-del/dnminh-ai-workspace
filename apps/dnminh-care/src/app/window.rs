//! The window: its frame, input, painting, and life in the notification area.

use super::mail::{self, Notice, WM_MAIL, WM_SHOW, WM_TRAY};
use super::setup::{self, Setup};
use super::{state, tray::Tray, App, Page};
use crate::sys::reg::{Key as Reg, HKCU, HKLM};
use crate::sys::{memory, W};
use crate::ui::ctx::{Input, Memory};
use crate::ui::{theme, Color, Gfx, Icon, Key, Rect, Ui};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::core::{w, Result, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::*;

#[cfg(not(feature = "demo"))]
pub const CLASS: PCWSTR = w!("DNMINH.Care");
/// The copy with made-up data is a program of its own: it never finds, wakes or closes the
/// installed one.
#[cfg(feature = "demo")]
pub const CLASS: PCWSTR = w!("DNMINH.Care.Demo");
/// Name that lets only one copy run.
#[cfg(not(feature = "demo"))]
pub const ONE: PCWSTR = w!(r"Local\DNMINH.Care");
#[cfg(feature = "demo")]
pub const ONE: PCWSTR = w!(r"Local\DNMINH.Care.Demo");
pub const SETUP_CLASS: PCWSTR = w!("DNMINH.Care.Setup");
/// Asks a running copy to end; used by the installer.
pub const WM_LEAVE: u32 = WM_APP + 4;
/// Marks a window that is on its way out, so a new copy does not try to wake it.
pub const LEAVING: PCWSTR = w!("DNMINH.Care.Leaving");

const CAPTION: f32 = 40.0;
const BUTTON: (f32, f32) = (46.0, 32.0);
const FRAME_TIMER: usize = 1;

/// How the program was asked to start.
pub struct Start {
    /// Page and tab to begin with.
    pub page: (Page, Option<usize>),
    pub hidden: bool,
    pub setup: Option<Setup>,
}

/// Things to do once the window state is no longer borrowed, because they send messages back.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    None,
    Default,
    Paint,
    Show,
    Hide,
    Menu(i32, i32),
    Quit,
    Command(u32),
}

struct Shell {
    hwnd: HWND,
    app: App,
    gfx: Option<Gfx>,
    mem: Memory,
    input: Input,
    /// First half of a character outside the basic plane.
    high: u16,
    tray: Tray,
    /// The last notification; a click on it leads to its page.
    about: Option<Notice>,
    dark: bool,
    hot: u32,
    down: u32,
    tracking: bool,
    asleep: bool,
    /// Started without a window.
    seen: bool,
    last: Instant,
    moving: bool,
    /// The small installer window: one size, no notification icon, nothing to remember.
    fixed: bool,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
    static TASKBAR: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

fn system_dark() -> bool {
    Reg::read(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.dword("AppsUseLightTheme"))
        .is_some_and(|v| v == 0)
}

/// Asks Windows to draw the notification-area menu in the same style. The two functions have
/// no names, only numbers that have stayed the same since Windows 10 version 1903.
fn dark_menus(dark: bool) {
    let build = Reg::read(HKLM, r"Software\Microsoft\Windows NT\CurrentVersion").and_then(|k| k.string("CurrentBuildNumber"));
    if build.and_then(|b| b.parse::<u32>().ok()).is_none_or(|b| b < 18362) {
        return;
    }
    // SAFETY: both functions take at most one number and are present from that build on.
    unsafe {
        let Ok(lib) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let (set, flush) =
            (GetProcAddress(lib, PCSTR(std::ptr::without_provenance(135))), GetProcAddress(lib, PCSTR(std::ptr::without_provenance(136))));
        if let (Some(set), Some(flush)) = (set, flush) {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            set(if dark { 2 } else { 3 });
            flush();
        }
    }
}

fn animations_off() -> bool {
    let mut on = BOOL(1);
    // SAFETY: the parameter is a BOOL as documented.
    unsafe {
        let _ =
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    !on.as_bool()
}

/// Screen pixels per unit of layout. The copy with made-up data can be told a scale, so that
/// pictures of it come out the same on any screen.
fn scale_of(hwnd: HWND) -> f32 {
    if cfg!(feature = "demo") {
        if let Some(s) = std::env::var("DNMINH_CARE_SCALE").ok().and_then(|v| v.parse::<f32>().ok()).filter(|s| (0.5..=4.0).contains(s)) {
            return s;
        }
    }
    // SAFETY: plain query.
    unsafe { GetDpiForWindow(hwnd) as f32 / 96.0 }
}

/// Thickness of the invisible sizing border.
fn frame(hwnd: HWND) -> i32 {
    // SAFETY: plain queries.
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

fn work_area(hwnd: HWND) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: valid struct with its size set.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
    }
    m.rcWork
}

impl Shell {
    fn scale(&self) -> f32 {
        scale_of(self.hwnd)
    }

    fn size(&self) -> (u32, u32) {
        let mut r = RECT::default();
        // SAFETY: valid out pointer.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32)
    }

    fn invalidate(&self) {
        // SAFETY: own window.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Follows the light or dark choice in the parts Windows draws.
    fn dress(&self) {
        let dark = BOOL(self.app.is_dark(self.dark) as i32);
        // SAFETY: value and size match the attribute.
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        }
        dark_menus(dark.as_bool());
    }

    fn paint(&mut self) {
        let (w, h) = self.size();
        if !self.app.shown || self.asleep || w == 0 || h == 0 {
            return;
        }
        if self.moving && self.last.elapsed().as_millis() < 14 {
            // One frame per screen refresh.
            // SAFETY: no arguments.
            unsafe {
                let _ = DwmFlush();
            }
        }
        self.last = Instant::now();
        if self.gfx.is_none() {
            self.gfx = Gfx::new().ok();
            self.mem.asked.clear();
        }
        let scale = self.scale();
        let t = if self.app.is_dark(self.dark) { theme::DARK } else { theme::LIGHT };
        let Some(g) = self.gfx.as_mut() else { return };
        g.scale = scale;
        if g.begin(self.hwnd, w, h, t.bg).is_err() {
            return;
        }
        let area = Rect::new(0.0, 0.0, w as f32 / scale, h as f32 / scale);
        let mut input = std::mem::take(&mut self.input);
        self.input.mouse = input.mouse;
        if self.hot != 0 {
            input.mouse = None;
        }
        let mut ui = Ui::new(g, &mut self.mem, t, input, area);
        self.app.draw(&mut ui);
        // SAFETY: plain query.
        let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
        caption(&mut ui, self.hot, self.down, zoomed, self.fixed);
        let next = ui.finish();
        if !g.end() {
            // The surface was lost; pictures live on it, so ask for them again.
            self.mem.asked.clear();
            self.invalidate();
            return;
        }
        self.moving = next == Some(0);
        // SAFETY: own window.
        unsafe {
            if self.app.leave {
                let _ = PostMessageW(Some(self.hwnd), WM_LEAVE, WPARAM(0), LPARAM(0));
            }
            let _ = KillTimer(Some(self.hwnd), FRAME_TIMER);
            match next {
                Some(0) => self.invalidate(),
                Some(ms) => {
                    SetTimer(Some(self.hwnd), FRAME_TIMER, ms.max(10), None);
                }
                None => {}
            }
        }
    }

    /// Which part of the frame a point belongs to.
    fn hit(&self, x: i32, y: i32) -> u32 {
        let mut p = POINT { x, y };
        // SAFETY: valid pointer.
        unsafe {
            let _ = ScreenToClient(self.hwnd, &mut p);
        }
        let s = self.scale();
        let (px, py, w) = (p.x as f32 / s, p.y as f32 / s, self.size().0 as f32 / s);
        // SAFETY: plain query.
        let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
        if self.fixed {
            let free = !self.mem.controls.iter().any(|r| r.contains((px, py)));
            return if py < BUTTON.1 && px >= w - BUTTON.0 {
                HTCLOSE
            } else if free {
                HTCAPTION
            } else {
                HTCLIENT
            };
        }
        if !zoomed && py < 5.0 {
            return if px < 10.0 {
                HTTOPLEFT
            } else if px > w - 10.0 {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
        if py < BUTTON.1 && px >= w - 3.0 * BUTTON.0 {
            return match ((w - px) / BUTTON.0) as u32 {
                0 => HTCLOSE,
                1 => HTMAXBUTTON,
                _ => HTMINBUTTON,
            };
        }
        let free = !self.mem.controls.iter().any(|r| r.contains((px, py)));
        if free && py < CAPTION {
            HTCAPTION
        } else {
            HTCLIENT
        }
    }

    fn point(&self, l: LPARAM) -> (f32, f32) {
        let s = self.scale();
        ((l.0 & 0xFFFF) as i16 as f32 / s, ((l.0 >> 16) & 0xFFFF) as i16 as f32 / s)
    }

    fn track(&mut self, nc: bool) {
        if !self.tracking {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | if nc { TME_NONCLIENT } else { TRACKMOUSEEVENT_FLAGS(0) },
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: struct carries its size.
            self.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
        }
    }

    fn key(&mut self, vk: u16) -> bool {
        // SAFETY: plain query.
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let k = match VIRTUAL_KEY(vk) {
            VK_TAB if held(VK_CONTROL) => {
                let n = Page::ALL.len();
                let step = if held(VK_SHIFT) { n - 1 } else { 1 };
                Key::Page((self.app.page as usize + step) % n)
            }
            VK_TAB if held(VK_SHIFT) => Key::BackTab,
            VK_TAB => Key::Tab,
            VK_RETURN => Key::Enter,
            VK_SPACE => Key::Space,
            VK_ESCAPE => Key::Escape,
            VK_UP => Key::Up,
            VK_DOWN => Key::Down,
            VK_LEFT => Key::Left,
            VK_RIGHT => Key::Right,
            VK_PRIOR => Key::PageUp,
            VK_NEXT => Key::PageDown,
            VK_HOME => Key::Home,
            VK_END => Key::End,
            VK_F5 => Key::Refresh,
            VIRTUAL_KEY(n @ 0x31..=0x38) if held(VK_CONTROL) => Key::Page((n - 0x31) as usize),
            _ => return false,
        };
        self.input.keys.push(k);
        true
    }

    /// Releases what only a visible window needs.
    fn let_go(&mut self) {
        self.gfx = None;
        self.mem = Memory::new(self.mem.still);
        self.input = Input::default();
        memory::trim_self();
    }

    fn message(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Act {
        match msg {
            WM_PAINT => {
                // SAFETY: own window.
                unsafe {
                    let _ = ValidateRect(Some(self.hwnd), None);
                }
                self.paint();
                Act::None
            }
            WM_TIMER if wp.0 == FRAME_TIMER => {
                // SAFETY: own timer.
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), FRAME_TIMER);
                }
                self.invalidate();
                Act::None
            }
            WM_MAIL => {
                let was = self.app.is_dark(self.dark);
                self.app.read_mail();
                if let Some(n) = self.app.notice.take() {
                    self.tray.say(&n.title, &n.text);
                    self.about = Some(n);
                }
                self.tray.tip(&format!("DNMINH Care · RAM {}%", memory::read().load));
                if was != self.app.is_dark(self.dark) {
                    self.dress();
                }
                self.invalidate();
                Act::None
            }
            WM_MOUSEMOVE => {
                self.track(false);
                self.hot = 0;
                let p = self.point(lp);
                if self.input.mouse != Some(p) {
                    self.input.mouse = Some(p);
                    self.invalidate();
                }
                Act::None
            }
            WM_MOUSELEAVE => {
                self.tracking = false;
                self.input.mouse = None;
                self.invalidate();
                Act::None
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // SAFETY: own window.
                unsafe { SetCapture(self.hwnd) };
                self.input.mouse = Some(self.point(lp));
                self.input.pressed = true;
                Act::Paint
            }
            WM_LBUTTONUP => {
                // SAFETY: matches SetCapture.
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.input.mouse = Some(self.point(lp));
                self.input.released = true;
                Act::Paint
            }
            WM_RBUTTONUP => {
                self.input.mouse = Some(self.point(lp));
                self.input.right = true;
                Act::Paint
            }
            WM_CAPTURECHANGED => {
                self.input.released = true;
                self.invalidate();
                Act::None
            }
            WM_MOUSEWHEEL => {
                self.input.wheel += ((wp.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                self.invalidate();
                Act::None
            }
            WM_KEYDOWN => {
                if self.key(wp.0 as u16) {
                    self.invalidate();
                    Act::None
                } else {
                    Act::Default
                }
            }
            WM_CHAR => {
                let c = wp.0 as u16;
                match c {
                    0xD800..=0xDBFF => self.high = c,
                    0xDC00..=0xDFFF => {
                        if let Some(Ok(c)) = char::decode_utf16([self.high, c]).next() {
                            self.input.text.push(c);
                        }
                    }
                    8 | 0x20..=0x7E | 0xA0.. => self.input.text.extend(char::from_u32(c as u32)),
                    _ => {}
                }
                self.invalidate();
                Act::None
            }
            WM_NCMOUSEMOVE => {
                self.track(true);
                let hot = match wp.0 as u32 {
                    h @ (HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => h,
                    _ => 0,
                };
                if self.hot != hot || self.input.mouse.is_some() {
                    self.hot = hot;
                    self.input.mouse = None;
                    self.invalidate();
                }
                Act::Default
            }
            WM_NCMOUSELEAVE => {
                self.tracking = false;
                (self.hot, self.down) = (0, 0);
                self.invalidate();
                Act::None
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if matches!(wp.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
                self.down = wp.0 as u32;
                Act::Paint
            }
            WM_NCLBUTTONUP if matches!(wp.0 as u32, HTMINBUTTON | HTMAXBUTTON | HTCLOSE) => {
                let hit = std::mem::take(&mut self.down) == wp.0 as u32;
                self.invalidate();
                // SAFETY: plain query.
                let zoomed = unsafe { IsZoomed(self.hwnd) }.as_bool();
                match wp.0 as u32 {
                    _ if !hit => Act::None,
                    HTMINBUTTON => Act::Command(SC_MINIMIZE),
                    HTMAXBUTTON => Act::Command(if zoomed { SC_RESTORE } else { SC_MAXIMIZE }),
                    _ => Act::Command(SC_CLOSE),
                }
            }
            WM_SIZE => {
                let asleep = wp.0 as u32 == SIZE_MINIMIZED;
                if asleep != self.asleep {
                    self.asleep = asleep;
                    self.app.rest(asleep);
                    if asleep {
                        self.gfx = None;
                        memory::trim_self();
                    }
                }
                self.invalidate();
                if asleep {
                    Act::None
                } else {
                    Act::Paint
                }
            }
            // Behind the lock screen nobody is looking.
            WM_WTSSESSION_CHANGE => {
                match wp.0 as u32 {
                    WTS_SESSION_LOCK => self.app.rest(true),
                    WTS_SESSION_UNLOCK if !self.asleep => self.app.rest(false),
                    _ => {}
                }
                Act::None
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                self.dark = system_dark();
                self.mem.still = animations_off();
                self.dress();
                self.invalidate();
                Act::Default
            }
            WM_CLOSE if self.app.setup.as_ref().is_some_and(Setup::is_busy) => Act::None,
            WM_CLOSE => {
                if self.app.set.stay && self.tray.is_there() {
                    Act::Hide
                } else {
                    Act::Quit
                }
            }
            WM_SHOW => {
                if let Some(p) = (wp.0 & 0xFF).checked_sub(1).and_then(|n| Page::ALL.get(n)) {
                    self.app.open(*p, (wp.0 >> 8).checked_sub(1));
                }
                Act::Show
            }
            WM_LEAVE => Act::Quit,
            WM_ENDSESSION if wp.0 != 0 => {
                self.app.quit(Duration::from_secs(4));
                Act::None
            }
            WM_TRAY => match (lp.0 & 0xFFFF) as u32 {
                // NIN_SELECT and NIN_KEYSELECT.
                0x400 | 0x401 => Act::Show,
                // A click on a notification leads to what it was about.
                0x405 => {
                    if let Some(n) = self.about.take() {
                        self.app.follow(&n);
                    }
                    Act::Show
                }
                WM_CONTEXTMENU => Act::Menu((wp.0 & 0xFFFF) as i16 as i32, ((wp.0 >> 16) & 0xFFFF) as i16 as i32),
                _ => Act::None,
            },
            _ if msg == TASKBAR.with(|m| *m) && !self.fixed => {
                self.tray.add();
                Act::None
            }
            _ => Act::Default,
        }
    }
}

/// Minimise, maximise and close, where Windows users expect them.
fn caption(ui: &mut Ui, hot: u32, down: u32, zoomed: bool, fixed: bool) {
    let (text, muted, line) = (ui.t.text, ui.t.muted, ui.t.line);
    let red = Color::hex(0xD13438);
    let list = [(HTCLOSE, Icon::Close), (HTMAXBUTTON, if zoomed { Icon::Restore } else { Icon::Maximize }), (HTMINBUTTON, Icon::Minimize)];
    for (i, (code, icon)) in list.into_iter().enumerate().take(if fixed { 1 } else { 3 }) {
        let r = Rect::new(ui.area.w - (i + 1) as f32 * BUTTON.0, 0.0, BUTTON.0, BUTTON.1);
        let h = ui.anim(crate::ui::id(("caption", i)), if hot == code { 1.0 } else { 0.0 }, 24.0);
        let press = if down == code { 0.75 } else { 1.0 };
        let (bg, fg) = if code == HTCLOSE { (red, muted.mix(Color::WHITE, h)) } else { (line, muted.mix(text, h)) };
        ui.g.fill(r, 0.0, bg.alpha(h * press));
        let (x, y) = r.center();
        ui.g.icon(icon, x, y, 20.0, fg, 1.1);
    }
}

fn with<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    SHELL.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn show(hwnd: HWND) {
    // SAFETY: own window; nothing is borrowed while Windows calls back.
    unsafe {
        let first = with(|s| {
            let first = !std::mem::replace(&mut s.seen, true);
            s.app.set_shown(true);
            first
        })
        .unwrap_or(false);
        // Coming back from the taskbar, WM_SIZE wakes everything up.
        let small = IsIconic(hwnd).as_bool();
        if IsWindowVisible(hwnd).as_bool() {
            if small {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
        } else {
            // Draw before the window can be seen, so it never flashes empty.
            let hide = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &hide as *const _ as *const _, 4);
            let how = if small {
                SW_RESTORE
            } else if quiet() {
                SW_SHOWNOACTIVATE
            } else if first && !is_fixed() && state::load().maximized {
                SW_SHOWMAXIMIZED
            } else {
                SW_SHOW
            };
            let _ = ShowWindow(hwnd, how);
            let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
            let hide = BOOL(0);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &hide as *const _ as *const _, 4);
        }
        if !quiet() {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Taking pictures of the copy with made-up data must not pull the keyboard away from whoever
/// is working on this computer.
fn quiet() -> bool {
    cfg!(feature = "demo") && std::env::var_os("DNMINH_CARE_QUIET").is_some()
}

fn is_fixed() -> bool {
    with(|s| s.fixed).unwrap_or(false)
}

fn remember(hwnd: HWND) {
    if is_fixed() {
        return;
    }
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    // SAFETY: struct carries its size.
    if unsafe { GetWindowPlacement(hwnd, &mut p) }.is_ok() {
        let r = p.rcNormalPosition;
        // SAFETY: plain query.
        let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
        state::update(|s| {
            s.window = Some([r.left, r.top, r.right, r.bottom]);
            s.maximized = zoomed;
        });
    }
}

fn hide(hwnd: HWND) {
    remember(hwnd);
    // SAFETY: own window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
    with(|s| {
        s.app.set_shown(false);
        s.let_go();
        if !state::load().welcomed {
            state::update(|x| x.welcomed = true);
            s.tray.say("Vẫn chạy ở đây", "Nhấn chuột phải vào biểu tượng để thoát.");
        }
    });
}

fn menu(hwnd: HWND, x: i32, y: i32) {
    match super::tray::menu(hwnd, x, y) {
        1 => show(hwnd),
        2 => {
            with(|s| s.app.optimize());
        }
        3 => quit(hwnd),
        _ => {}
    }
}

fn quit(hwnd: HWND) {
    // SAFETY: own window.
    unsafe {
        let _ = SetPropW(hwnd, LEAVING, Some(HANDLE(std::ptr::without_provenance_mut(1))));
        if IsWindowVisible(hwnd).as_bool() {
            remember(hwnd);
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        with(|s| {
            s.tray.remove();
            s.app.quit(Duration::from_secs(20));
        });
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: standard window procedure; pointers come from Windows for the given message.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp.0 != 0 => {
                let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                let r = DefWindowProcW(hwnd, msg, wp, lp);
                if r.0 != 0 {
                    return r;
                }
                // Keep the sizing borders, but draw all the way to the top.
                p.rgrc[0].top = top;
                if IsZoomed(hwnd).as_bool() {
                    p.rgrc[0].top += frame(hwnd);
                    let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
                    if SHAppBarMessage(ABM_GETSTATE, &mut a) as u32 & ABS_AUTOHIDE != 0 {
                        // Leave a line for the pointer to call a hidden taskbar.
                        p.rgrc[0].bottom -= 2;
                    }
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, wp, LPARAM(-1)),
            WM_NCHITTEST => {
                let r = DefWindowProcW(hwnd, msg, wp, lp);
                if r.0 as u32 != HTCLIENT {
                    return if is_fixed() && (HTLEFT..=HTBOTTOMRIGHT).contains(&(r.0 as u32)) { LRESULT(HTBORDER as isize) } else { r };
                }
                let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
                return with(|s| s.hit(x, y)).map_or(r, |h| LRESULT(h as isize));
            }
            WM_GETMINMAXINFO => {
                let m = &mut *(lp.0 as *mut MINMAXINFO);
                let s = scale_of(hwnd);
                let w = work_area(hwnd);
                if is_fixed() {
                    let (x, y) = setup_size(hwnd);
                    (m.ptMinTrackSize, m.ptMaxTrackSize) = (POINT { x, y }, POINT { x, y });
                    return LRESULT(0);
                }
                m.ptMinTrackSize = POINT { x: ((880.0 * s) as i32).min(w.right - w.left), y: ((600.0 * s) as i32).min(w.bottom - w.top) };
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = InvalidateRect(Some(hwnd), None, false);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        match with(|s| s.message(msg, wp, lp)).unwrap_or(Act::Default) {
            Act::Default => return DefWindowProcW(hwnd, msg, wp, lp),
            Act::None => {}
            Act::Paint => {
                let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
            }
            Act::Show => show(hwnd),
            Act::Hide => hide(hwnd),
            Act::Menu(x, y) => menu(hwnd, x, y),
            Act::Quit => quit(hwnd),
            Act::Command(c) => {
                let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
            }
        }
        LRESULT(0)
    }
}

/// Outer size of the installer window, with the invisible borders around it.
fn setup_size(hwnd: HWND) -> (i32, i32) {
    let s = scale_of(hwnd);
    let f = frame(hwnd);
    ((setup::SIZE.0 * s) as i32 + 2 * f, (setup::SIZE.1 * s) as i32 + f)
}

/// First size: comfortable, but never larger than the screen.
fn place(hwnd: HWND, saved: Option<[i32; 4]>, fixed: bool) {
    let area = work_area(hwnd);
    // SAFETY: own window.
    unsafe {
        let s = scale_of(hwnd);
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let on_screen = saved.filter(|r| {
            let p = RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] };
            r[2] - r[0] > 200 && r[3] - r[1] > 200 && !MonitorFromRect(&p, MONITOR_DEFAULTTONULL).is_invalid()
        });
        let (x, y, w, h) = match on_screen {
            _ if fixed => {
                let (w, h) = setup_size(hwnd);
                (area.left + (aw - w) / 2, area.top + (ah - h) / 2, w, h)
            }
            Some(r) => (r[0], r[1], r[2] - r[0], r[3] - r[1]),
            None => {
                let w = ((1056.0 * s) as i32).min(aw * 94 / 100);
                let h = ((716.0 * s) as i32).min(ah * 94 / 100);
                (area.left + (aw - w) / 2, area.top + (ah - h) / 2, w, h)
            }
        };
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

pub fn run(start: Start) -> Result<()> {
    let fixed = start.setup.is_some();
    let class_name = if fixed { SETUP_CLASS } else { CLASS };
    // SAFETY: creates one window on this thread and pumps its messages until it is destroyed.
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = |size: i32| {
            LoadImageW(Some(me), PCWSTR(std::ptr::without_provenance(1)), IMAGE_ICON, size, size, LR_SHARED)
                .map(|h| HICON(h.0))
                .unwrap_or_default()
        };
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            hInstance: me,
            hIcon: icon(GetSystemMetrics(SM_CXICON)),
            hIconSm: icon(GetSystemMetrics(SM_CXSMICON)),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&class);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            W::new("DNMINH Care").p(),
            if fixed { WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX } else { WS_OVERLAPPEDWINDOW },
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            Some(me),
            None,
        )?;
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cyTopHeight: 1, ..Default::default() });
        mail::set_window(hwnd);
        let saved = state::load();
        let shell = Shell {
            hwnd,
            app: {
                let mut a = App::new(start.page.0, start.setup);
                a.open(start.page.0, start.page.1);
                a
            },
            gfx: None,
            mem: Memory::new(animations_off()),
            input: Input::default(),
            high: 0,
            tray: Tray::new(hwnd),
            about: None,
            dark: system_dark(),
            hot: 0,
            down: 0,
            tracking: false,
            asleep: false,
            seen: false,
            last: Instant::now(),
            moving: false,
            fixed,
        };
        shell.dress();
        SHELL.with(|s| *s.borrow_mut() = Some(shell));
        place(hwnd, saved.window, fixed);
        if !fixed {
            // Made-up figures have no place next to the clock.
            if !cfg!(feature = "demo") {
                with(|s| s.tray.add());
            }
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
        if start.hidden {
            memory::trim_self();
        } else {
            show(hwnd);
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        SHELL.with(|s| s.borrow_mut().take());
        Ok(())
    }
}
