//! DNMINH Care: keeps a Windows laptop light and tidy.

#[cfg(windows)]
pub mod app;
pub mod core;
#[cfg(windows)]
pub mod sys;
#[cfg(windows)]
pub mod ui;

/// Reads the command line and runs the window, or a single task without one.
#[cfg(windows)]
pub fn start() {
    use app::setup::Setup;
    use app::window::{Start, CLASS, LEAVING, SETUP_CLASS, WM_LEAVE};
    use app::{install, Page};
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetPropW, GetWindowThreadProcessId, PostMessageW,
    };

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--admin") {
        std::process::exit(sys::elevate::main(&args[1..]) as i32);
    }
    let has = |n: &str| args.iter().any(|a| a == n);
    // Works out what tidying Downloads would do and writes it to a file. No window, nothing moved,
    // and no word to a copy of the app that is already running.
    if let Some(i) = args.iter().position(|a| a == "--sort-plan") {
        let Some(out) = args.get(i + 1).filter(|p| !p.starts_with("--")) else { std::process::exit(2) };
        let _com = sys::Com::new();
        let hours = app::state::peek_settings().fresh_hours;
        std::process::exit(sys::organizer::dry_run(out, has("--all"), hours).is_err() as i32);
    }
    let silent = has("--silent") || has("/S");
    if let Some(i) = args.iter().position(|a| a == "--remove") {
        std::process::exit(!install::remove(args.get(i + 1).is_some_and(|a| a == "all")) as i32);
    }
    let setup = if has("--uninstall") {
        if silent {
            std::process::exit(install::leave(!has("--keep")).is_err() as i32);
        }
        Some(Setup::remove())
    } else if install::is_setup() || has("--install") {
        if silent {
            let c = install::Choice { autostart: !has("--no-autostart"), desktop: !has("--no-desktop") };
            std::process::exit(install::install(&c).is_err() as i32);
        }
        Some(Setup::install())
    } else {
        None
    };
    let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).and_then(|n| Page::from_name(n));
    // SAFETY: plain calls; the mutex lives until the process ends.
    unsafe {
        let leave = has("--quit");
        let (class, name) = if setup.is_some() { (SETUP_CLASS, w!(r"Local\DNMINH.Care.Setup")) } else { (CLASS, w!(r"Local\DNMINH.Care")) };
        let mut tries = 0;
        let _one = loop {
            let one = CreateMutexW(None, false, name);
            if GetLastError() != ERROR_ALREADY_EXISTS && !leave {
                break one;
            }
            // Whoever is closing cannot be called back, and whoever is starting has no window yet.
            if let Some(h) = FindWindowW(class, None).ok().filter(|h| leave || GetPropW(*h, LEAVING).is_invalid()) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                if !has("--hidden") {
                    // Page and tab travel as their numbers plus one; 0 leaves them as they are.
                    let page = WPARAM(page.map_or(0, |(p, tab)| p as usize + 1 + (tab.map_or(0, |t| t.min(9) + 1) << 8)));
                    let _ = PostMessageW(Some(h), if leave { WM_LEAVE } else { app::mail::WM_SHOW }, page, LPARAM(0));
                }
                return;
            }
            // Closing takes at most twenty seconds.
            tries += 1;
            if leave || tries > 250 {
                return;
            }
            if let Ok(m) = one {
                let _ = CloseHandle(m);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        if setup.is_none() {
            install::tidy();
        }
        let start = Start { page: page.unwrap_or((Page::Home, None)), hidden: has("--hidden") && setup.is_none(), setup };
        if let Err(e) = app::window::run(start) {
            use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            MessageBoxW(None, sys::W::new(&format!("Không mở được cửa sổ.\n{e}")).p(), w!("DNMINH Care"), MB_ICONERROR);
        }
    }
}
