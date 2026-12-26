// The system commands are split by duty and pulled in through include!, so command paths stay the same.
include!("system_config_types.rs");
include!("system_backup.rs");
include!("system_network_general.rs");
include!("system_app_commands.rs");

#[tauri::command]
pub async fn load_ui_preferences() -> Result<modules::ui_preferences::UiPreferences, String> {
    tauri::async_runtime::spawn_blocking(modules::ui_preferences::load_ui_preferences)
        .await.map_err(|error| format!("Không đọc được tuỳ chọn giao diện: {}", error))?
}

#[tauri::command]
pub async fn save_ui_preferences(
    values: std::collections::BTreeMap<String, String>,
) -> Result<modules::ui_preferences::UiPreferences, String> {
    tauri::async_runtime::spawn_blocking(move || modules::ui_preferences::save_ui_preferences(values))
        .await.map_err(|error| format!("Không lưu được tuỳ chọn giao diện: {}", error))?
}

#[tauri::command]
pub async fn migrate_ui_preference_values(
    legacy: std::collections::BTreeMap<String, String>,
) -> Result<modules::ui_preferences::UiPreferences, String> {
    tauri::async_runtime::spawn_blocking(move || modules::ui_preferences::migrate_ui_preference_values(legacy))
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn update_ui_preference(
    app: tauri::AppHandle,
    key: String,
    value: String,
    expected_revision: u64,
) -> Result<modules::ui_preferences::UiPreferences, String> {
    let changed_key = key.clone();
    let mut snapshot = tauri::async_runtime::spawn_blocking(move || {
        modules::ui_preferences::update_ui_preference(key, value, expected_revision)
    }).await.map_err(|error| error.to_string())??;
    snapshot.values.retain(|key, _| key == &changed_key);
    snapshot.revisions.retain(|key, _| key == &changed_key);
    let _ = tauri::Emitter::emit(&app, "ui-preferences:updated", &snapshot);
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    include!("system_tests.rs");
    include!("system_tests_codex_refresh_scope.rs");
    include!("system_tests_codex_path_validation.rs");
}
