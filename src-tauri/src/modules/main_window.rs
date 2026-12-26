use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewWindow, WebviewWindowBuilder, Window};

use crate::modules::{logger, main_window_state, process_memory};

const MAIN_WINDOW_LABEL: &str = "main";
static PENDING_MAIN_WINDOW_NAVIGATION: LazyLock<Mutex<Option<String>>> =
    LazyLock::new(|| Mutex::new(None));
static APP_EXIT_REQUESTED: AtomicBool = AtomicBool::new(false);
static MAIN_WINDOW_TRAY_STATE: Mutex<MainWindowTrayState> = Mutex::new(MainWindowTrayState {
    destroyed_to_tray: false,
    restore_requested: false,
});

#[derive(Default)]
struct MainWindowTrayState {
    destroyed_to_tray: bool,
    restore_requested: bool,
}

impl MainWindowTrayState {
    fn defer_restore(&mut self, window_present: bool) -> bool {
        self.restore_requested = self.destroyed_to_tray && window_present;
        self.restore_requested
    }

    fn take_restore_request(&mut self) -> bool {
        std::mem::take(&mut self.restore_requested)
    }
}

fn main_window_tray_state() -> std::sync::MutexGuard<'static, MainWindowTrayState> {
    MAIN_WINDOW_TRAY_STATE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

fn main_window_config(
    app: &AppHandle<impl Runtime>,
) -> Result<&tauri::utils::config::WindowConfig, String> {
    app.config()
        .app
        .windows
        .iter()
        .find(|item| item.label == MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main_window_config_not_found".to_string())
}

fn clone_main_window_config(
    app: &AppHandle<impl Runtime>,
) -> Result<tauri::utils::config::WindowConfig, String> {
    let mut config = main_window_config(app)?.clone();
    config.create = false;
    config.visible = false;
    // Restore last size/position when recreating after tray destroy (#948 / #1132).
    main_window_state::apply_state_to_recreated_window_config(&mut config);
    Ok(config)
}

/// The frontend needs pending navigation for both a missing window and one that
/// has been closed to the tray but has not finished its queued destruction.
fn must_recreate_main_window(window_present: bool, destroyed_to_tray: bool) -> bool {
    destroyed_to_tray || !window_present
}

fn ensure_main_window<R: Runtime>(app: &AppHandle<R>) -> Result<(WebviewWindow<R>, bool), String> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        return Ok((window, false));
    }

    let destroyed_to_tray = main_window_tray_state().destroyed_to_tray;
    logger::log_info(&format!(
        "[Window] 开始重建主窗口 WebView (destroyed_to_tray={})",
        destroyed_to_tray
    ));
    let window_config = clone_main_window_config(app)?;
    let window = WebviewWindowBuilder::from_config(app, &window_config)
        .map_err(|err| err.to_string())?
        .build()
        .map_err(|err| {
            format!(
                "重建主窗口失败（destroyed_to_tray={}）: {}",
                destroyed_to_tray, err
            )
        })?;

    // Builder already got size from config; re-apply for maximized / DPI edge cases.
    main_window_state::restore_to_window(&window);

    logger::log_info("[Window] WebView 主窗口已重新创建");
    Ok((window, true))
}

fn set_pending_main_window_navigation(page: &str) -> Result<(), String> {
    let mut pending = PENDING_MAIN_WINDOW_NAVIGATION
        .lock()
        .map_err(|_| "main_window_navigation_lock_failed".to_string())?;
    *pending = Some(page.to_string());
    Ok(())
}

pub fn take_pending_main_window_navigation() -> Result<Option<String>, String> {
    PENDING_MAIN_WINDOW_NAVIGATION
        .lock()
        .map_err(|_| "main_window_navigation_lock_failed".to_string())
        .map(|mut pending| pending.take())
}

pub fn request_app_exit() {
    APP_EXIT_REQUESTED.store(true, Ordering::SeqCst);
}

pub fn should_keep_alive_after_main_window_destroyed() -> bool {
    main_window_tray_state().destroyed_to_tray
        && !APP_EXIT_REQUESTED.load(Ordering::SeqCst)
}

/// Tauri removes the old window label before dispatching the Destroyed run event.
pub fn resume_requested_main_window_restore<R: Runtime>(app: &AppHandle<R>) {
    let restore_requested = main_window_tray_state().take_restore_request();
    if restore_requested && !APP_EXIT_REQUESTED.load(Ordering::SeqCst) {
        if let Err(err) = show_main_window(app) {
            logger::log_warn(&format!("[Window] 托盘销毁后恢复主窗口失败: {}", err));
        }
    }
}

/// Destroy the main WebView when minimizing to tray (community #686 full behavior).
/// Backend, tray, and background services stay alive; reopen recreates the window.
pub fn destroy_main_window_to_tray<R: Runtime>(window: &Window<R>) -> Result<(), String> {
    // Persist size before destroy so tray reopen can restore geometry (#948 / #1132).
    main_window_state::capture_and_save_from_window_handle(window);
    // Live embedded ChatGPT tabs may contain drafts, uploads or a voice session.
    // Minimizing is not consent to release them. Keep the existing shell/children
    // alive; explicit profile release and app Quit still destroy their renderers.
    if super::ai_browser_embedded::has_open_sessions() {
        return window.hide().map_err(|err| err.to_string());
    }
    main_window_tray_state().destroyed_to_tray = true;
    if let Err(err) = window.destroy() {
        *main_window_tray_state() = MainWindowTrayState::default();
        return Err(err.to_string());
    }
    // Defer working-set trim so WebView2 can finish teardown before a later recreate.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(300));
        process_memory::trim_idle_process_memory();
    });
    logger::log_info("[Window] 主窗口 WebView 已销毁并保留托盘进程");
    Ok(())
}

pub fn show_main_window_and_navigate<R: Runtime>(
    app: &AppHandle<R>,
    page: &str,
) -> Result<(), String> {
    let window_present = app.get_webview_window(MAIN_WINDOW_LABEL).is_some();
    let destroyed_to_tray = main_window_tray_state().destroyed_to_tray;
    // Recreate (or first create) means the frontend is not ready for tray:navigate yet.
    let should_defer_navigation = must_recreate_main_window(window_present, destroyed_to_tray);
    if should_defer_navigation {
        set_pending_main_window_navigation(page)?;
        logger::log_info(&format!("[Window] 主窗口将重建，延迟导航到: {}", page));
    }
    if let Err(err) = show_main_window(app) {
        if should_defer_navigation {
            let _ = take_pending_main_window_navigation();
        }
        return Err(err);
    }
    if should_defer_navigation {
        // Pending navigation is consumed on main-window mount; emit would race load.
        return Ok(());
    }
    if let Err(err) = app.emit("tray:navigate", page.to_string()) {
        return Err(err.to_string());
    }
    Ok(())
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let window_present = app.get_webview_window(MAIN_WINDOW_LABEL).is_some();
    if main_window_tray_state().defer_restore(window_present) {
        return Ok(());
    }
    let (window, created) = ensure_main_window(app)?;

    logger::log_info(&format!("[Window] 尝试恢复主窗口 (recreated={})", created));
    #[cfg(target_os = "macos")]
    show_macos_application(app);

    window.show().map_err(|err| err.to_string())?;
    window.unminimize().map_err(|err| err.to_string())?;

    // The window event loop focuses only a visible window. A separate deferred
    // restore could bring the main window back after the user closes it again.
    if let Err(err) = window.set_focus() {
        logger::log_warn(&format!("[Window] WebView 主窗口聚焦失败: {}", err));
    }

    #[cfg(target_os = "macos")]
    activate_macos_application(app);

    if created {
        *main_window_tray_state() = MainWindowTrayState::default();
        logger::log_info("[Window] 主窗口恢复完成，前端将重新加载");
    }

    Ok(())
}

#[cfg(target_os = "macos")]
fn show_macos_application<R: Runtime>(app: &AppHandle<R>) {
    if let Err(err) = app.show() {
        logger::log_warn(&format!("[Window] macOS 应用取消隐藏失败: {}", err));
    }
}

#[cfg(target_os = "macos")]
fn activate_macos_application<R: Runtime>(app: &AppHandle<R>) {
    let app_for_presence = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        use objc2_app_kit::NSApplication;
        use objc2_foundation::MainThreadMarker;

        let marker =
            MainThreadMarker::new().unwrap_or_else(|| unsafe { MainThreadMarker::new_unchecked() });
        let ns_app = NSApplication::sharedApplication(marker);
        ns_app.unhide(None);
        #[allow(deprecated)]
        ns_app.activateIgnoringOtherApps(true);
        reassert_presence_policy(&app_for_presence);
    }) {
        logger::log_warn(&format!("[Window] macOS 应用激活失败: {}", err));
    }
}

#[cfg(target_os = "macos")]
fn reassert_presence_policy<R: Runtime>(app: &AppHandle<R>) {
    crate::modules::app_presence::apply_configured_policy(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recreates_when_window_missing() {
        assert!(must_recreate_main_window(false, false));
        assert!(must_recreate_main_window(false, true));
    }

    #[test]
    fn reuses_live_window_when_not_destroyed_to_tray() {
        assert!(!must_recreate_main_window(true, false));
    }

    #[test]
    fn defers_repeated_tray_restore_requests_until_destruction() {
        assert!(must_recreate_main_window(true, true));
        let mut state = MainWindowTrayState {
            destroyed_to_tray: true,
            ..MainWindowTrayState::default()
        };
        assert!(!state.take_restore_request());
        assert!(state.defer_restore(true));
        assert!(state.defer_restore(true));
        assert!(state.take_restore_request());
        assert!(!state.defer_restore(false));
        assert!(!state.take_restore_request());
    }
}
