use tauri_plugin_autostart::ManagerExt as _;

use super::system::lock_general_config_transaction;
use crate::models::InstanceStore;
use crate::modules;
use crate::modules::config::{self, UserConfig};
use crate::modules::websocket;

fn get_app_auto_launch_enabled(app: &tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|err| format!("Không đọc được trạng thái tự mở cùng Windows: {}", err))
}

fn apply_app_auto_launch_enabled(app: &tauri::AppHandle, enabled: bool) -> Result<(), String> {
    if enabled {
        app.autolaunch()
            .enable()
            .map_err(|err| format!("Không bật được tự mở cùng Windows: {}", err))
    } else {
        app.autolaunch()
            .disable()
            .map_err(|err| format!("Không tắt được tự mở cùng Windows: {}", err))
    }
}

fn load_instance_store_by_platform(platform: &str) -> Result<InstanceStore, String> {
    match platform {
        "antigravity" => modules::instance::load_instance_store(),
        "codex" => modules::codex_instance::load_instance_store(),
        _ => Err("Loại phiên bản không được hỗ trợ".to_string()),
    }
}

fn save_instance_store_by_platform(platform: &str, store: &InstanceStore) -> Result<(), String> {
    type SaveStore = fn(&InstanceStore) -> Result<(), String>;
    let (filename, save): (&str, SaveStore) = match platform {
        "antigravity" => ("instances.json", modules::instance::save_instance_store),
        "codex" => ("codex_instances.json", modules::codex_instance::save_instance_store),
        _ => return Err("Loại phiên bản không được hỗ trợ".to_string()),
    };
    let path = modules::account::get_data_dir()?.join(filename);
    store.storage_revision.set(modules::instance_registry::active_revision(&path)?);
    save(store)
}

fn sanitize_instance_store(store: &InstanceStore) -> InstanceStore {
    let mut next = store.clone();
    next.default_settings.last_pid = None;
    for instance in &mut next.instances {
        instance.last_pid = None;
        instance.last_launched_at = None;
    }
    next
}

#[tauri::command]
pub fn data_transfer_get_user_config() -> Result<UserConfig, String> {
    Ok(config::get_user_config())
}

#[tauri::command]
pub fn data_transfer_apply_user_config(
    app: tauri::AppHandle,
    config: UserConfig,
) -> Result<bool, String> {
    let _transaction_guard = lock_general_config_transaction()?;
    let mut next_config = config;
    let desired_auto_launch = next_config.app_auto_launch_enabled;
    let cached_auto_launch = config::get_user_config().app_auto_launch_enabled;
    let previous_auto_launch = get_app_auto_launch_enabled(&app).unwrap_or(cached_auto_launch);
    let app_auto_launch_changed = previous_auto_launch != desired_auto_launch;
    if app_auto_launch_changed {
        apply_app_auto_launch_enabled(&app, desired_auto_launch)?;
    }

    let mut needs_restart = false;
    let mut language_changed = false;
    let mut tray_visibility_changed = false;

    let patch_result = config::patch_user_config(|current| {
        needs_restart = current.ws_port != next_config.ws_port
            || current.ws_enabled != next_config.ws_enabled;
        language_changed = current.language != next_config.language;
        tray_visibility_changed = current.show_tray_icon != next_config.show_tray_icon;
        *current = next_config.clone();
        Ok(())
    });
    let next_config = match patch_result {
        Ok(config) => config,
        Err(error) => {
            if app_auto_launch_changed {
                if let Err(rollback_error) =
                    apply_app_auto_launch_enabled(&app, previous_auto_launch)
                {
                    modules::logger::log_error(&format!(
                        "[DataTransfer] Không trả lại được trạng thái tự mở cùng Windows sau khi nhập cấu hình thất bại: {}",
                        rollback_error
                    ));
                }
            }
            return Err(error);
        }
    };

    if language_changed {
        let normalized_language = next_config.language.clone();
        websocket::broadcast_language_changed(&normalized_language, "desktop");
        modules::sync_settings::write_sync_setting("language", &normalized_language);
        if let Err(err) = modules::tray::update_tray_menu(&app) {
            modules::logger::log_warn(&format!("[DataTransfer] Không cập nhật được biểu tượng khay sau khi đổi ngôn ngữ: {}", err));
        }
    }

    if tray_visibility_changed {
        crate::apply_tray_visibility(&app, next_config.show_tray_icon)?;
    }
    Ok(needs_restart)
}

#[tauri::command]
pub fn data_transfer_get_instance_store(platform: String) -> Result<InstanceStore, String> {
    load_instance_store_by_platform(platform.trim())
}

#[tauri::command]
pub fn data_transfer_replace_instance_store(
    platform: String,
    store: InstanceStore,
) -> Result<(), String> {
    let sanitized = sanitize_instance_store(&store);
    save_instance_store_by_platform(platform.trim(), &sanitized)
}
