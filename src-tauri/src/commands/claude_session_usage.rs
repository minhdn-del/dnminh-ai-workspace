use std::path::PathBuf;
use std::sync::Mutex;

use crate::models::InstanceLaunchMode;
use crate::modules::{claude_instance, claude_session_usage::{self, UsageQuery, UsageReport}};

static SCAN_LOCK: Mutex<()> = Mutex::new(());

#[tauri::command]
pub async fn claude_query_session_usage(query: Option<UsageQuery>) -> Result<UsageReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = SCAN_LOCK.try_lock().map_err(|_| "Đang đọc thống kê Claude; vui lòng thử lại sau.")?;
        let mut roots = vec![claude_instance::get_default_claude_cli_config_dir()?.join("projects")];
        if let Some(config) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|value| !value.is_empty()) {
            roots.push(PathBuf::from(config).join("projects"));
        }
        let mut profile_error = false;
        match claude_instance::load_instance_store() {
            Ok(store) => for profile in store.instances {
                if profile.launch_mode == InstanceLaunchMode::Cli {
                    roots.push(PathBuf::from(profile.user_data_dir).join("projects"));
                }
            },
            Err(_) => profile_error = true,
        }
        let mut report = claude_session_usage::query_roots(&roots, query.unwrap_or_default())?;
        if profile_error { report.partial = true; report.warning_count += 1; }
        Ok(report)
    }).await.map_err(|error| format!("Không thể đọc thống kê token Claude: {error}"))?
}
