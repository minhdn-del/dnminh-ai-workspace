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
        } => "Bấm chuột trái",
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => "Bấm đúp",
        _ => return,
    };
    if let Err(error) = main_window::show_main_window(tray.app_handle()) {
        logger::log_warn(&format!("[Tray] {click} không mở lại được cửa sổ chính: {error}"));
    }
}
