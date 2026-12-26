use tauri::{
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent},
    Runtime,
};

use crate::modules::{logger, main_window};

pub(super) fn handle_tray_event<R: Runtime>(tray: &TrayIcon<R>, event: TrayIconEvent) {
    let click = match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => "左键",
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => "双击",
        _ => return,
    };
    if let Err(error) = main_window::show_main_window(tray.app_handle()) {
        logger::log_warn(&format!("[Tray] {click}恢复主窗口失败: {error}"));
    }
}
