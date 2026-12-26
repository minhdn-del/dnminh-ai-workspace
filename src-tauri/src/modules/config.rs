use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

#[path = "antigravity_launch_preferences.rs"]
mod antigravity_launch_preferences;
pub use antigravity_launch_preferences::{AntigravityDesktopLayout, AntigravityDesktopPermission};

pub(crate) fn deserialize_enum_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    Ok(parse_persisted_enum(String::deserialize(deserializer)?).unwrap_or_default())
}

pub(crate) fn parse_persisted_enum<T: serde::de::DeserializeOwned>(value: String) -> Option<T> {
    let deserializer = serde::de::value::StringDeserializer::<serde::de::value::Error>::new(value);
    match T::deserialize(deserializer) {
        Ok(value) => Some(value),
        Err(_) => {
            crate::modules::logger::log_warn(&format!(
                "Dữ liệu đã lưu có giá trị lạ, dùng mặc định của trường: type={}",
                std::any::type_name::<T>()
            ));
            None
        }
    }
}

pub const DEFAULT_WS_PORT: u16 = 19528;

/// Try up to 100 ports from the configured one
pub const PORT_RANGE: u16 = 100;

/// Service state file, read by external clients
const SERVER_STATUS_FILE: &str = "server.json";

const USER_CONFIG_FILE: &str = "config.json";
const USER_CONFIG_LOCK_FILE: &str = "config.json.lock";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodexAutomaticSessionRepair {
    Off,
    IndexOnly,
    #[default]
    Quick,
}

/// Service state shared with other clients through a file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerStatus {
    /// Port the service is bound to
    pub ws_port: u16,
    pub version: String,
    /// Tells whether the service is still alive
    pub pid: u32,
    pub started_at: i64,
    /// Session token of this process's WebSocket, required for risky actions (#1104)
    #[serde(default)]
    pub auth_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default = "default_ws_enabled")]
    pub ws_enabled: bool,
    /// Preferred WebSocket port; the bound port may differ
    #[serde(default = "default_ws_port")]
    pub ws_port: u16,
    /// Global proxy, applied only to managed launches
    #[serde(default = "default_global_proxy_enabled")]
    pub global_proxy_enabled: bool,
    #[serde(default = "default_global_proxy_url")]
    pub global_proxy_url: String,
    /// NO_PROXY list, comma separated
    #[serde(default = "default_global_proxy_no_proxy")]
    pub global_proxy_no_proxy: String,
    #[serde(default)]
    pub codex_proxy_direct_hosts: Vec<String>,
    #[serde(default = "default_diagnostics_error_reporting_enabled")]
    pub diagnostics_error_reporting_enabled: bool,
    #[serde(default = "default_diagnostics_error_reporting_debug")]
    pub diagnostics_error_reporting_debug: bool,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_default_terminal")]
    pub default_terminal: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Color set: default / nord / tokyo-night / catppuccin / gruvbox / everforest
    #[serde(default = "default_theme_color")]
    pub theme_color: String,
    #[serde(default = "default_reduced_motion_enabled")]
    pub reduced_motion_enabled: bool,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f64,
    /// Auto refresh interval in minutes, -1 turns it off
    #[serde(default = "default_auto_refresh")]
    pub auto_refresh_minutes: i32,
    /// Codex auto refresh interval in minutes, -1 turns it off
    #[serde(default = "default_codex_auto_refresh")]
    pub codex_auto_refresh_minutes: i32,
    /// Plans refreshed for OAuth accounts; old configs mean all, an explicit empty list turns it off.
    #[serde(default = "default_codex_auto_refresh_plan_types")]
    pub codex_auto_refresh_plan_types: Vec<String>,
    /// Also write the WSL config when switching Codex accounts (Windows only)
    #[serde(default = "default_codex_sync_wsl")]
    pub codex_sync_wsl: bool,
    /// Show the API service quota inside the Codex client
    #[serde(default = "default_codex_app_ui_injection_enabled")]
    pub codex_app_ui_injection_enabled: bool,
    /// Extras for the official client, applied when the instance restarts.
    #[serde(default = "default_codex_app_enhancements_enabled")]
    pub codex_app_api_quota_compat_enabled: bool,
    /// Native next-step prediction in local API mode; uses extra provider quota, on by default.
    #[serde(default = "default_codex_app_native_predictions_enabled")]
    pub codex_app_native_predictions_enabled: bool,
    /// Turned on once for old configs, then the user decides.
    #[serde(default)]
    pub(crate) codex_app_native_predictions_default_on_migrated: bool,
    #[serde(default = "default_codex_wsl_config_dir")]
    pub codex_wsl_config_dir: String,
    /// Claude auto refresh interval in minutes, -1 turns it off
    #[serde(default = "default_claude_auto_refresh")]
    pub claude_auto_refresh_minutes: i32,
    #[serde(default = "default_close_behavior", deserialize_with = "deserialize_enum_or_default")]
    pub close_behavior: CloseWindowBehavior,
    #[serde(default = "default_show_tray_icon")]
    pub show_tray_icon: bool,
    #[serde(default = "default_startup_minimized")]
    pub startup_minimized: bool,
    /// Whether "minimize after startup" has been turned off once
    #[serde(default = "default_startup_minimized_default_off_migrated")]
    pub startup_minimized_default_off_migrated: bool,
    #[serde(default = "default_remember_main_window_state")]
    pub remember_main_window_state: bool,
    /// Start page: `last` or a page id such as dashboard or codex
    #[serde(default = "default_startup_page")]
    pub startup_page: String,
    #[serde(default = "default_app_auto_launch_enabled")]
    pub app_auto_launch_enabled: bool,
    #[serde(default = "default_token_keeper_enabled")]
    pub token_keeper_enabled: bool,
    #[serde(default = "default_auto_import_from_local_enabled")]
    pub auto_import_from_local_enabled: bool,
    #[serde(default = "default_auto_backup_enabled")]
    pub auto_backup_enabled: bool,
    #[serde(default = "default_auto_backup_include_accounts")]
    pub auto_backup_include_accounts: bool,
    #[serde(default = "default_auto_backup_include_config")]
    pub auto_backup_include_config: bool,
    #[serde(default = "default_auto_backup_retention_days")]
    pub auto_backup_retention_days: i32,
    /// Whether the v0.22.1 retention migration (3 to 15 days) has run
    #[serde(default = "default_auto_backup_retention_days_migrated")]
    pub auto_backup_retention_days_migrated: bool,
    #[serde(default)]
    pub auto_backup_last_backup_at: Option<String>,
    /// Root of the local backups; empty means `backups` in the data folder
    #[serde(default)]
    pub backup_directory: String,
    /// Antigravity IDE launch path, empty means the default
    #[serde(default = "default_antigravity_app_path")]
    pub antigravity_app_path: String,
    #[serde(default)]
    pub antigravity_legacy_app_path: String,
    /// Codex launch path, empty means the default
    #[serde(default = "default_codex_app_path")]
    pub codex_app_path: String,
    /// Official desktop version used by the OAuth hosted login, empty follows the remote default
    #[serde(default)]
    pub codex_oauth_app_version: String,
    /// Claude desktop launch path, empty means the default
    #[serde(default = "default_claude_app_path")]
    pub claude_app_path: String,
    #[serde(default)]
    pub claude_cli_path: String,
    #[serde(default)]
    pub antigravity_cli_path: String,
    #[serde(default = "default_claude_app_scan_roots")]
    pub claude_app_scan_roots: String,
    /// App restarted together with a Codex account switch
    #[serde(default = "default_codex_specified_app_path")]
    pub codex_specified_app_path: String,
    #[serde(default = "default_codex_launch_on_switch")]
    pub codex_launch_on_switch: bool,
    #[serde(default, deserialize_with = "deserialize_enum_or_default")]
    pub codex_automatic_session_repair: CodexAutomaticSessionRepair,
    /// Restore the Codex proxy takeover at startup
    #[serde(default = "default_codex_auto_restore_takeover_on_launch")]
    pub codex_auto_restore_takeover_on_launch: bool,
    /// Keeps the old IDE switch preference; an explicit choice in the account dialog wins.
    #[serde(default = "default_antigravity_launch_on_switch")]
    pub antigravity_launch_on_switch: bool,
    #[serde(default, deserialize_with = "deserialize_enum_or_default")]
    pub antigravity_desktop_layout: AntigravityDesktopLayout,
    #[serde(default, deserialize_with = "deserialize_enum_or_default")]
    pub antigravity_desktop_permission: AntigravityDesktopPermission,
    #[serde(default = "default_antigravity_desktop_quota_capsule_enabled")]
    pub antigravity_desktop_quota_capsule_enabled: bool,
    #[serde(default = "default_codex_restart_specified_app_on_switch")]
    pub codex_restart_specified_app_on_switch: bool,
    #[serde(default = "default_codex_local_access_entry_visible")]
    pub codex_local_access_entry_visible: bool,
    /// Hide the relay / New API quota panel in the Codex overview
    #[serde(default = "default_codex_hide_relay_quota")]
    pub codex_hide_relay_quota: bool,
    #[serde(default = "default_top_right_ad_visible")]
    pub top_right_ad_visible: bool,
    /// Switch Antigravity on disk and through the extension without a restart
    #[serde(default = "default_antigravity_dual_switch_no_restart_enabled")]
    pub antigravity_dual_switch_no_restart_enabled: bool,
    #[serde(default = "default_auto_switch_enabled")]
    pub auto_switch_enabled: bool,
    /// Threshold in percent; any model below it triggers a switch
    #[serde(default = "default_auto_switch_threshold")]
    pub auto_switch_threshold: i32,
    #[serde(default = "default_auto_switch_credits_enabled")]
    pub auto_switch_credits_enabled: bool,
    /// Remaining credits
    #[serde(default = "default_auto_switch_credits_threshold")]
    pub auto_switch_credits_threshold: i32,
    /// Use separate thresholds for the 5-hour and the weekly window, as in Codex
    #[serde(default = "default_auto_switch_window_thresholds_enabled")]
    pub auto_switch_window_thresholds_enabled: bool,
    /// 5-hour window threshold in percent
    #[serde(default = "default_auto_switch_window_threshold")]
    pub auto_switch_five_hour_threshold: i32,
    /// Weekly window threshold in percent
    #[serde(default = "default_auto_switch_window_threshold")]
    pub auto_switch_weekly_threshold: i32,
    /// any_group | selected_groups
    #[serde(default = "default_auto_switch_scope_mode")]
    pub auto_switch_scope_mode: String,
    #[serde(default = "default_auto_switch_selected_group_ids")]
    pub auto_switch_selected_group_ids: Vec<String>,
    /// all_accounts | selected_accounts
    #[serde(default = "default_auto_switch_account_scope_mode")]
    pub auto_switch_account_scope_mode: String,
    #[serde(default = "default_auto_switch_selected_account_ids")]
    pub auto_switch_selected_account_ids: Vec<String>,
    #[serde(default = "default_codex_auto_switch_enabled")]
    pub codex_auto_switch_enabled: bool,
    /// Short-window threshold in percent; applies to primary_window when its length is unknown
    #[serde(default = "default_codex_auto_switch_primary_threshold")]
    pub codex_auto_switch_primary_threshold: i32,
    /// Weekly threshold in percent; applies to secondary_window when its length is unknown
    #[serde(default = "default_codex_auto_switch_secondary_threshold")]
    pub codex_auto_switch_secondary_threshold: i32,
    /// all_accounts | selected_accounts
    #[serde(default = "default_codex_auto_switch_account_scope_mode")]
    pub codex_auto_switch_account_scope_mode: String,
    #[serde(default = "default_codex_auto_switch_selected_account_ids")]
    pub codex_auto_switch_selected_account_ids: Vec<String>,
    #[serde(default = "default_quota_alert_enabled")]
    pub quota_alert_enabled: bool,
    /// Alert threshold in percent; any model below it triggers an alert
    #[serde(default = "default_quota_alert_threshold")]
    pub quota_alert_threshold: i32,
    #[serde(default = "default_codex_quota_alert_enabled")]
    pub codex_quota_alert_enabled: bool,
    #[serde(default = "default_codex_quota_alert_threshold")]
    pub codex_quota_alert_threshold: i32,
    /// Short-window alert threshold in percent; applies to primary_window when its length is unknown
    #[serde(default = "default_codex_quota_alert_primary_threshold")]
    pub codex_quota_alert_primary_threshold: i32,
    /// Weekly alert threshold in percent; applies to secondary_window when its length is unknown
    #[serde(default = "default_codex_quota_alert_secondary_threshold")]
    pub codex_quota_alert_secondary_threshold: i32,
    #[serde(default = "default_claude_quota_alert_enabled")]
    pub claude_quota_alert_enabled: bool,
    #[serde(default = "default_claude_quota_alert_threshold")]
    pub claude_quota_alert_threshold: i32,
    /// Show Claude quota as remaining percent; false keeps the used percent
    #[serde(default = "default_claude_quota_display_remaining")]
    pub claude_quota_display_remaining: bool,
    /// Set once the former default, the used percent, has been switched to what is left.
    #[serde(default = "default_claude_quota_left_migrated")]
    pub claude_quota_left_migrated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum CloseWindowBehavior {
    Ask,
    Minimize,
    Quit,
}

impl Default for CloseWindowBehavior {
    fn default() -> Self {
        CloseWindowBehavior::Ask
    }
}

fn default_ws_enabled() -> bool {
    true
}
fn default_ws_port() -> u16 {
    DEFAULT_WS_PORT
}
fn default_global_proxy_enabled() -> bool {
    false
}
fn default_global_proxy_url() -> String {
    String::new()
}
fn default_global_proxy_no_proxy() -> String {
    "127.0.0.1,localhost,::1".to_string()
}
fn default_diagnostics_error_reporting_enabled() -> bool {
    true
}
fn default_diagnostics_error_reporting_debug() -> bool {
    false
}
fn default_language() -> String {
    "vi".to_string()
}
fn default_default_terminal() -> String {
    "system".to_string()
}
fn default_theme() -> String {
    "light".to_string()
}
fn default_theme_color() -> String {
    "default".to_string()
}

/// Normalize theme color pack id.
pub fn normalize_theme_color(raw: &str) -> String {
    let v = raw.trim().to_ascii_lowercase().replace('_', "-");
    match v.as_str() {
        "nord" | "tokyo-night" | "tokyonight" => {
            if v == "tokyonight" {
                "tokyo-night".to_string()
            } else {
                v
            }
        }
        "catppuccin" | "gruvbox" | "everforest" | "oled" | "ayu" | "one-dark" | "onedark" => {
            if v == "onedark" {
                "one-dark".to_string()
            } else {
                v
            }
        }
        "default" | "" => "default".to_string(),
        _ => "default".to_string(),
    }
}
fn default_reduced_motion_enabled() -> bool {
    false
}
fn default_ui_scale() -> f64 {
    1.0
}
fn default_auto_refresh() -> i32 {
    10
} // 10 minutes
fn default_codex_auto_refresh() -> i32 {
    10
} // 10 minutes
fn default_codex_auto_refresh_plan_types() -> Vec<String> {
    ["free", "go", "plus", "pro", "team", "business", "enterprise", "edu_k12", "unknown"]
        .into_iter().map(str::to_string).collect()
}
fn default_codex_sync_wsl() -> bool {
    false
}
fn default_codex_app_ui_injection_enabled() -> bool {
    true
}

fn default_codex_app_enhancements_enabled() -> bool {
    true
}

fn default_codex_app_native_predictions_enabled() -> bool {
    true
}

fn default_codex_wsl_config_dir() -> String {
    String::new()
}
fn default_claude_auto_refresh() -> i32 {
    10
}
fn default_close_behavior() -> CloseWindowBehavior {
    CloseWindowBehavior::Ask
}
fn default_show_tray_icon() -> bool {
    true
}

fn default_startup_minimized() -> bool {
    false
}
fn default_startup_minimized_default_off_migrated() -> bool {
    true
}
fn default_remember_main_window_state() -> bool {
    false
}
fn default_startup_page() -> String {
    "last".to_string()
}

/// Unknown values fall back to `last`.
pub fn normalize_startup_page(value: &str) -> String {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized == "last" {
        return "last".to_string();
    }
    const ALLOWED: &[&str] = &[
        "dashboard",
        "agent-hub",
        "ai-browser",
        "overview",
        "antigravity",
        "antigravity-ide",
        "codex",
        "claude",
        "claude-cli",
        "codex-api-service",
        "instances",
        "settings",
    ];
    if ALLOWED.contains(&normalized.as_str()) {
        normalized
    } else {
        "last".to_string()
    }
}
fn default_app_auto_launch_enabled() -> bool {
    false
}
fn default_token_keeper_enabled() -> bool {
    true
}
fn default_auto_import_from_local_enabled() -> bool {
    false
}
pub fn default_auto_backup_enabled() -> bool {
    true
}
pub fn default_auto_backup_include_accounts() -> bool {
    true
}
pub fn default_auto_backup_include_config() -> bool {
    true
}
pub fn default_auto_backup_retention_days() -> i32 {
    15
}
fn default_auto_backup_retention_days_migrated() -> bool {
    true
}
pub fn sanitize_auto_backup_retention_days(raw: i32) -> i32 {
    raw.clamp(1, 365)
}
pub fn normalize_auto_backup_selection(
    include_accounts: bool,
    include_config: bool,
) -> (bool, bool) {
    if !include_accounts && !include_config {
        (
            default_auto_backup_include_accounts(),
            default_auto_backup_include_config(),
        )
    } else {
        (include_accounts, include_config)
    }
}
fn default_antigravity_app_path() -> String {
    String::new()
}
fn default_codex_app_path() -> String {
    String::new()
}
fn default_claude_app_path() -> String {
    String::new()
}
fn default_claude_app_scan_roots() -> String {
    String::new()
}
fn default_codex_specified_app_path() -> String {
    String::new()
}
fn default_codex_launch_on_switch() -> bool {
    true
}
fn default_codex_auto_restore_takeover_on_launch() -> bool {
    true
}
fn default_antigravity_launch_on_switch() -> bool {
    true
}

fn default_antigravity_desktop_quota_capsule_enabled() -> bool {
    true
}
fn default_codex_restart_specified_app_on_switch() -> bool {
    false
}
fn default_codex_local_access_entry_visible() -> bool {
    true
}
fn default_codex_hide_relay_quota() -> bool {
    false
}
fn default_top_right_ad_visible() -> bool {
    true
}
fn default_antigravity_dual_switch_no_restart_enabled() -> bool {
    false
}
fn default_auto_switch_enabled() -> bool {
    false
}
fn default_auto_switch_threshold() -> i32 {
    5
}
fn default_auto_switch_credits_enabled() -> bool {
    false
}
fn default_auto_switch_credits_threshold() -> i32 {
    5
}
fn default_auto_switch_window_thresholds_enabled() -> bool {
    false
}
fn default_auto_switch_window_threshold() -> i32 {
    5
}
fn default_auto_switch_scope_mode() -> String {
    "any_group".to_string()
}
fn default_auto_switch_selected_group_ids() -> Vec<String> {
    Vec::new()
}
fn default_auto_switch_account_scope_mode() -> String {
    "all_accounts".to_string()
}
fn default_auto_switch_selected_account_ids() -> Vec<String> {
    Vec::new()
}
fn default_codex_auto_switch_enabled() -> bool {
    false
}
fn default_codex_auto_switch_primary_threshold() -> i32 {
    20
}
fn default_codex_auto_switch_secondary_threshold() -> i32 {
    20
}
fn default_codex_auto_switch_account_scope_mode() -> String {
    "all_accounts".to_string()
}
fn default_codex_auto_switch_selected_account_ids() -> Vec<String> {
    Vec::new()
}
fn default_quota_alert_enabled() -> bool {
    false
}
fn default_quota_alert_threshold() -> i32 {
    20
}
fn default_codex_quota_alert_enabled() -> bool {
    false
}
fn default_codex_quota_alert_threshold() -> i32 {
    20
}
fn default_codex_quota_alert_primary_threshold() -> i32 {
    20
}
fn default_codex_quota_alert_secondary_threshold() -> i32 {
    20
}
fn default_claude_quota_display_remaining() -> bool {
    true
}
fn default_claude_quota_left_migrated() -> bool {
    true
}
fn default_claude_quota_alert_enabled() -> bool {
    false
}
fn default_claude_quota_alert_threshold() -> i32 {
    20
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            ws_enabled: true,
            ws_port: DEFAULT_WS_PORT,
            global_proxy_enabled: default_global_proxy_enabled(),
            global_proxy_url: default_global_proxy_url(),
            global_proxy_no_proxy: default_global_proxy_no_proxy(),
            codex_proxy_direct_hosts: Vec::new(),
            diagnostics_error_reporting_enabled: default_diagnostics_error_reporting_enabled(),
            diagnostics_error_reporting_debug: default_diagnostics_error_reporting_debug(),
            language: default_language(),
            default_terminal: default_default_terminal(),
            theme: default_theme(),
            theme_color: default_theme_color(),
            reduced_motion_enabled: default_reduced_motion_enabled(),
            ui_scale: default_ui_scale(),
            auto_refresh_minutes: default_auto_refresh(),
            codex_auto_refresh_minutes: default_codex_auto_refresh(),
            codex_auto_refresh_plan_types: default_codex_auto_refresh_plan_types(),
            codex_sync_wsl: default_codex_sync_wsl(),
            codex_app_ui_injection_enabled: default_codex_app_ui_injection_enabled(),
            codex_app_api_quota_compat_enabled: default_codex_app_enhancements_enabled(),
            codex_app_native_predictions_enabled: default_codex_app_native_predictions_enabled(),
            codex_app_native_predictions_default_on_migrated: true,
            codex_wsl_config_dir: default_codex_wsl_config_dir(),
            claude_auto_refresh_minutes: default_claude_auto_refresh(),
            close_behavior: default_close_behavior(),
            show_tray_icon: default_show_tray_icon(),
            startup_minimized: default_startup_minimized(),
            startup_minimized_default_off_migrated:
                default_startup_minimized_default_off_migrated(),
            remember_main_window_state: default_remember_main_window_state(),
            startup_page: default_startup_page(),
            app_auto_launch_enabled: default_app_auto_launch_enabled(),
            token_keeper_enabled: default_token_keeper_enabled(),
            auto_import_from_local_enabled: default_auto_import_from_local_enabled(),
            auto_backup_enabled: default_auto_backup_enabled(),
            auto_backup_include_accounts: default_auto_backup_include_accounts(),
            auto_backup_include_config: default_auto_backup_include_config(),
            auto_backup_retention_days: default_auto_backup_retention_days(),
            auto_backup_retention_days_migrated: default_auto_backup_retention_days_migrated(),
            auto_backup_last_backup_at: None,
            backup_directory: String::new(),
            antigravity_app_path: default_antigravity_app_path(),
            antigravity_legacy_app_path: String::new(),
            codex_app_path: default_codex_app_path(),
            codex_oauth_app_version: String::new(),
            claude_app_path: default_claude_app_path(),
            claude_cli_path: String::new(),
            antigravity_cli_path: String::new(),
            claude_app_scan_roots: default_claude_app_scan_roots(),
            codex_specified_app_path: default_codex_specified_app_path(),
            codex_launch_on_switch: default_codex_launch_on_switch(),
            codex_automatic_session_repair: CodexAutomaticSessionRepair::default(),
            codex_auto_restore_takeover_on_launch:
                default_codex_auto_restore_takeover_on_launch(),
            antigravity_launch_on_switch: default_antigravity_launch_on_switch(),
            antigravity_desktop_layout: AntigravityDesktopLayout::default(),
            antigravity_desktop_permission: AntigravityDesktopPermission::default(),
            antigravity_desktop_quota_capsule_enabled:
                default_antigravity_desktop_quota_capsule_enabled(),
            codex_restart_specified_app_on_switch: default_codex_restart_specified_app_on_switch(),
            codex_local_access_entry_visible: default_codex_local_access_entry_visible(),
            codex_hide_relay_quota: default_codex_hide_relay_quota(),
            top_right_ad_visible: default_top_right_ad_visible(),
            antigravity_dual_switch_no_restart_enabled:
                default_antigravity_dual_switch_no_restart_enabled(),
            auto_switch_enabled: default_auto_switch_enabled(),
            auto_switch_threshold: default_auto_switch_threshold(),
            auto_switch_credits_enabled: default_auto_switch_credits_enabled(),
            auto_switch_credits_threshold: default_auto_switch_credits_threshold(),
            auto_switch_window_thresholds_enabled: default_auto_switch_window_thresholds_enabled(),
            auto_switch_five_hour_threshold: default_auto_switch_window_threshold(),
            auto_switch_weekly_threshold: default_auto_switch_window_threshold(),
            auto_switch_scope_mode: default_auto_switch_scope_mode(),
            auto_switch_selected_group_ids: default_auto_switch_selected_group_ids(),
            auto_switch_account_scope_mode: default_auto_switch_account_scope_mode(),
            auto_switch_selected_account_ids: default_auto_switch_selected_account_ids(),
            codex_auto_switch_enabled: default_codex_auto_switch_enabled(),
            codex_auto_switch_primary_threshold: default_codex_auto_switch_primary_threshold(),
            codex_auto_switch_secondary_threshold: default_codex_auto_switch_secondary_threshold(),
            codex_auto_switch_account_scope_mode: default_codex_auto_switch_account_scope_mode(),
            codex_auto_switch_selected_account_ids: default_codex_auto_switch_selected_account_ids(
            ),
            quota_alert_enabled: default_quota_alert_enabled(),
            quota_alert_threshold: default_quota_alert_threshold(),
            codex_quota_alert_enabled: default_codex_quota_alert_enabled(),
            codex_quota_alert_threshold: default_codex_quota_alert_threshold(),
            codex_quota_alert_primary_threshold: default_codex_quota_alert_primary_threshold(),
            codex_quota_alert_secondary_threshold: default_codex_quota_alert_secondary_threshold(),
            claude_quota_alert_enabled: default_claude_quota_alert_enabled(),
            claude_quota_display_remaining: default_claude_quota_display_remaining(),
            claude_quota_left_migrated: default_claude_quota_left_migrated(),
            claude_quota_alert_threshold: default_claude_quota_alert_threshold(),
        }
    }
}

struct RuntimeState {
    actual_port: Option<u16>,
    user_config: UserConfig,
}

static RUNTIME_STATE: OnceLock<RwLock<RuntimeState>> = OnceLock::new();
static INHERITED_PROXY_ENV: OnceLock<Vec<(&'static str, Option<String>)>> = OnceLock::new();

fn get_runtime_state() -> &'static RwLock<RuntimeState> {
    RUNTIME_STATE.get_or_init(|| {
        let initial_config = load_user_config().unwrap_or_default();
        // Keep the app's reqwest clients in line with the global proxy setting.
        sync_global_proxy_env(&initial_config);
        RwLock::new(RuntimeState {
            actual_port: None,
            user_config: initial_config,
        })
    })
}

const MANAGED_PROXY_SET_KEYS: [&str; 6] = [
    "http_proxy",
    "https_proxy",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
];

const MANAGED_PROXY_NO_PROXY_KEYS: [&str; 2] = ["no_proxy", "NO_PROXY"];

fn inherited_proxy_env() -> &'static Vec<(&'static str, Option<String>)> {
    INHERITED_PROXY_ENV.get_or_init(|| {
        MANAGED_PROXY_SET_KEYS
            .iter()
            .chain(MANAGED_PROXY_NO_PROXY_KEYS.iter())
            .map(|key| (*key, std::env::var(key).ok()))
            .collect()
    })
}

fn managed_proxy_env_pairs(config: &UserConfig) -> Vec<(&'static str, String)> {
    if !config.global_proxy_enabled {
        return Vec::new();
    }

    let proxy_url = config.global_proxy_url.trim();
    if proxy_url.is_empty() {
        return Vec::new();
    }

    let mut pairs = Vec::with_capacity(8);
    for key in MANAGED_PROXY_SET_KEYS {
        pairs.push((key, proxy_url.to_string()));
    }

    let no_proxy =
        crate::modules::codex_protocol::merge_local_no_proxy(config.global_proxy_no_proxy.trim());
    if !no_proxy.is_empty() {
        for key in MANAGED_PROXY_NO_PROXY_KEYS {
            pairs.push((key, no_proxy.clone()));
        }
    }

    pairs
}

fn clear_managed_proxy_env() {
    for key in MANAGED_PROXY_SET_KEYS {
        std::env::remove_var(key);
    }
    for key in MANAGED_PROXY_NO_PROXY_KEYS {
        std::env::remove_var(key);
    }
}

fn restore_inherited_proxy_env() {
    clear_managed_proxy_env();

    let mut restored_keys = Vec::new();
    for (key, value) in inherited_proxy_env() {
        if let Some(value) = value {
            std::env::set_var(key, value);
            restored_keys.push(*key);
        }
    }

    if restored_keys.is_empty() {
        crate::modules::logger::log_info(
            "[Proxy] Chưa bật proxy chung trong ứng dụng, đã trả lại biến môi trường lúc khởi động (không có biến proxy)",
        );
        return;
    }

    crate::modules::logger::log_info(&format!(
        "[Proxy] Chưa bật proxy chung trong ứng dụng, đã trả lại biến môi trường lúc khởi động keys={}",
        restored_keys.join(",")
    ));
}

pub fn sync_global_proxy_env(config: &UserConfig) {
    // Capture the startup values before either branch clears or replaces them.
    // The first call may already have the application proxy enabled.
    let _ = inherited_proxy_env();
    let pairs = managed_proxy_env_pairs(config);
    if pairs.is_empty() {
        restore_inherited_proxy_env();
        return;
    }

    clear_managed_proxy_env();

    let mut applied_keys = Vec::with_capacity(pairs.len());
    for (key, value) in pairs {
        std::env::set_var(key, value);
        applied_keys.push(key);
    }

    crate::modules::logger::log_info(&format!(
        "[Proxy] Đã đồng bộ biến môi trường proxy chung trong ứng dụng keys={}",
        applied_keys.join(",")
    ));
}

pub fn get_data_dir() -> Result<PathBuf, String> {
    crate::modules::account::get_data_dir()
}

/// Shared folder for other modules.
/// Like get_data_dir but without a Result
pub fn get_shared_dir() -> PathBuf {
    crate::modules::account::resolve_data_dir()
        .unwrap_or_else(|_| crate::modules::data_paths::fallback_data_dir())
}

pub fn get_server_status_path() -> Result<PathBuf, String> {
    let data_dir = get_data_dir()?;
    Ok(data_dir.join(SERVER_STATUS_FILE))
}

pub fn get_user_config_path() -> Result<PathBuf, String> {
    let data_dir = get_data_dir()?;
    Ok(data_dir.join(USER_CONFIG_FILE))
}

fn split_legacy_antigravity_app_path(config: &mut serde_json::Map<String, serde_json::Value>) {
    if config.contains_key("antigravity_legacy_app_path") {
        return;
    }
    let Some(path) = config.get("antigravity_app_path").and_then(|value| value.as_str()) else {
        return;
    };
    let lower = path.trim().trim_matches('"').replace('\\', "/").to_ascii_lowercase();
    let windows_desktop = lower.as_bytes().get(1) == Some(&b':')
        && lower.split('/').any(|part| part == "antigravity")
        && !lower.contains("antigravity ide")
        && !lower.contains("antigravity-ide");
    if windows_desktop {
        let desktop_path = config.remove("antigravity_app_path").unwrap_or_default();
        config.insert("antigravity_legacy_app_path".to_string(), desktop_path);
    }
}

pub fn load_user_config() -> Result<UserConfig, String> {
    let config_path = get_user_config_path()?;

    if !config_path.exists() {
        return Ok(UserConfig::default());
    }

    let content =
        fs::read_to_string(&config_path).map_err(|e| format!("Không đọc được tệp cấu hình: {}", e))?;

    let mut value: serde_json::Value = match serde_json::from_str(&content) {
        Ok(value) => value,
        Err(error) => {
            match crate::modules::atomic_write::quarantine_file(&config_path, "invalid-json") {
                Ok(Some(backup_path)) => crate::modules::logger::log_warn(&format!(
                    "Tệp cấu hình bị hỏng, đã tách riêng và dùng cấu hình mặc định: path={}, backup={}, error={}",
                    config_path.display(),
                    backup_path.display(),
                    error
                )),
                Ok(None) => crate::modules::logger::log_warn(&format!(
                    "Tệp cấu hình bị hỏng và không còn, dùng cấu hình mặc định: path={}, error={}",
                    config_path.display(),
                    error
                )),
                Err(backup_error) => crate::modules::logger::log_warn(&format!(
                    "Tệp cấu hình bị hỏng và không tách riêng được, dùng cấu hình mặc định: path={}, parse_error={}, backup_error={}",
                    config_path.display(),
                    error,
                    backup_error
                )),
            }
            return Ok(UserConfig::default());
        }
    };

    // Old configs without alert fields per platform inherit the former global ones
    if let Some(obj) = value.as_object_mut() {
        split_legacy_antigravity_app_path(obj);

        if !obj.contains_key("claude_auto_refresh_minutes") {
            let inherited_refresh = obj
                .get("codex_auto_refresh_minutes")
                .and_then(|v| v.as_i64())
                .map(|v| v as i32)
                .unwrap_or_else(default_claude_auto_refresh);
            obj.insert(
                "claude_auto_refresh_minutes".to_string(),
                json!(inherited_refresh),
            );
        }

        if !obj.contains_key("codex_sync_wsl") {
            obj.insert(
                "codex_sync_wsl".to_string(),
                json!(default_codex_sync_wsl()),
            );
        }

        if !obj.contains_key("codex_wsl_config_dir") {
            obj.insert(
                "codex_wsl_config_dir".to_string(),
                json!(default_codex_wsl_config_dir()),
            );
        }

        if !obj.contains_key("startup_minimized") {
            obj.insert(
                "startup_minimized".to_string(),
                json!(default_startup_minimized()),
            );
        }
        if !obj.contains_key("startup_minimized_default_off_migrated") {
            // Old configs without this mark have not been migrated, so turn the option off once.
            obj.insert(
                "startup_minimized_default_off_migrated".to_string(),
                json!(false),
            );
        }

        if !obj.contains_key("remember_main_window_state") {
            obj.insert(
                "remember_main_window_state".to_string(),
                json!(default_remember_main_window_state()),
            );
        }

        if !obj.contains_key("startup_page") {
            obj.insert("startup_page".to_string(), json!(default_startup_page()));
        } else if let Some(value) = obj.get("startup_page").and_then(|v| v.as_str()) {
            let normalized = normalize_startup_page(value);
            obj.insert("startup_page".to_string(), json!(normalized));
        }

        if !obj.contains_key("app_auto_launch_enabled") {
            obj.insert(
                "app_auto_launch_enabled".to_string(),
                json!(default_app_auto_launch_enabled()),
            );
        }

        if !obj.contains_key("codex_local_access_entry_visible") {
            obj.insert(
                "codex_local_access_entry_visible".to_string(),
                json!(default_codex_local_access_entry_visible()),
            );
        }

        if !obj.contains_key("codex_hide_relay_quota") {
            obj.insert(
                "codex_hide_relay_quota".to_string(),
                json!(default_codex_hide_relay_quota()),
            );
        }

        if !obj.contains_key("top_right_ad_visible") {
            obj.insert(
                "top_right_ad_visible".to_string(),
                json!(default_top_right_ad_visible()),
            );
        }

        if !obj.contains_key("token_keeper_enabled") {
            obj.insert(
                "token_keeper_enabled".to_string(),
                json!(default_token_keeper_enabled()),
            );
        }
        if !obj.contains_key("auto_import_from_local_enabled") {
            obj.insert(
                "auto_import_from_local_enabled".to_string(),
                json!(default_auto_import_from_local_enabled()),
            );
        }

        if !obj.contains_key("auto_backup_enabled") {
            obj.insert(
                "auto_backup_enabled".to_string(),
                json!(default_auto_backup_enabled()),
            );
        }
        if !obj.contains_key("auto_backup_include_accounts") {
            obj.insert(
                "auto_backup_include_accounts".to_string(),
                json!(default_auto_backup_include_accounts()),
            );
        }
        if !obj.contains_key("auto_backup_include_config") {
            obj.insert(
                "auto_backup_include_config".to_string(),
                json!(default_auto_backup_include_config()),
            );
        }
        if !obj.contains_key("auto_backup_retention_days") {
            obj.insert(
                "auto_backup_retention_days".to_string(),
                json!(default_auto_backup_retention_days()),
            );
        }
        if !obj.contains_key("auto_backup_retention_days_migrated") {
            // Old configs without this mark have not been migrated, so raise 3 to 15 once.
            obj.insert(
                "auto_backup_retention_days_migrated".to_string(),
                json!(false),
            );
        }
        if !obj.contains_key("auto_backup_last_backup_at") {
            obj.insert(
                "auto_backup_last_backup_at".to_string(),
                serde_json::Value::Null,
            );
        }

        if !obj.contains_key("default_terminal") {
            obj.insert(
                "default_terminal".to_string(),
                json!(default_default_terminal()),
            );
        }
        if !obj.contains_key("reduced_motion_enabled") {
            obj.insert(
                "reduced_motion_enabled".to_string(),
                json!(default_reduced_motion_enabled()),
            );
        }
        if !obj.contains_key("global_proxy_enabled") {
            obj.insert(
                "global_proxy_enabled".to_string(),
                json!(default_global_proxy_enabled()),
            );
        }
        if !obj.contains_key("global_proxy_url") {
            obj.insert(
                "global_proxy_url".to_string(),
                json!(default_global_proxy_url()),
            );
        }
        if !obj.contains_key("global_proxy_no_proxy") {
            obj.insert(
                "global_proxy_no_proxy".to_string(),
                json!(default_global_proxy_no_proxy()),
            );
        }
        if !obj.contains_key("diagnostics_error_reporting_enabled") {
            obj.insert(
                "diagnostics_error_reporting_enabled".to_string(),
                json!(default_diagnostics_error_reporting_enabled()),
            );
        }
        if !obj.contains_key("diagnostics_error_reporting_debug") {
            obj.insert(
                "diagnostics_error_reporting_debug".to_string(),
                json!(default_diagnostics_error_reporting_debug()),
            );
        }

        let legacy_enabled = obj
            .get("quota_alert_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(default_quota_alert_enabled);
        let legacy_threshold = obj
            .get("quota_alert_threshold")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or_else(default_quota_alert_threshold);
        let legacy_auto_switch_enabled = obj
            .get("codex_auto_switch_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or_else(default_codex_auto_switch_enabled);
        let legacy_auto_switch_threshold = obj
            .get("codex_auto_switch_primary_threshold")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or_else(default_codex_auto_switch_primary_threshold);

        if !obj.contains_key("codex_quota_alert_enabled") {
            obj.insert(
                "codex_quota_alert_enabled".to_string(),
                json!(legacy_enabled),
            );
        }
        if !obj.contains_key("codex_quota_alert_threshold") {
            obj.insert(
                "codex_quota_alert_threshold".to_string(),
                json!(legacy_threshold),
            );
        }
        if !obj.contains_key("codex_auto_switch_enabled") {
            obj.insert(
                "codex_auto_switch_enabled".to_string(),
                json!(legacy_auto_switch_enabled),
            );
        }
        if !obj.contains_key("codex_auto_switch_primary_threshold") {
            obj.insert(
                "codex_auto_switch_primary_threshold".to_string(),
                json!(legacy_auto_switch_threshold),
            );
        }
        if !obj.contains_key("codex_auto_switch_secondary_threshold") {
            obj.insert(
                "codex_auto_switch_secondary_threshold".to_string(),
                json!(legacy_auto_switch_threshold),
            );
        }
        if !obj.contains_key("auto_switch_scope_mode") {
            obj.insert(
                "auto_switch_scope_mode".to_string(),
                json!(default_auto_switch_scope_mode()),
            );
        }
        if !obj.contains_key("auto_switch_credits_enabled") {
            obj.insert(
                "auto_switch_credits_enabled".to_string(),
                json!(default_auto_switch_credits_enabled()),
            );
        }
        if !obj.contains_key("auto_switch_credits_threshold") {
            obj.insert(
                "auto_switch_credits_threshold".to_string(),
                json!(default_auto_switch_credits_threshold()),
            );
        }
        if !obj.contains_key("auto_switch_selected_group_ids") {
            obj.insert(
                "auto_switch_selected_group_ids".to_string(),
                json!(default_auto_switch_selected_group_ids()),
            );
        }
        if !obj.contains_key("auto_switch_account_scope_mode") {
            obj.insert(
                "auto_switch_account_scope_mode".to_string(),
                json!(default_auto_switch_account_scope_mode()),
            );
        }
        if !obj.contains_key("auto_switch_selected_account_ids") {
            obj.insert(
                "auto_switch_selected_account_ids".to_string(),
                json!(default_auto_switch_selected_account_ids()),
            );
        }
        if !obj.contains_key("codex_auto_switch_account_scope_mode") {
            obj.insert(
                "codex_auto_switch_account_scope_mode".to_string(),
                json!(default_codex_auto_switch_account_scope_mode()),
            );
        }
        if !obj.contains_key("codex_auto_switch_selected_account_ids") {
            obj.insert(
                "codex_auto_switch_selected_account_ids".to_string(),
                json!(default_codex_auto_switch_selected_account_ids()),
            );
        }
        let codex_legacy_threshold = obj
            .get("codex_quota_alert_threshold")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(legacy_threshold);
        if !obj.contains_key("codex_quota_alert_primary_threshold") {
            obj.insert(
                "codex_quota_alert_primary_threshold".to_string(),
                json!(codex_legacy_threshold),
            );
        }
        if !obj.contains_key("codex_quota_alert_secondary_threshold") {
            obj.insert(
                "codex_quota_alert_secondary_threshold".to_string(),
                json!(codex_legacy_threshold),
            );
        }
        if !obj.contains_key("claude_quota_alert_enabled") {
            obj.insert(
                "claude_quota_alert_enabled".to_string(),
                json!(legacy_enabled),
            );
        }
        if !obj.contains_key("claude_quota_alert_threshold") {
            obj.insert(
                "claude_quota_alert_threshold".to_string(),
                json!(legacy_threshold),
            );
        }
        if !obj.contains_key("claude_quota_display_remaining") {
            obj.insert(
                "claude_quota_display_remaining".to_string(),
                json!(default_claude_quota_display_remaining()),
            );
        }
        if !obj.contains_key("claude_quota_left_migrated") {
            obj.insert("claude_quota_left_migrated".to_string(), json!(false));
        }
    }

    let mut config: UserConfig = match serde_json::from_value(value) {
        Ok(config) => config,
        Err(error) => {
            match crate::modules::atomic_write::quarantine_file(&config_path, "invalid-shape") {
                Ok(Some(backup_path)) => crate::modules::logger::log_warn(&format!(
                    "Cấu trúc tệp cấu hình không hợp lệ, đã tách riêng và dùng cấu hình mặc định: path={}, backup={}, error={}",
                    config_path.display(),
                    backup_path.display(),
                    error
                )),
                Ok(None) => crate::modules::logger::log_warn(&format!(
                    "Cấu trúc tệp cấu hình không hợp lệ và tệp không còn, dùng cấu hình mặc định: path={}, error={}",
                    config_path.display(),
                    error
                )),
                Err(backup_error) => crate::modules::logger::log_warn(&format!(
                    "Cấu trúc tệp cấu hình không hợp lệ và không tách riêng được, dùng cấu hình mặc định: path={}, parse_error={}, backup_error={}",
                    config_path.display(),
                    error,
                    backup_error
                )),
            }
            return Ok(UserConfig::default());
        }
    };
    if !config.codex_app_native_predictions_default_on_migrated {
        config.codex_app_native_predictions_enabled = default_codex_app_native_predictions_enabled();
    }
    let (include_accounts, include_config) = normalize_auto_backup_selection(
        config.auto_backup_include_accounts,
        config.auto_backup_include_config,
    );
    config.auto_backup_include_accounts = include_accounts;
    config.auto_backup_include_config = include_config;
    if !config.auto_backup_retention_days_migrated {
        if config.auto_backup_retention_days == 3 {
            // The former default of 3 days becomes 15.
            config.auto_backup_retention_days = 15;
        }
        config.auto_backup_retention_days_migrated = true;
    }
    let startup_minimized_migrated = apply_startup_minimized_default_off_migration(&mut config);
    let claude_quota_migrated = apply_claude_quota_left_migration(&mut config);
    config.auto_backup_retention_days =
        sanitize_auto_backup_retention_days(config.auto_backup_retention_days);
    config.auto_backup_last_backup_at = config.auto_backup_last_backup_at.and_then(|value| {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });

    if startup_minimized_migrated || claude_quota_migrated {
        if let Err(error) = persist_user_config(&config) {
            crate::modules::logger::log_warn(&format!(
                "Không lưu được cài đặt mặc định mới, lần chạy này vẫn áp dụng, lần mở sau sẽ thử lại: {}",
                error
            ));
        }
    }

    Ok(config)
}

fn apply_startup_minimized_default_off_migration(config: &mut UserConfig) -> bool {
    if config.startup_minimized_default_off_migrated {
        return false;
    }
    config.startup_minimized = false;
    config.startup_minimized_default_off_migrated = true;
    true
}

/// Every account now shows what is left. The former default for Claude was the used percent,
/// so an old config is switched once; a later choice in the settings stays.
fn apply_claude_quota_left_migration(config: &mut UserConfig) -> bool {
    if config.claude_quota_left_migrated {
        return false;
    }
    config.claude_quota_display_remaining = true;
    config.claude_quota_left_migrated = true;
    true
}

fn persist_user_config(config: &UserConfig) -> Result<(), String> {
    let config_path = get_user_config_path()?;
    let data_dir = get_data_dir()?;

    if !data_dir.exists() {
        fs::create_dir_all(&data_dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {}", e))?;
    }

    let json =
        serde_json::to_string_pretty(config).map_err(|e| format!("Không chuyển được cấu hình sang JSON: {}", e))?;

    crate::modules::atomic_write::write_string_atomic(&config_path, &json)
        .map_err(|e| format!("Không ghi được tệp cấu hình: {}", e))?;

    Ok(())
}

fn acquire_config_file_lock(path: &Path) -> Result<fs::File, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("Không tạo được thư mục cấu hình: {}", error))?;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(path)
        .map_err(|error| format!("Không mở được tệp khoá cấu hình: {}", error))?;
    let started = std::time::Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if started.elapsed() < std::time::Duration::from_secs(5) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(std::fs::TryLockError::WouldBlock) => return Err("common.configSaveTimeout".into()),
            Err(error) => return Err(format!("Không khoá được tệp cấu hình: {}", error)),
        }
    }
    Ok(file)
}

fn load_latest_user_config_with_lock(
    _cached: &UserConfig,
) -> Result<(UserConfig, fs::File), String> {
    let lock_path = get_data_dir()?.join(USER_CONFIG_LOCK_FILE);
    let guard = acquire_config_file_lock(&lock_path)?;
    let latest = load_user_config()?;
    Ok((latest, guard))
}

fn patch_runtime_state<F, L, G, P, C>(
    state: &RwLock<RuntimeState>,
    load_latest: L,
    persist: P,
    commit: C,
    patch: F,
) -> Result<UserConfig, String>
where
    F: FnOnce(&mut UserConfig) -> Result<(), String>,
    L: FnOnce(&UserConfig) -> Result<(UserConfig, G), String>,
    P: FnOnce(&UserConfig) -> Result<(), String>,
    C: FnOnce(&UserConfig),
{
    // Serialize writers independently of the cache lock. Disk/file-lock waits
    // must never block account/startup readers of the last committed config.
    static TRANSACTION_LOCK: Mutex<()> = Mutex::new(());
    let started = std::time::Instant::now();
    let _transaction = loop {
        match TRANSACTION_LOCK.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::WouldBlock) if started.elapsed() < std::time::Duration::from_secs(5) => std::thread::sleep(std::time::Duration::from_millis(10)),
            Err(std::sync::TryLockError::WouldBlock) => return Err("common.configSaveTimeout".into()),
            Err(_) => return Err("Khoá giao dịch cấu hình người dùng bị hỏng".into()),
        }
    };
    let cached = state
        .read()
        .map_err(|_| "Khoá trạng thái cấu hình người dùng bị hỏng".to_string())?;
    let cached_config = cached.user_config.clone();
    drop(cached);
    let (mut next_config, _file_lock_guard) = load_latest(&cached_config)?;
    patch(&mut next_config)?;
    next_config.codex_app_native_predictions_default_on_migrated = true;

    // Keep the writer transaction and cross-process file lock through commit,
    // while only holding the cache write lock for the in-memory assignment.
    persist(&next_config)?;
    state.write().map_err(|_| "Khoá trạng thái cấu hình người dùng bị hỏng".to_string())?.user_config = next_config.clone();
    commit(&next_config);

    Ok(next_config)
}

fn finish_user_config_update(config: &UserConfig) {
    sync_global_proxy_env(config);

    crate::modules::logger::log_info(&format!(
        "[Config] Đã lưu cấu hình người dùng: ws_enabled={}, ws_port={}",
        config.ws_enabled, config.ws_port
    ));
}

/// Changes the current config atomically and saves it.
///
/// The patch runs inside the write transaction and the disk write does not hold the read lock. Change only your own
/// fields, so an old snapshot cannot overwrite other changes.
pub fn patch_user_config<F>(patch: F) -> Result<UserConfig, String>
where
    F: FnOnce(&mut UserConfig) -> Result<(), String>,
{
    patch_runtime_state(
        get_runtime_state(),
        load_latest_user_config_with_lock,
        persist_user_config,
        finish_user_config_update,
        patch,
    )
}

pub(crate) fn persist_codex_native_predictions_default() {
    if get_user_config().codex_app_native_predictions_default_on_migrated {
        return;
    }
    // Reuse the settings transaction so a concurrent user change is preserved.
    if let Err(error) = patch_user_config(|_| Ok(())) {
        crate::modules::logger::log_warn(&format!(
            "[Config] Không lưu được mặc định của dự đoán bước tiếp theo Codex, lần mở sau sẽ thử lại: {error}"
        ));
    }
}

pub fn get_user_config() -> UserConfig {
    get_runtime_state()
        .read()
        .map(|state| state.user_config.clone())
        .unwrap_or_default()
}

pub(crate) fn get_codex_proxy_direct_hosts() -> Vec<String> {
    get_runtime_state()
        .read()
        .map(|state| state.user_config.codex_proxy_direct_hosts.clone())
        .unwrap_or_default()
}

pub fn get_preferred_port() -> u16 {
    get_user_config().ws_port
}

pub fn get_actual_port() -> Option<u16> {
    get_runtime_state()
        .read()
        .ok()
        .and_then(|state| state.actual_port)
}

pub fn save_server_status(status: &ServerStatus) -> Result<(), String> {
    let status_path = get_server_status_path()?;
    let data_dir = get_data_dir()?;

    if !data_dir.exists() {
        fs::create_dir_all(&data_dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {}", e))?;
    }

    let json =
        serde_json::to_string_pretty(status).map_err(|e| format!("Không chuyển được trạng thái sang JSON: {}", e))?;

    crate::modules::atomic_write::write_secret_string_atomic(&status_path, &json)
        .map_err(|e| format!("Không ghi được tệp trạng thái: {}", e))?;

    crate::modules::logger::log_info(&format!(
        "[Config] Đã lưu trạng thái dịch vụ: ws_port={}, pid={}",
        status.ws_port, status.pid
    ));

    Ok(())
}

/// Called once the WebSocket is up
pub fn init_server_status(actual_port: u16, auth_token: String) -> Result<(), String> {
    if let Ok(mut state) = get_runtime_state().write() {
        state.actual_port = Some(actual_port);
    }

    let status = ServerStatus {
        ws_port: actual_port,
        version: env!("CARGO_PKG_VERSION").to_string(),
        pid: std::process::id(),
        started_at: chrono::Utc::now().timestamp(),
        auth_token,
    };

    save_server_status(&status)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn config_unknown_enum_values_fall_back_without_losing_other_preferences() {
        let fields = [
            "close_behavior",
            "antigravity_desktop_layout",
            "antigravity_desktop_permission",
            "codex_automatic_session_repair",
        ];
        let defaults = serde_json::to_value(UserConfig::default()).unwrap();
        let mut persisted = serde_json::json!({"language": "fr"});
        for field in fields {
            persisted[field] = serde_json::json!("future_variant");
        }
        let config: UserConfig = serde_json::from_value(persisted.clone()).unwrap();
        let saved = serde_json::to_value(config).unwrap();
        assert_eq!(saved["language"], "fr");
        for field in fields {
            assert_eq!(saved[field], defaults[field], "{field}");
        }

        persisted["close_behavior"] = serde_json::json!("quit");
        let known: UserConfig = serde_json::from_value(persisted).unwrap();
        assert_eq!(known.close_behavior, super::CloseWindowBehavior::Quit);
    }

    #[test]
    fn antigravity_desktop_path_migrates_once_without_overwriting_an_explicit_setting() {
        use serde_json::json;

        for path in [
            r"C:\Users\fixture\AppData\Local\Programs\Antigravity\Antigravity.exe",
            r"D:\Apps\Antigravity\Antigravity.exe",
        ] {
            let mut old = json!({"antigravity_app_path": path});
            super::split_legacy_antigravity_app_path(old.as_object_mut().unwrap());
            let config: UserConfig = serde_json::from_value(old).unwrap();
            assert_eq!(config.antigravity_legacy_app_path, path);
            assert!(config.antigravity_app_path.is_empty());
        }
        for mut config in [
            json!({"antigravity_app_path": r"C:\Programs\Antigravity IDE\Antigravity IDE.exe"}),
            json!({"antigravity_app_path": r"C:\Programs\Antigravity\Antigravity.exe", "antigravity_legacy_app_path": ""}),
        ] {
            let expected = config.clone();
            super::split_legacy_antigravity_app_path(config.as_object_mut().unwrap());
            assert_eq!(config, expected);
        }
    }

    #[test]
    fn codex_refresh_scope_legacy_defaults_and_explicit_empty_round_trip() {
        let defaults = UserConfig::default();
        let expected = vec!["free", "go", "plus", "pro", "team", "business", "enterprise", "edu_k12", "unknown"];
        assert_eq!(defaults.codex_auto_refresh_plan_types, expected);
        let mut legacy = serde_json::to_value(defaults).unwrap();
        legacy.as_object_mut().unwrap().remove("codex_auto_refresh_plan_types");
        let mut restored: UserConfig = serde_json::from_value(legacy).unwrap();
        assert_eq!(restored.codex_auto_refresh_plan_types, expected);
        restored.codex_auto_refresh_plan_types.clear();
        let empty: UserConfig = serde_json::from_value(serde_json::to_value(restored).unwrap()).unwrap();
        assert!(empty.codex_auto_refresh_plan_types.is_empty());
    }

    include!("config_tests_nonblocking.rs");
    include!("config_tests_proxy_env.rs");
    #[test]
    fn startup_client_preferences_preserve_app_ide_and_legacy_overview() {
        for value in ["antigravity", "antigravity-ide", "overview", "ai-browser", "last"] {
            assert_eq!(super::normalize_startup_page(value), value);
        }
        assert_eq!(
            super::normalize_startup_page(" Antigravity "),
            "antigravity"
        );
        assert_eq!(super::normalize_startup_page("unknown"), "last");
    }

    #[test]
    fn normalize_theme_color_maps_aliases() {
        assert_eq!(super::normalize_theme_color("TokyoNight"), "tokyo-night");
        assert_eq!(super::normalize_theme_color("onedark"), "one-dark");
        assert_eq!(super::normalize_theme_color("nope"), "default");
        assert_eq!(super::normalize_theme_color(" OLED "), "oled");
    }
    use super::{acquire_config_file_lock, patch_runtime_state, RuntimeState, UserConfig};
    use std::fs;
    use std::path::Path;
    use std::sync::{Arc, Barrier, RwLock};
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(prefix: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be after unix epoch")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("{}_{}_{}", prefix, std::process::id(), unique));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn make_runtime_state() -> RwLock<RuntimeState> {
        RwLock::new(RuntimeState {
            actual_port: None,
            user_config: UserConfig::default(),
        })
    }

    fn persist_test_config(path: &Path, config: &UserConfig) -> Result<(), String> {
        let content = serde_json::to_string_pretty(config).map_err(|error| error.to_string())?;
        crate::modules::atomic_write::write_string_atomic(path, &content)
    }

    fn load_test_config(path: &Path) -> UserConfig {
        let content = fs::read_to_string(path).expect("read persisted config");
        serde_json::from_str(&content).expect("parse persisted config")
    }

    fn load_test_config_with_lock(
        config_path: &Path,
        lock_path: &Path,
        cached: &UserConfig,
    ) -> Result<(UserConfig, fs::File), String> {
        let guard = acquire_config_file_lock(lock_path)?;
        let latest = if config_path.exists() {
            load_test_config(config_path)
        } else {
            cached.clone()
        };
        Ok((latest, guard))
    }

    #[test]
    fn retired_codex_client_policy_is_ignored_when_loading_old_config() {
        for enabled in [false, true] {
            let cfg: UserConfig = serde_json::from_value(serde_json::json!({
                "theme": "dark",
                "codex_cli_only_allow_app_server_clients": enabled,
            }))
            .expect("old config remains readable");
            let encoded = serde_json::to_value(&cfg).expect("serialize config");
            assert_eq!(cfg.theme, "dark");
            assert!(encoded.get("codex_cli_only_allow_app_server_clients").is_none());
        }
    }

    #[test]
    fn settings_of_removed_platforms_are_ignored_when_loading_old_config() {
        let cfg: UserConfig = serde_json::from_value(serde_json::json!({
            "theme": "dark",
            "ghcp_auto_refresh_minutes": 5,
            "windsurf_app_path": "C:/fixture/windsurf.exe",
            "kiro_quota_alert_enabled": true,
            "minimax_code_region": "cn",
            "trae_solo_quota_alert_threshold": 20,
            "grok_cli_path": "C:/fixture/grok.exe",
            "grok_sync_official_auth_on_switch": true,
        }))
        .expect("old config remains readable");
        assert_eq!(cfg.theme, "dark");
        let encoded = serde_json::to_string(&cfg).expect("serialize config");
        for removed in ["ghcp", "windsurf", "kiro", "minimax", "trae", "grok"] {
            assert!(!encoded.contains(removed), "{removed} is still saved");
        }
    }

    #[test]
    fn startup_minimized_defaults_to_disabled() {
        let default_cfg = UserConfig::default();
        assert!(!default_cfg.startup_minimized);
        assert!(default_cfg.startup_minimized_default_off_migrated);

        let missing_field_cfg: UserConfig =
            serde_json::from_value(serde_json::json!({})).expect("a config with missing fields must still load");
        assert!(!missing_field_cfg.startup_minimized);
        assert!(missing_field_cfg.startup_minimized_default_off_migrated);
    }

    #[test]
    fn startup_minimized_legacy_enabled_is_turned_off_once() {
        let mut legacy_cfg: UserConfig = serde_json::from_value(serde_json::json!({
            "startup_minimized": true,
            "startup_minimized_default_off_migrated": false,
        }))
        .expect("an old config must still load");

        assert!(super::apply_startup_minimized_default_off_migration(
            &mut legacy_cfg
        ));
        assert!(!legacy_cfg.startup_minimized);
        assert!(legacy_cfg.startup_minimized_default_off_migrated);

        legacy_cfg.startup_minimized = true;
        assert!(!super::apply_startup_minimized_default_off_migration(
            &mut legacy_cfg
        ));
        assert!(legacy_cfg.startup_minimized);
        assert!(legacy_cfg.startup_minimized_default_off_migrated);
    }

    #[test]
    fn claude_quota_shows_what_is_left_and_old_configs_switch_once() {
        assert!(UserConfig::default().claude_quota_display_remaining);
        let mut old: UserConfig = serde_json::from_value(serde_json::json!({
            "claude_quota_display_remaining": false,
            "claude_quota_left_migrated": false,
        }))
        .expect("an old config must still load");
        assert!(super::apply_claude_quota_left_migration(&mut old));
        assert!(old.claude_quota_display_remaining);
        old.claude_quota_display_remaining = false;
        assert!(!super::apply_claude_quota_left_migration(&mut old));
        assert!(!old.claude_quota_display_remaining);
    }

    #[test]
    fn load_user_config_turns_off_legacy_startup_minimized_once() {
        let _lock = crate::modules::test_support::env_lock()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let data_dir = make_temp_dir("config_startup_minimized_migrate");
        std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", &data_dir);

        let config_path = data_dir.join("config.json");
        fs::write(
            &config_path,
            r#"{
  "startup_minimized": true
}
"#,
        )
        .expect("write legacy config");

        let loaded = super::load_user_config().expect("load legacy config");
        assert!(!loaded.startup_minimized);
        assert!(loaded.startup_minimized_default_off_migrated);

        let persisted: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).expect("read persisted config"))
                .expect("parse persisted config");
        assert_eq!(
            persisted.get("startup_minimized").and_then(|value| value.as_bool()),
            Some(false)
        );
        assert_eq!(
            persisted
                .get("startup_minimized_default_off_migrated")
                .and_then(|value| value.as_bool()),
            Some(true)
        );

        let mut persisted_cfg: UserConfig =
            serde_json::from_value(persisted).expect("deserialize persisted config");
        persisted_cfg.startup_minimized = true;
        persist_test_config(&config_path, &persisted_cfg).expect("rewrite user-enabled config");

        let reloaded = super::load_user_config().expect("reload user-enabled config");
        assert!(reloaded.startup_minimized);
        assert!(reloaded.startup_minimized_default_off_migrated);

        std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR");
        fs::remove_dir_all(data_dir).expect("remove temp dir");
    }

    #[test]
    fn codex_app_enhancements_default_on_and_preserve_explicit_values() {
        for config in [
            UserConfig::default(),
            serde_json::from_value(serde_json::json!({})).unwrap(),
        ] {
            assert!(config.codex_app_api_quota_compat_enabled);
        }
        let disabled: UserConfig = serde_json::from_value(serde_json::json!({
            "codex_app_native_fast_enabled": false,
            "codex_app_api_quota_compat_enabled": false
        }))
        .unwrap();
        assert!(!disabled.codex_app_api_quota_compat_enabled);
        let config: UserConfig = serde_json::from_value(serde_json::json!({
            "codex_app_native_fast_enabled": true,
            "codex_app_api_quota_compat_enabled": true
        }))
        .unwrap();
        let restored: UserConfig =
            serde_json::from_value(serde_json::to_value(config).unwrap()).unwrap();
        assert!(restored.codex_app_api_quota_compat_enabled);
    }

    #[test]
    fn codex_native_predictions_default_to_enabled() {
        for config in [
            UserConfig::default(),
            serde_json::from_value(serde_json::json!({})).unwrap(),
            serde_json::from_value(serde_json::json!({
                "codex_app_native_fast_enabled": false,
                "codex_app_api_quota_compat_enabled": true
            }))
            .unwrap(),
        ] {
            assert!(config.codex_app_native_predictions_enabled);
        }
    }

    #[test]
    fn codex_native_predictions_upgrade_enables_legacy_off_once() {
        let _lock = crate::modules::test_support::env_lock()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let dir = tempfile::tempdir().expect("create config directory");
        std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", dir.path());
        let path = dir.path().join("config.json");
        fs::write(
            &path,
            serde_json::json!({
                "startup_minimized_default_off_migrated": true,
                "codex_app_native_predictions_enabled": false,
                "codex_app_api_quota_compat_enabled": false,
                "language": "ja",
            })
            .to_string(),
        )
        .expect("write legacy config");

        let loaded = super::load_user_config().expect("load legacy config");
        assert!(loaded.codex_app_native_predictions_enabled);
        assert!(!loaded.codex_app_native_predictions_default_on_migrated);
        let state = make_runtime_state();
        for setting in [None, Some(false)] {
            patch_runtime_state(
                &state,
                super::load_latest_user_config_with_lock,
                super::persist_user_config,
                |_| {},
                |config| {
                    if let Some(enabled) = setting {
                        config.codex_app_native_predictions_enabled = enabled;
                    }
                    Ok(())
                },
            )
            .expect("save upgraded preference");
            let reloaded = super::load_user_config().expect("reload persisted config");
            assert_eq!(
                reloaded.codex_app_native_predictions_enabled,
                setting.unwrap_or(true)
            );
            assert!(reloaded.codex_app_native_predictions_default_on_migrated);
            assert!(!reloaded.codex_app_api_quota_compat_enabled);
            assert_eq!(reloaded.language, "ja");
        }
        std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR");
    }

    #[test]
    fn retired_codex_api_dictation_fields_are_ignored_and_not_saved() {
        let dir = make_temp_dir("retired_codex_api_dictation_config");
        let path = dir.join("config.json");
        fs::write(
            &path,
            serde_json::json!({
                "language": "ja",
                "codex_app_native_fast_enabled": false,
                "codex_app_api_quota_compat_enabled": true,
                "codex_app_api_dictation_enabled": true,
                "codex_app_api_dictation_model": "previously-enabled-model"
            })
            .to_string(),
        )
        .expect("write legacy configuration");
        let legacy = load_test_config(&path);
        assert!(legacy.codex_app_api_quota_compat_enabled);
        persist_test_config(&path, &legacy).expect("save supported configuration fields");
        let persisted: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read saved configuration"))
                .expect("parse saved configuration");
        for retired in [
            "codex_app_native_fast_enabled",
            "codex_app_api_dictation_enabled",
            "codex_app_api_dictation_model",
        ] {
            assert!(persisted.get(retired).is_none());
        }
        let reloaded = load_test_config(&path);
        assert_eq!(reloaded.language, "ja");
        assert!(reloaded.codex_app_api_quota_compat_enabled);
        fs::remove_dir_all(dir).expect("remove temporary configuration");
    }

    #[test]
    fn removed_features_in_an_old_config_are_ignored_and_not_saved() {
        let removed = serde_json::json!({
            "zed_auto_refresh_minutes": 10,
            "zed_app_path": "C:\\Apps\\Zed\\Zed.exe",
            "zed_quota_alert_enabled": true,
            "zed_quota_alert_threshold": 20,
            "antigravity_startup_wakeup_enabled": true,
            "antigravity_startup_wakeup_delay_seconds": 30,
            "codex_startup_wakeup_enabled": true,
            "codex_startup_wakeup_delay_seconds": 30,
            "t3code_auto_refresh_minutes": 10,
            "t3code_app_ui_injection_enabled": true,
            "t3code_app_path": "C:\\Apps\\T3\\T3.exe",
            "workbuddy_auto_refresh_minutes": 10,
            "workbuddy_ai_app_path": "C:\\Apps\\WorkBuddy AI\\WorkBuddyAI.exe",
            "workbuddy_share_sessions_on_switch": true,
            "workbuddy_quota_alert_enabled": true,
            "zcode_auto_refresh_minutes": 10,
            "zcode_app_path": "C:\\Apps\\ZCode\\ZCode.exe",
            "codebuddy_auto_refresh_minutes": 10,
            "codebuddy_cn_app_path": "C:\\Apps\\CodeBuddy CN\\CodeBuddy CN.exe",
            "codebuddy_cli_path": "C:\\Apps\\codebuddy.cmd",
            "codebuddy_share_sessions_on_switch": true,
            "codebuddy_cn_quota_alert_enabled": true,
        });
        let mut old = removed.clone();
        old["language"] = "vi".into();
        old["codex_auto_refresh_minutes"] = 7.into();

        let dir = make_temp_dir("removed_features_config");
        let path = dir.join("config.json");
        fs::write(&path, old.to_string()).expect("write old configuration");
        let config = load_test_config(&path);
        assert_eq!(config.language, "vi");
        assert_eq!(config.codex_auto_refresh_minutes, 7);

        let saved = serde_json::to_value(&config).unwrap();
        for field in removed.as_object().unwrap().keys() {
            assert!(saved.get(field).is_none(), "{field}");
        }
        for page in ["zed", "wakeup", "verification", "t3code", "api-relay", "2fa", "manual", "workbuddy", "zcode", "codebuddy-cn"] {
            assert_eq!(super::normalize_startup_page(page), "last", "{page}");
        }
        fs::remove_dir_all(dir).expect("remove temporary configuration");
    }

    #[test]
    fn codex_api_service_quota_display_defaults_to_enabled() {
        let default_cfg = UserConfig::default();
        assert!(default_cfg.codex_app_ui_injection_enabled);

        let upgraded_cfg: UserConfig =
            serde_json::from_value(serde_json::json!({})).expect("an old config must still load");
        assert!(upgraded_cfg.codex_app_ui_injection_enabled);

        let disabled_cfg: UserConfig = serde_json::from_value(serde_json::json!({
            "codex_app_ui_injection_enabled": false
        }))
        .expect("an explicitly disabled config must still load");
        assert!(!disabled_cfg.codex_app_ui_injection_enabled);
    }

    #[test]
    fn concurrent_patches_merge_without_lost_updates() {
        let dir = make_temp_dir("config_concurrent_patch");
        let path = Arc::new(dir.join("config.json"));
        let state = Arc::new(make_runtime_state());
        let barrier = Arc::new(Barrier::new(3));

        let language_thread = {
            let path = Arc::clone(&path);
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| Ok((cached.clone(), ())),
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.language = "en-us".to_string();
                        Ok(())
                    },
                )
                .expect("patch language");
            })
        };
        let theme_thread = {
            let path = Arc::clone(&path);
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| Ok((cached.clone(), ())),
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.theme = "light".to_string();
                        Ok(())
                    },
                )
                .expect("patch theme");
            })
        };

        barrier.wait();
        language_thread.join().expect("join language patch");
        theme_thread.join().expect("join theme patch");

        let memory = state
            .read()
            .expect("read runtime state")
            .user_config
            .clone();
        let disk = load_test_config(path.as_path());
        assert_eq!(memory.language, "en-us");
        assert_eq!(memory.theme, "light");
        assert_eq!(disk.language, memory.language);
        assert_eq!(disk.theme, memory.theme);

        fs::remove_dir_all(dir).expect("remove temp dir");
    }

    #[test]
    fn separate_runtime_states_merge_through_shared_file_lock() {
        let dir = make_temp_dir("config_cross_runtime_patch");
        let path = Arc::new(dir.join("config.json"));
        let lock_path = Arc::new(dir.join("config.json.lock"));
        persist_test_config(path.as_path(), &UserConfig::default()).expect("seed config");

        let language_state = Arc::new(make_runtime_state());
        let theme_state = Arc::new(make_runtime_state());
        let barrier = Arc::new(Barrier::new(3));

        let language_thread = {
            let path = Arc::clone(&path);
            let lock_path = Arc::clone(&lock_path);
            let state = Arc::clone(&language_state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| {
                        load_test_config_with_lock(path.as_path(), lock_path.as_path(), cached)
                    },
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.language = "en-us".to_string();
                        Ok(())
                    },
                )
                .expect("patch language from first runtime");
            })
        };
        let theme_thread = {
            let path = Arc::clone(&path);
            let lock_path = Arc::clone(&lock_path);
            let state = Arc::clone(&theme_state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| {
                        load_test_config_with_lock(path.as_path(), lock_path.as_path(), cached)
                    },
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.theme = "light".to_string();
                        Ok(())
                    },
                )
                .expect("patch theme from second runtime");
            })
        };

        barrier.wait();
        language_thread.join().expect("join language runtime");
        theme_thread.join().expect("join theme runtime");

        let disk = load_test_config(path.as_path());
        assert_eq!(disk.language, "en-us");
        assert_eq!(disk.theme, "light");

        fs::remove_dir_all(dir).expect("remove temp dir");
    }

    #[test]
    fn three_way_patch_merges_account_scope_backup_and_startup_page() {
        let dir = make_temp_dir("config_three_way_patch");
        let path = Arc::new(dir.join("config.json"));
        let state = Arc::new(make_runtime_state());
        let barrier = Arc::new(Barrier::new(4));

        let account_scope_thread = {
            let path = Arc::clone(&path);
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| Ok((cached.clone(), ())),
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.auto_switch_account_scope_mode = "selected_accounts".to_string();
                        config.auto_switch_selected_account_ids =
                            vec!["account-a".to_string(), "account-b".to_string()];
                        Ok(())
                    },
                )
                .expect("patch account scope");
            })
        };
        let backup_thread = {
            let path = Arc::clone(&path);
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| Ok((cached.clone(), ())),
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.auto_backup_last_backup_at =
                            Some("2026-07-12T08:00:00Z".to_string());
                        Ok(())
                    },
                )
                .expect("patch backup timestamp");
            })
        };
        let startup_page_thread = {
            let path = Arc::clone(&path);
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                patch_runtime_state(
                    &state,
                    |cached| Ok((cached.clone(), ())),
                    |config| persist_test_config(path.as_path(), config),
                    |_| {},
                    |config| {
                        config.startup_page = "codex".to_string();
                        Ok(())
                    },
                )
                .expect("patch startup page");
            })
        };

        barrier.wait();
        account_scope_thread
            .join()
            .expect("join account scope patch");
        backup_thread.join().expect("join backup patch");
        startup_page_thread
            .join()
            .expect("join startup page patch");

        let memory = state
            .read()
            .expect("read runtime state")
            .user_config
            .clone();
        let disk = load_test_config(path.as_path());
        assert_eq!(memory.auto_switch_account_scope_mode, "selected_accounts");
        assert_eq!(
            memory.auto_switch_selected_account_ids,
            vec!["account-a".to_string(), "account-b".to_string()]
        );
        assert_eq!(
            memory.auto_backup_last_backup_at.as_deref(),
            Some("2026-07-12T08:00:00Z")
        );
        assert_eq!(memory.startup_page, "codex");
        assert_eq!(
            disk.auto_switch_account_scope_mode,
            memory.auto_switch_account_scope_mode
        );
        assert_eq!(
            disk.auto_switch_selected_account_ids,
            memory.auto_switch_selected_account_ids
        );
        assert_eq!(
            disk.auto_backup_last_backup_at,
            memory.auto_backup_last_backup_at
        );
        assert_eq!(disk.startup_page, memory.startup_page);
        assert_eq!(disk.ws_port, super::DEFAULT_WS_PORT);

        fs::remove_dir_all(dir).expect("remove temp dir");
    }
}
