//! Shares settings through a file while the WebSocket is offline.
//!
//! - Online: changes go through the WebSocket, the file is not written
//! - Offline: write the file; the other side reads it at its next start
//! - Startup: read the file and merge by timestamp
//!
//! Only the language is shared so far.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use super::config::get_shared_dir;

const SYNC_SETTINGS_FILE: &str = "sync_settings.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ConfigSource {
    Plugin,
    Desktop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSettingValue {
    pub value: String,
    pub updated_at: i64,
    pub updated_by: ConfigSource,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<SyncSettingValue>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<SyncSettingValue>,
}

fn get_sync_settings_path() -> PathBuf {
    get_shared_dir().join(SYNC_SETTINGS_FILE)
}

/// Read the shared settings.
/// A missing or damaged file gives empty settings
pub fn read_sync_settings() -> SyncSettings {
    let path = get_sync_settings_path();

    if !path.exists() {
        return SyncSettings::default();
    }

    match fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str(&content) {
            Ok(settings) => settings,
            Err(error) => {
                match crate::modules::atomic_write::quarantine_file(&path, "invalid-json") {
                    Ok(Some(backup_path)) => crate::modules::logger::log_warn(&format!(
                        "[SyncSettings] Cấu hình bị hỏng, đã tách riêng và dùng cấu hình trống: path={}, backup={}, error={}",
                        path.display(),
                        backup_path.display(),
                        error
                    )),
                    Ok(None) => crate::modules::logger::log_warn(&format!(
                        "[SyncSettings] Cấu hình bị hỏng và tệp không còn, dùng cấu hình trống: path={}, error={}",
                        path.display(),
                        error
                    )),
                    Err(backup_error) => crate::modules::logger::log_warn(&format!(
                        "[SyncSettings] Cấu hình bị hỏng và không tách riêng được, dùng cấu hình trống: path={}, parse_error={}, backup_error={}",
                        path.display(),
                        error,
                        backup_error
                    )),
                }
                SyncSettings::default()
            }
        },
        Err(e) => {
            crate::modules::logger::log_warn(&format!(
                "[SyncSettings] Không đọc được cấu hình, dùng cấu hình trống: {}",
                e
            ));
            SyncSettings::default()
        }
    }
}

fn save_sync_settings(settings: &SyncSettings) -> Result<(), String> {
    let path = get_sync_settings_path();

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục: {}", e))?;
    }

    let content =
        serde_json::to_string_pretty(settings).map_err(|e| format!("Không chuyển được sang JSON: {}", e))?;

    crate::modules::atomic_write::write_string_atomic(&path, &content)
        .map_err(|e| format!("Không ghi được tệp: {}", e))?;

    Ok(())
}

/// Write one shared setting.
/// Used offline, so the other side finds it at its next start
pub fn write_sync_setting(key: &str, value: &str) {
    let mut settings = read_sync_settings();

    let setting_value = SyncSettingValue {
        value: value.to_string(),
        updated_at: chrono::Utc::now().timestamp_millis(),
        updated_by: ConfigSource::Desktop,
    };

    match key {
        "language" => settings.language = Some(setting_value),
        "theme" => settings.theme = Some(setting_value),
        _ => {
            crate::modules::logger::log_warn(&format!("[SyncSettings] Mục cấu hình không rõ: {}", key));
            return;
        }
    }

    if let Err(e) = save_sync_settings(&settings) {
        crate::modules::logger::log_error(&format!("[SyncSettings] Không ghi được cấu hình: {}", e));
    } else {
        crate::modules::logger::log_info(&format!(
            "[SyncSettings] Ghi cấu hình ngoại tuyến: {} = {}",
            key, value
        ));
    }
}

/// Clear one shared setting.
/// Used after a sync, so it is not applied again
pub fn clear_sync_setting(key: &str) {
    let mut settings = read_sync_settings();

    let had_value = match key {
        "language" => settings.language.take().is_some(),
        "theme" => settings.theme.take().is_some(),
        _ => false,
    };

    if had_value {
        if let Err(e) = save_sync_settings(&settings) {
            crate::modules::logger::log_error(&format!("[SyncSettings] Không xoá được cấu hình: {}", e));
        } else {
            crate::modules::logger::log_info(&format!("[SyncSettings] Đã xoá cấu hình đã đồng bộ: {}", key));
        }
    }
}

pub fn get_sync_setting(key: &str) -> Option<SyncSettingValue> {
    let settings = read_sync_settings();

    match key {
        "language" => settings.language,
        "theme" => settings.theme,
        _ => None,
    }
}

/// Compare and merge a setting at startup.
///
/// Returns the new value when the local one must change, otherwise None
pub fn merge_setting_on_startup(
    key: &str,
    local_value: &str,
    local_updated_at: Option<i64>,
) -> Option<String> {
    let sync_setting = get_sync_setting(key)?;

    // The shared value equals the local one: nothing to do
    if sync_setting.value == local_value {
        // The shared file already matches, clear its entry
        clear_sync_setting(key);
        return None;
    }

    // The shared value is newer, or the local one has no time: use the shared value
    if local_updated_at.is_none() || sync_setting.updated_at > local_updated_at.unwrap_or(0) {
        crate::modules::logger::log_info(&format!(
            "[SyncSettings] Gộp cấu hình {}: tệp dùng chung \"{}\" > trên máy \"{}\"",
            key, sync_setting.value, local_value
        ));
        // Merged, clear the shared entry
        clear_sync_setting(key);
        return Some(sync_setting.value);
    }

    // The local value is newer, keep it
    None
}
