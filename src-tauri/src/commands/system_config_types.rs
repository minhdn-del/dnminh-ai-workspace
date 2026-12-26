use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};
use tauri::{Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use url::Url;

use crate::modules;
use crate::modules::config::{
    self, CloseWindowBehavior, UserConfig, DEFAULT_WS_PORT,
};
use crate::modules::websocket;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static GENERAL_CONFIG_SAVE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub(crate) fn lock_general_config_transaction() -> Result<std::sync::MutexGuard<'static, ()>, String>
{
    GENERAL_CONFIG_SAVE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .map_err(|_| "Khoá lưu cấu hình chung bị hỏng".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub ws_enabled: bool,
    pub ws_port: u16,
    /// Port in use, which may differ from the configured one
    pub actual_port: Option<u16>,
    pub default_port: u16,
    pub global_proxy_enabled: bool,
    pub global_proxy_url: String,
    /// NO_PROXY list, comma separated
    pub global_proxy_no_proxy: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConfigSaveResult {
    pub needs_restart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub language: String,
    pub default_terminal: String,
    /// App theme: "light", "dark" or "system"
    pub theme: String,
    pub theme_color: String,
    pub reduced_motion_enabled: bool,
    pub ui_scale: f64,
    /// Auto refresh interval in minutes, -1 turns it off
    pub auto_refresh_minutes: i32,
    /// Codex auto refresh interval in minutes, -1 turns it off
    pub codex_auto_refresh_minutes: i32,
    pub codex_auto_refresh_plan_types: Vec<String>,
    /// Also write the WSL config when switching Codex accounts (Windows only)
    pub codex_sync_wsl: bool,
    /// Show the API service quota inside the Codex client
    pub codex_app_ui_injection_enabled: bool,
    pub codex_app_api_quota_compat_enabled: bool,
    pub codex_app_native_predictions_enabled: bool,
    pub codex_wsl_config_dir: String,
    /// Claude auto refresh interval in minutes, -1 turns it off
    pub claude_auto_refresh_minutes: i32,
    /// Window close behavior: "ask", "minimize" or "quit"
    pub close_behavior: String,
    pub show_tray_icon: bool,
    pub startup_minimized: bool,
    pub remember_main_window_state: bool,
    /// Start page: `last` or a page id
    pub startup_page: String,
    pub app_auto_launch_enabled: bool,
    pub token_keeper_enabled: bool,
    pub auto_import_from_local_enabled: bool,
    /// Antigravity IDE launch path, empty means the default
    pub antigravity_app_path: String,
    pub antigravity_legacy_app_path: String,
    /// Codex launch path, empty means the default
    pub codex_app_path: String,
    /// Official desktop version used by the OAuth hosted login, empty follows the remote default
    pub codex_oauth_app_version: String,
    /// Claude desktop launch path, empty means the default
    pub claude_app_path: String,
    /// Folders to scan for the Claude desktop app, one per line
    pub claude_app_scan_roots: String,
    /// App restarted together with a Codex account switch
    pub codex_specified_app_path: String,
    pub codex_launch_on_switch: bool,
    pub codex_automatic_session_repair: config::CodexAutomaticSessionRepair,
    pub codex_auto_restore_takeover_on_launch: bool,
    pub antigravity_launch_on_switch: bool,
    pub antigravity_desktop_layout: config::AntigravityDesktopLayout,
    pub antigravity_desktop_permission: config::AntigravityDesktopPermission,
    pub antigravity_desktop_quota_capsule_enabled: bool,
    pub codex_restart_specified_app_on_switch: bool,
    pub codex_local_access_entry_visible: bool,
    /// Hide the relay / New API quota panel in the Codex overview
    pub codex_hide_relay_quota: bool,
    pub top_right_ad_visible: bool,
    /// Switch Antigravity on disk and through the extension without a restart
    pub antigravity_dual_switch_no_restart_enabled: bool,
    pub auto_switch_enabled: bool,
    /// Percent
    pub auto_switch_threshold: i32,
    pub auto_switch_credits_enabled: bool,
    /// Remaining credits
    pub auto_switch_credits_threshold: i32,
    /// Use separate thresholds for the 5-hour and the weekly window
    pub auto_switch_window_thresholds_enabled: bool,
    /// 5-hour window threshold in percent
    pub auto_switch_five_hour_threshold: i32,
    /// Weekly window threshold in percent
    pub auto_switch_weekly_threshold: i32,
    /// any_group | selected_groups
    pub auto_switch_scope_mode: String,
    pub auto_switch_selected_group_ids: Vec<String>,
    /// all_accounts | selected_accounts
    pub auto_switch_account_scope_mode: String,
    pub auto_switch_selected_account_ids: Vec<String>,
    pub codex_auto_switch_enabled: bool,
    /// Short-window threshold in percent; applies to primary_window when its length is unknown
    pub codex_auto_switch_primary_threshold: i32,
    /// Weekly threshold in percent; applies to secondary_window when its length is unknown
    pub codex_auto_switch_secondary_threshold: i32,
    /// all_accounts | selected_accounts
    pub codex_auto_switch_account_scope_mode: String,
    pub codex_auto_switch_selected_account_ids: Vec<String>,
    pub quota_alert_enabled: bool,
    pub quota_alert_threshold: i32,
    pub codex_quota_alert_enabled: bool,
    pub codex_quota_alert_threshold: i32,
    /// Short-window alert threshold in percent; applies to primary_window when its length is unknown
    pub codex_quota_alert_primary_threshold: i32,
    /// Weekly alert threshold in percent; applies to secondary_window when its length is unknown
    pub codex_quota_alert_secondary_threshold: i32,
    pub claude_quota_alert_enabled: bool,
    pub claude_quota_alert_threshold: i32,
    /// Show Claude quota as remaining percent; false keeps the used percent
    pub claude_quota_display_remaining: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntigravityInstalledVersionInfo {
    pub product_name: String,
    pub version: String,
    pub app_path: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AntigravityVersionScanMode {
    Quick,
    Full,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoBackupSettings {
    pub enabled: bool,
    pub include_accounts: bool,
    pub include_config: bool,
    pub retention_days: i32,
    /// ISO 8601
    pub last_backup_at: Option<String>,
    pub directory_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoBackupFileEntry {
    pub file_name: String,
    pub path: String,
    /// json / zip
    pub file_kind: String,
    pub size_bytes: u64,
    /// Milliseconds since the epoch
    pub modified_at_ms: Option<i64>,
    /// ZIP archive with the same base name
    pub archive_file_name: Option<String>,
    pub archive_path: Option<String>,
    pub archive_size_bytes: Option<u64>,
    pub platforms: Vec<AutoBackupPlatformEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoBackupPlatformEntry {
    pub platform: String,
    pub account_count: u64,
}

const DEFAULT_UI_SCALE: f64 = 1.0;
const MIN_UI_SCALE: f64 = 0.3;
const MAX_UI_SCALE: f64 = 2.0;
const ANTIGRAVITY_VERSION_BADGE_TIMEOUT_MS: u64 = 1200;
const ANTIGRAVITY_VERSION_FULL_SCAN_TIMEOUT_MS: u64 = 30_000;
const AUTO_SWITCH_ACCOUNT_SCOPE_ALL: &str = "all_accounts";
const AUTO_SWITCH_ACCOUNT_SCOPE_SELECTED: &str = "selected_accounts";
static ANTIGRAVITY_VERSION_INFO_CACHE: OnceLock<
    Mutex<HashMap<String, AntigravityInstalledVersionInfo>>,
> = OnceLock::new();

fn trim_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn json_string_field(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .and_then(trim_non_empty)
    })
}

#[path = "antigravity_desktop_asar.rs"]
mod antigravity_desktop_asar;

fn antigravity_asar_candidates(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("resources").join("app.asar"),
        root.join("Contents").join("Resources").join("app.asar"),
    ]
}

/// Antigravity 2.x ships its metadata inside `app.asar`. An in-place reinstall over
/// 1.x can leave a stale unpacked `resources/app/product.json` behind, so the packed
/// archive (what Electron actually runs) must win over it.
fn read_antigravity_desktop_asar_metadata(root: &Path) -> Option<AntigravityInstalledVersionInfo> {
    antigravity_asar_candidates(root).into_iter().find_map(|archive| {
        let version = antigravity_desktop_asar::desktop_version_from_asar(&archive)?;
        Some(AntigravityInstalledVersionInfo {
            product_name: "Antigravity".to_string(),
            version,
            app_path: root.to_string_lossy().to_string(),
            source: "app.asar/package.json".to_string(),
        })
    })
}

fn read_antigravity_root_file_metadata(
    root: &Path,
    target: Option<&str>,
) -> Option<AntigravityInstalledVersionInfo> {
    if normalize_antigravity_metadata_target(target) != Some("antigravity_ide") {
        if let Some(info) = read_antigravity_desktop_asar_metadata(root) {
            return Some(info);
        }
    }
    read_antigravity_product_json_metadata(root)
}

fn antigravity_product_json_candidates(root: &Path) -> Vec<PathBuf> {
    vec![
        root.join("resources").join("app").join("product.json"),
        root.join("app").join("product.json"),
    ]
}

fn read_antigravity_product_json_metadata(root: &Path) -> Option<AntigravityInstalledVersionInfo> {
    for path in antigravity_product_json_candidates(root) {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
            continue;
        };
        let Some(version) = json_string_field(&value, &["ideVersion", "version"]) else {
            continue;
        };
        let product_name = json_string_field(
            &value,
            &["nameShort", "nameLong", "productName", "applicationName"],
        )
        .unwrap_or_else(|| "Antigravity".to_string());
        return Some(AntigravityInstalledVersionInfo {
            product_name,
            version,
            app_path: root.to_string_lossy().to_string(),
            source: "product.json".to_string(),
        });
    }
    None
}

fn find_antigravity_windows_exe(root: &Path) -> Option<PathBuf> {
    if root.is_file() {
        return Some(root.to_path_buf());
    }

    let candidates = [
        root.join("Antigravity.exe"),
        root.join("Antigravity IDE.exe"),
        root.join("antigravity.exe"),
        root.join("antigravity-ide.exe"),
        root.join("Electron.exe"),
    ];
    candidates.into_iter().find(|path| path.exists())
}

fn read_powershell_json_for_antigravity_exe(
    exe_path: &Path,
    script: &str,
) -> Option<serde_json::Value> {
    let mut command = std::process::Command::new("powershell");
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("COCKPIT_ANTIGRAVITY_EXE_PATH", exe_path.as_os_str());
    let output = modules::process_timeout::output_with_timeout(
        &mut command,
        std::time::Duration::from_secs(5),
    )
    .map_err(|error| {
        modules::logger::log_warn(&format!(
            "[Antigravity] Windows version metadata PowerShell probe failed: {error}"
        ))
    })
    .ok()?;
    if !output.status.success() {
        modules::logger::log_warn(&format!(
            "[Antigravity] Windows version metadata PowerShell probe failed: status={}",
            output.status
        ));
        return None;
    }

    serde_json::from_slice::<serde_json::Value>(&output.stdout).ok()
}

fn build_antigravity_windows_version_info(
    value: serde_json::Value,
    exe_path: &Path,
    source: &str,
) -> Option<AntigravityInstalledVersionInfo> {
    let version = json_string_field(&value, &["ProductVersion", "FileVersion", "DisplayVersion"])?;
    let product_name = json_string_field(&value, &["ProductName", "DisplayName"])
        .unwrap_or_else(|| "Antigravity".to_string());

    Some(AntigravityInstalledVersionInfo {
        product_name,
        version,
        app_path: exe_path.to_string_lossy().to_string(),
        source: source.to_string(),
    })
}

fn read_antigravity_windows_uninstall_metadata(
    exe_path: &Path,
) -> Option<AntigravityInstalledVersionInfo> {
    let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8

function Normalize-RegistryPath([string]$value) {
  if ([string]::IsNullOrWhiteSpace($value)) { return $null }
  $clean = $value.Trim().Trim('"')
  $clean = $clean -replace ',\d+$',''
  try { return [System.IO.Path]::GetFullPath($clean) } catch { return $clean }
}

$exe = [Environment]::GetEnvironmentVariable('COCKPIT_ANTIGRAVITY_EXE_PATH', 'Process')
if ([string]::IsNullOrWhiteSpace($exe)) { exit 3 }
$exe = [System.IO.Path]::GetFullPath($exe)

$roots = @(
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
)

$match = Get-ItemProperty -Path $roots -ErrorAction SilentlyContinue |
  Where-Object {
    $_.DisplayName -like 'Antigravity*' -and (
      ((Normalize-RegistryPath $_.DisplayIcon) -ieq $exe) -or
      ($_.InstallLocation -and $exe.StartsWith(
        (Normalize-RegistryPath $_.InstallLocation).TrimEnd('\') + '\',
        [System.StringComparison]::OrdinalIgnoreCase
      ))
    )
  } |
  Select-Object -First 1

if (-not $match) { exit 4 }

[pscustomobject]@{
  DisplayName = $match.DisplayName
  DisplayVersion = $match.DisplayVersion
} | ConvertTo-Json -Compress
"#;

    let value = read_powershell_json_for_antigravity_exe(exe_path, script)?;
    build_antigravity_windows_version_info(value, exe_path, "UninstallRegistry")
}

fn read_antigravity_windows_exe_metadata(root: &Path) -> Option<AntigravityInstalledVersionInfo> {
    let exe_path = find_antigravity_windows_exe(root)?;
    let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
$p = [Environment]::GetEnvironmentVariable('COCKPIT_ANTIGRAVITY_EXE_PATH', 'Process')
if ([string]::IsNullOrWhiteSpace($p)) { exit 3 }
if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { exit 2 }
$v = (Get-Item -LiteralPath $p).VersionInfo
if ([string]::IsNullOrWhiteSpace($v.ProductVersion) -and [string]::IsNullOrWhiteSpace($v.FileVersion)) { exit 4 }
[pscustomobject]@{
  ProductName = $v.ProductName
  ProductVersion = $v.ProductVersion
  FileVersion = $v.FileVersion
} | ConvertTo-Json -Compress
"#;

    read_powershell_json_for_antigravity_exe(&exe_path, script)
        .and_then(|value| build_antigravity_windows_version_info(value, &exe_path, "VersionInfo"))
        .or_else(|| read_antigravity_windows_uninstall_metadata(&exe_path))
}

fn normalize_antigravity_metadata_root(path: &Path) -> Option<PathBuf> {
    let normalized = path.to_path_buf();
    crate::modules::process::antigravity_install_root_from_path(&normalized)
}

fn push_unique_antigravity_candidate(candidates: &mut Vec<PathBuf>, path: PathBuf) {
    let exists = {
        let normalized_key = path.to_string_lossy().to_ascii_lowercase();
        candidates
            .iter()
            .any(|item| item.to_string_lossy().to_ascii_lowercase() == normalized_key)
    };
    if !exists {
        candidates.push(path);
    }
}

fn normalize_antigravity_metadata_target(target: Option<&str>) -> Option<&'static str> {
    match target.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "antigravity" => Some("antigravity"),
        "antigravity_ide" | "antigravity-ide" | "ide" => Some("antigravity_ide"),
        _ => None,
    }
}

fn normalize_antigravity_version_scan_mode(raw: Option<&str>) -> AntigravityVersionScanMode {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "full" | "complete" => AntigravityVersionScanMode::Full,
        _ => AntigravityVersionScanMode::Quick,
    }
}

fn antigravity_version_cache() -> &'static Mutex<HashMap<String, AntigravityInstalledVersionInfo>> {
    ANTIGRAVITY_VERSION_INFO_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn antigravity_version_cache_key(target: Option<&str>) -> String {
    normalize_antigravity_metadata_target(target)
        .unwrap_or("all")
        .to_string()
}

fn cache_antigravity_installed_version_info(
    target: Option<&str>,
    info: &AntigravityInstalledVersionInfo,
) {
    if let Ok(mut cache) = antigravity_version_cache().lock() {
        cache.insert(antigravity_version_cache_key(target), info.clone());
    }
}

pub fn get_cached_antigravity_installed_version_info_for_target(
    target: Option<&str>,
) -> Option<AntigravityInstalledVersionInfo> {
    antigravity_version_cache()
        .lock()
        .ok()
        .and_then(|cache| cache.get(&antigravity_version_cache_key(target)).cloned())
}

fn antigravity_metadata_root_matches_target(root: &Path, target: Option<&str>) -> bool {
    let Some(target) = normalize_antigravity_metadata_target(target) else {
        return true;
    };
    let value = root.to_string_lossy().to_ascii_lowercase();
    match target {
        "antigravity" => {
            value.ends_with("antigravity")
                || value.ends_with("antigravity.exe")
                || (root.is_dir()
                    && (root.join("Antigravity.exe").exists()
                        || root.join("antigravity.exe").exists()))
        }
        "antigravity_ide" => {
            value.contains("antigravity ide")
                || value.contains("antigravity-ide")
                || (root.is_dir()
                    && (root.join("Antigravity IDE.exe").exists()
                        || root.join("antigravity-ide.exe").exists()))
        }
        _ => true,
    }
}

fn antigravity_metadata_candidates(
    target: Option<&str>,
    scan_mode: AntigravityVersionScanMode,
) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let configured = config::get_user_config();
    for (kind, path) in [
        ("antigravity", &configured.antigravity_legacy_app_path),
        ("antigravity_ide", &configured.antigravity_app_path),
    ] {
        if path.trim().is_empty()
            || normalize_antigravity_metadata_target(target).is_some_and(|target| target != kind)
        {
            continue;
        }
        if let Some(root) = normalize_antigravity_metadata_root(Path::new(path.trim())) {
            if antigravity_metadata_root_matches_target(&root, target) {
                push_unique_antigravity_candidate(&mut candidates, root);
            }
        }
    }

    {
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local_appdata).join("Programs");
            match normalize_antigravity_metadata_target(target) {
                Some("antigravity") => roots.push(base.join("Antigravity")),
                Some("antigravity_ide") => roots.push(base.join("Antigravity IDE")),
                _ => {
                    roots.push(base.join("Antigravity"));
                    roots.push(base.join("Antigravity IDE"));
                }
            }
        }
        if let Ok(program_files) = std::env::var("PROGRAMFILES") {
            let base = PathBuf::from(program_files);
            match normalize_antigravity_metadata_target(target) {
                Some("antigravity") => roots.push(base.join("Antigravity")),
                Some("antigravity_ide") => roots.push(base.join("Antigravity IDE")),
                _ => {
                    roots.push(base.join("Antigravity"));
                    roots.push(base.join("Antigravity IDE"));
                }
            }
        }
        if let Ok(program_files_x86) = std::env::var("PROGRAMFILES(X86)") {
            let base = PathBuf::from(program_files_x86);
            match normalize_antigravity_metadata_target(target) {
                Some("antigravity") => roots.push(base.join("Antigravity")),
                Some("antigravity_ide") => roots.push(base.join("Antigravity IDE")),
                _ => {
                    roots.push(base.join("Antigravity"));
                    roots.push(base.join("Antigravity IDE"));
                }
            }
        }
        for path in roots {
            if crate::modules::process::can_probe_passive_windows_path(&path.to_string_lossy())
                && path.exists()
            {
                push_unique_antigravity_candidate(&mut candidates, path);
            }
        }

        if scan_mode == AntigravityVersionScanMode::Full {
            let push_detected_candidate = |candidates: &mut Vec<PathBuf>, path: PathBuf| {
                if let Some(root) = normalize_antigravity_metadata_root(&path) {
                    if antigravity_metadata_root_matches_target(&root, target) {
                        push_unique_antigravity_candidate(candidates, root);
                    }
                }
            };

            match normalize_antigravity_metadata_target(target) {
                Some("antigravity") => {
                    if let Some(path) =
                        crate::modules::process::detect_antigravity_legacy_exec_path()
                    {
                        push_detected_candidate(&mut candidates, path);
                    }
                }
                Some("antigravity_ide") => {
                    if let Some(path) = crate::modules::process::detect_antigravity_exec_path() {
                        push_detected_candidate(&mut candidates, path);
                    }
                }
                _ => {
                    if let Some(path) =
                        crate::modules::process::detect_antigravity_legacy_exec_path()
                    {
                        push_detected_candidate(&mut candidates, path);
                    }
                    if let Some(path) = crate::modules::process::detect_antigravity_exec_path() {
                        push_detected_candidate(&mut candidates, path);
                    }
                }
            }
        }
    }

    candidates
}

/// IDE and Electron publish different versions. Only the product's IDE version
/// determines whether it signs in through the shared App/agy Hub.
pub(crate) fn antigravity_ide_uses_shared_credentials() -> bool {
    antigravity_metadata_candidates(Some("antigravity_ide"), AntigravityVersionScanMode::Quick)
        .into_iter()
        .flat_map(|root| antigravity_product_json_candidates(&root))
        .filter_map(|path| fs::read_to_string(path).ok())
        .filter_map(|content| serde_json::from_str::<serde_json::Value>(&content).ok())
        .find_map(|product| {
            json_string_field(&product, &["ideVersion"])
                .and_then(|version| antigravity_ide_version_uses_shared_credentials(&version))
        })
        .unwrap_or(false)
}

fn antigravity_ide_version_uses_shared_credentials(version: &str) -> Option<bool> {
    let mut parts = version.trim().trim_start_matches(['v', 'V']).split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    Some((major, minor) >= (2, 6))
}

fn resolve_antigravity_installed_version_info_for_target_with_mode(
    target: Option<&str>,
    scan_mode: AntigravityVersionScanMode,
) -> Option<AntigravityInstalledVersionInfo> {
    for root in antigravity_metadata_candidates(target, scan_mode) {
        if let Some(info) = read_antigravity_root_file_metadata(&root, target) {
            return Some(info);
        }

        if scan_mode == AntigravityVersionScanMode::Full {
            if let Some(info) = read_antigravity_windows_exe_metadata(&root) {
                return Some(info);
            }
        }
    }

    None
}

fn detect_and_cache_antigravity_installed_version_info_for_target(
    target: Option<&str>,
    scan_mode: AntigravityVersionScanMode,
) -> Option<AntigravityInstalledVersionInfo> {
    let info = resolve_antigravity_installed_version_info_for_target_with_mode(target, scan_mode);
    if let Some(ref value) = info {
        cache_antigravity_installed_version_info(target, value);
    }
    info
}

pub fn resolve_antigravity_installed_version_info_for_target(
    target: Option<&str>,
) -> Option<AntigravityInstalledVersionInfo> {
    detect_and_cache_antigravity_installed_version_info_for_target(
        target,
        AntigravityVersionScanMode::Full,
    )
}

fn resolve_antigravity_installed_version_info_quick_for_target(
    target: Option<&str>,
) -> Option<AntigravityInstalledVersionInfo> {
    detect_and_cache_antigravity_installed_version_info_for_target(
        target,
        AntigravityVersionScanMode::Quick,
    )
}

fn normalize_auto_switch_account_scope_mode(raw: &str) -> String {
    if raw.trim().to_lowercase() == AUTO_SWITCH_ACCOUNT_SCOPE_SELECTED {
        AUTO_SWITCH_ACCOUNT_SCOPE_SELECTED.to_string()
    } else {
        AUTO_SWITCH_ACCOUNT_SCOPE_ALL.to_string()
    }
}

fn normalize_auto_switch_selected_account_ids(raw: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in raw {
        let normalized = item.trim().to_string();
        if normalized.is_empty() || !seen.insert(normalized.clone()) {
            continue;
        }
        result.push(normalized);
    }
    result
}

fn apply_codex_quota_alert_thresholds(
    config: &mut UserConfig,
    threshold: Option<i32>,
    primary_threshold: Option<i32>,
    secondary_threshold: Option<i32>,
) {
    let inherited_threshold = threshold.and_then(|value| {
        let changed = config.codex_quota_alert_threshold != value;
        config.codex_quota_alert_threshold = value;
        changed.then_some(value)
    });

    if let Some(value) = primary_threshold.or(inherited_threshold) {
        config.codex_quota_alert_primary_threshold = value;
    }
    if let Some(value) = secondary_threshold.or(inherited_threshold) {
        config.codex_quota_alert_secondary_threshold = value;
    }
}

fn is_general_config_patch_field(key: &str) -> bool {
    matches!(
        key,
        "language"
            | "default_terminal"
            | "theme"
            | "theme_color"
            | "reduced_motion_enabled"
            | "ui_scale"
            | "auto_refresh_minutes"
            | "codex_auto_refresh_minutes"
            | "codex_auto_refresh_plan_types"
            | "codex_sync_wsl"
            | "codex_app_ui_injection_enabled"
            | "codex_app_api_quota_compat_enabled"
            | "codex_app_native_predictions_enabled"
            | "codex_wsl_config_dir"
            | "claude_auto_refresh_minutes"
            | "close_behavior"
            | "show_tray_icon"
            | "startup_minimized"
            | "remember_main_window_state"
            | "startup_page"
            | "app_auto_launch_enabled"
            | "token_keeper_enabled"
            | "auto_import_from_local_enabled"
            | "antigravity_app_path"
            | "antigravity_legacy_app_path"
            | "codex_app_path"
            | "codex_oauth_app_version"
            | "claude_app_path"
            | "claude_app_scan_roots"
            | "codex_specified_app_path"
            | "codex_launch_on_switch"
            | "codex_automatic_session_repair"
            | "codex_auto_restore_takeover_on_launch"
            | "antigravity_launch_on_switch"
            | "antigravity_desktop_layout"
            | "antigravity_desktop_permission"
            | "antigravity_desktop_quota_capsule_enabled"
            | "codex_restart_specified_app_on_switch"
            | "codex_local_access_entry_visible"
            | "codex_hide_relay_quota"
            | "top_right_ad_visible"
            | "antigravity_dual_switch_no_restart_enabled"
            | "auto_switch_enabled"
            | "auto_switch_threshold"
            | "auto_switch_credits_enabled"
            | "auto_switch_credits_threshold"
            | "auto_switch_window_thresholds_enabled"
            | "auto_switch_five_hour_threshold"
            | "auto_switch_weekly_threshold"
            | "auto_switch_scope_mode"
            | "auto_switch_selected_group_ids"
            | "auto_switch_account_scope_mode"
            | "auto_switch_selected_account_ids"
            | "codex_auto_switch_enabled"
            | "codex_auto_switch_primary_threshold"
            | "codex_auto_switch_secondary_threshold"
            | "codex_auto_switch_account_scope_mode"
            | "codex_auto_switch_selected_account_ids"
            | "quota_alert_enabled"
            | "quota_alert_threshold"
            | "codex_quota_alert_enabled"
            | "codex_quota_alert_threshold"
            | "codex_quota_alert_primary_threshold"
            | "codex_quota_alert_secondary_threshold"
            | "claude_quota_alert_enabled"
            | "claude_quota_alert_threshold"
            | "claude_quota_display_remaining"
    )
}

fn json_i32(updates: &JsonMap<String, JsonValue>, key: &str) -> Result<Option<i32>, String> {
    let Some(value) = updates.get(key) else {
        return Ok(None);
    };
    let value = value
        .as_i64()
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| format!("Trường cấu hình {} phải là số nguyên", key))?;
    Ok(Some(value))
}

fn apply_general_config_updates(
    current: &mut UserConfig,
    updates: &JsonMap<String, JsonValue>,
) -> Result<(), String> {
    for key in updates.keys() {
        if !is_general_config_patch_field(key) {
            return Err(format!("Trường cấu hình chung không được hỗ trợ: {}", key));
        }
    }

    let mut value = serde_json::to_value(&*current)
        .map_err(|error| format!("Không chuyển được cấu hình chung hiện tại sang JSON: {}", error))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| "Cấu trúc cấu hình chung hiện tại không hợp lệ".to_string())?;
    for (key, value) in updates {
        object.insert(key.clone(), value.clone());
    }
    let mut next: UserConfig = serde_json::from_value(value)
        .map_err(|error| format!("Kiểu dữ liệu của trường cấu hình chung không hợp lệ: {}", error))?;

    if updates.contains_key("language") {
        next.language = next.language.to_lowercase();
    }
    if updates.contains_key("ui_scale") {
        next.ui_scale = sanitize_ui_scale(next.ui_scale);
    }
    if updates.contains_key("startup_page") {
        next.startup_page = config::normalize_startup_page(&next.startup_page);
    }
    if updates.contains_key("theme_color") {
        next.theme_color = config::normalize_theme_color(&next.theme_color);
    }

    macro_rules! trim_string_field {
        ($key:literal, $field:ident) => {
            if updates.contains_key($key) {
                next.$field = next.$field.trim().to_string();
            }
        };
    }
    macro_rules! normalize_app_path_field {
        ($key:literal, $field:ident) => {
            if updates.contains_key($key) {
                next.$field = modules::process::normalize_windows_user_facing_path(&next.$field);
            }
        };
    }
    normalize_app_path_field!("antigravity_app_path", antigravity_app_path);
    normalize_app_path_field!("antigravity_legacy_app_path", antigravity_legacy_app_path);
    normalize_app_path_field!("codex_app_path", codex_app_path);
    trim_string_field!("codex_oauth_app_version", codex_oauth_app_version);
    normalize_app_path_field!("claude_app_path", claude_app_path);
    trim_string_field!("claude_app_scan_roots", claude_app_scan_roots);
    normalize_app_path_field!("codex_specified_app_path", codex_specified_app_path);

    if updates.contains_key("auto_switch_scope_mode") {
        let normalized = next.auto_switch_scope_mode.trim();
        next.auto_switch_scope_mode = if normalized.is_empty() {
            current.auto_switch_scope_mode.clone()
        } else {
            normalized.to_string()
        };
    }
    if updates.contains_key("auto_switch_account_scope_mode") {
        next.auto_switch_account_scope_mode =
            normalize_auto_switch_account_scope_mode(&next.auto_switch_account_scope_mode);
    }
    if updates.contains_key("auto_switch_selected_account_ids") {
        next.auto_switch_selected_account_ids =
            normalize_auto_switch_selected_account_ids(&next.auto_switch_selected_account_ids);
    }
    if updates.contains_key("codex_auto_switch_account_scope_mode") {
        next.codex_auto_switch_account_scope_mode =
            normalize_auto_switch_account_scope_mode(&next.codex_auto_switch_account_scope_mode);
    }
    if updates.contains_key("codex_auto_switch_selected_account_ids") {
        next.codex_auto_switch_selected_account_ids = normalize_auto_switch_selected_account_ids(
            &next.codex_auto_switch_selected_account_ids,
        );
    }

    let codex_threshold = json_i32(updates, "codex_quota_alert_threshold")?;
    let codex_primary = json_i32(updates, "codex_quota_alert_primary_threshold")?;
    let codex_secondary = json_i32(updates, "codex_quota_alert_secondary_threshold")?;
    let mut thresholds = current.clone();
    apply_codex_quota_alert_thresholds(
        &mut thresholds,
        codex_threshold,
        codex_primary,
        codex_secondary,
    );
    next.codex_quota_alert_threshold = thresholds.codex_quota_alert_threshold;
    next.codex_quota_alert_primary_threshold = thresholds.codex_quota_alert_primary_threshold;
    next.codex_quota_alert_secondary_threshold = thresholds.codex_quota_alert_secondary_threshold;

    *current = next;
    Ok(())
}
