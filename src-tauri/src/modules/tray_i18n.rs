/// Tray menu labels.
fn get_text(key: &str, lang: &str) -> String {
    let (vietnamese, english) = match key {
        "show_window" => ("Mở cửa sổ", "Show Window"),
        "refresh_quota" => ("Cập nhật hạn mức", "Refresh Quota"),
        "settings" => ("Cài đặt", "Settings"),
        "quit" => ("Thoát", "Quit"),
        "not_logged_in" => ("Chưa đăng nhập", "Not logged in"),
        "loading" => ("Đang tải…", "Loading…"),
        "reset" => ("Đặt lại", "Reset"),
        "used" => ("đã dùng {}%", "{}% used"),
        "reset_done" => ("Đã đặt lại", "Reset done"),
        "plan" => ("Gói", "Plan"),
        "claude_current_session" => ("Phiên hiện tại", "Current session"),
        "claude_current_week_all_models" => ("Tuần này (mọi mô hình)", "Current week (all models)"),
        "more_platforms" => ("Nền tảng khác", "More platforms"),
        "no_platform_selected" => ("Chưa chọn nền tảng", "No tray platforms selected"),
        _ => (key, key),
    };
    if crate::modules::i18n::resolve_locale(lang) == "en" {
        english.to_string()
    } else {
        vietnamese.to_string()
    }
}
