//! DNMINH Care: keeps a Windows laptop light and tidy.

#[cfg(windows)]
pub mod app;
pub mod core;
#[cfg(windows)]
pub mod sys;
#[cfg(windows)]
pub mod ui;

/// Reads the command line and runs the window, or one administrator task.
#[cfg(windows)]
pub fn start() {
    use app::window::{CLASS, WM_LEAVE};
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW};

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--admin") {
        std::process::exit(sys::elevate::main(&args[1..]) as i32);
    }
    let has = |n: &str| args.iter().any(|a| a == n);
    // SAFETY: plain calls; the mutex lives until the process ends.
    unsafe {
        let leave = has("--quit");
        let _one = CreateMutexW(None, false, w!(r"Local\DNMINH.Care"));
        if GetLastError() == ERROR_ALREADY_EXISTS || leave {
            if let Ok(h) = FindWindowW(CLASS, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                if !has("--hidden") {
                    let _ = PostMessageW(Some(h), if leave { WM_LEAVE } else { app::mail::WM_SHOW }, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }
        let page = args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).and_then(|n| app::Page::from_name(n));
        if let Err(e) = app::window::run(page.unwrap_or(app::Page::Home), has("--hidden")) {
            use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            MessageBoxW(None, sys::W::new(&format!("Không mở được cửa sổ.\n{e}")).p(), w!("DNMINH Care"), MB_ICONERROR);
        }
    }
}
