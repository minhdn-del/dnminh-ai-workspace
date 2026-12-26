use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Instant;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::models::claude::{
    ClaudeAccount, ClaudeAuthMode, ClaudeDesktopGatewayModelMapping,
    ClaudeDesktopGatewayModelsResult, ClaudeDesktopLoginStartResponse, ClaudeOAuthStartResponse,
};
use crate::modules::{claude_account, logger};

pub(crate) fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn normalize_cli_working_dir(working_dir: &str) -> Result<String, String> {
    let trimmed = working_dir.trim();
    if trimmed.is_empty() {
        return Err("Hãy chọn thư mục làm việc cho Claude CLI".to_string());
    }
    let path = Path::new(trimmed);
    if !path.is_dir() {
        return Err(format!("Thư mục làm việc của Claude CLI không tồn tại: {}", trimmed));
    }
    Ok(trimmed.to_string())
}

pub(crate) fn build_claude_cli_command_for_context(
    working_dir: Option<&str>,
    config_dir: Option<&str>,
    extra_args: &str,
    env: &BTreeMap<String, String>,
    binary: &Path,
) -> String {
    let parsed_args = crate::modules::process::parse_extra_args(extra_args);

    let mut command_parts = Vec::new();
    if let Some(dir) = working_dir.map(str::trim).filter(|value| !value.is_empty()) {
        command_parts.push(format!(
            "Set-Location -LiteralPath {}",
            powershell_quote(dir)
        ));
    }
    if let Some(dir) = config_dir.map(str::trim).filter(|value| !value.is_empty()) {
        command_parts.push(format!("$env:CLAUDE_CONFIG_DIR={}", powershell_quote(dir)));
    }
    for (key, value) in env {
        command_parts.push(format!("$env:{}={}", key, powershell_quote(value)));
    }

    let mut command = format!("& {}", powershell_quote(&binary.to_string_lossy()));
    for arg in parsed_args {
        let trimmed = arg.trim();
        if !trimmed.is_empty() {
            command.push(' ');
            command.push_str(&powershell_quote(trimmed));
        }
    }
    command_parts.push(command);
    command_parts.join("; ")
}

fn build_claude_cli_command(
    working_dir: &str,
    env: &BTreeMap<String, String>,
) -> Result<String, String> {
    let working_dir = normalize_cli_working_dir(working_dir)?;
    Ok(build_claude_cli_command_for_context(
        Some(&working_dir),
        None,
        "",
        env,
        &super::cli_launch_path::resolve_claude_cli()?,
    ))
}

pub(crate) fn execute_claude_cli_command(
    command: &str,
    terminal: Option<String>,
) -> Result<String, String> {
    let config = crate::modules::config::get_user_config();
    let terminal = terminal
        .unwrap_or(config.default_terminal)
        .trim()
        .to_string();

    let terminal_key = terminal.to_ascii_lowercase();
    let shell = if terminal_key == "pwsh" {
        super::codex_instance::terminal::windows_pwsh_executable()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "pwsh".to_string())
    } else {
        "powershell".to_string()
    };
    let mut cmd = if terminal_key == "wt" {
        let mut command_process = Command::new("wt");
        command_process
            .arg(&shell)
            .args(["-NoExit", "-ExecutionPolicy", "Bypass", "-Command", command]);
        command_process
    } else {
        let mut command_process = Command::new("cmd");
        command_process
            .args(["/C", "start", ""])
            .arg(&shell)
            .args(["-NoExit", "-ExecutionPolicy", "Bypass", "-Command", command]);
        command_process
    };

    cmd.spawn().map_err(|e| format!("Không mở được cửa sổ dòng lệnh: {}", e))?;
    Ok("Đã mở cửa sổ dòng lệnh Claude CLI".to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeCliLaunchInfo {
    pub account_id: String,
    pub account_email: String,
    pub working_dir: String,
    pub launch_command: String,
}

fn prepare_claude_cli_launch(
    account_id: &str,
    working_dir: &str,
) -> Result<(ClaudeAccount, String, String), String> {
    let account = claude_account::load_account(account_id)
        .ok_or_else(|| format!("Claude account not found: {}", account_id))?;
    if matches!(
        account.auth_mode,
        ClaudeAuthMode::DesktopOAuth | ClaudeAuthMode::DesktopGateway
    ) {
        return Err(
            "Tài khoản đăng nhập Claude không mở được Claude Code CLI. Hãy dùng tài khoản OAuth hoặc Setup Token.".to_string(),
        );
    }
    let normalized_working_dir = normalize_cli_working_dir(working_dir)?;
    let command = build_claude_cli_command(&normalized_working_dir, &BTreeMap::new())?;
    claude_account::inject_to_claude_config(account_id, None)?;
    crate::modules::provider_current_state::set_current_account_id(
        "claude_code_account",
        Some(account_id),
    )?;
    Ok((account, normalized_working_dir, command))
}

#[tauri::command]
pub async fn list_claude_accounts() -> Result<Vec<ClaudeAccount>, String> {
    tauri::async_runtime::spawn_blocking(claude_account::list_accounts_checked)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn delete_claude_account(account_id: String) -> Result<(), String> {
    claude_account::remove_account(&account_id)
}

#[tauri::command]
pub fn delete_claude_accounts(account_ids: Vec<String>) -> Result<(), String> {
    claude_account::remove_accounts(&account_ids)
}

#[tauri::command]
pub async fn claude_uninstall_desktop_login_component() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(claude_account::uninstall_desktop_login_component)
        .await
        .map_err(|error| format!("Không gỡ được thành phần đăng nhập Claude: {}", error))?
}

#[tauri::command]
pub async fn claude_get_desktop_login_component_storage(
) -> Result<claude_account::ClaudeDesktopLoginComponentStorageInfo, String> {
    tauri::async_runtime::spawn_blocking(claude_account::desktop_login_component_storage_info)
        .await
        .map_err(|error| format!("Không đọc được dung lượng của thành phần đăng nhập Claude: {}", error))?
}

#[tauri::command]
pub async fn import_claude_from_json(
    app: AppHandle,
    json_content: String,
) -> Result<Vec<ClaudeAccount>, String> {
    let accounts = claude_account::import_from_json(&json_content)?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(accounts)
}

#[tauri::command]
pub async fn import_claude_api_key(
    app: AppHandle,
    api_key: String,
    account_name: Option<String>,
    api_base_url: Option<String>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_provider_source_tag: Option<String>,
    api_provider_website: Option<String>,
    api_provider_api_key_url: Option<String>,
    api_key_field: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_extra_env: Option<BTreeMap<String, String>>,
) -> Result<ClaudeAccount, String> {
    let account = claude_account::import_api_key(
        &api_key,
        account_name.as_deref(),
        claude_account::ClaudeApiKeyProviderConfig {
            api_base_url,
            api_provider_id,
            api_provider_name,
            api_provider_source_tag,
            api_provider_website,
            api_provider_api_key_url,
            api_key_field,
            api_model_catalog,
            api_extra_env,
        },
    )?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub async fn import_claude_desktop_gateway(
    app: AppHandle,
    api_key: String,
    account_name: Option<String>,
    api_base_url: Option<String>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_provider_source_tag: Option<String>,
    api_provider_website: Option<String>,
    api_provider_api_key_url: Option<String>,
    api_key_field: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_extra_env: Option<BTreeMap<String, String>>,
    auth_scheme: Option<String>,
    desktop_gateway_models: Option<Vec<String>>,
    desktop_gateway_connection_mode: Option<String>,
    desktop_gateway_upstream_models: Option<Vec<String>>,
    desktop_gateway_model_mappings: Option<Vec<ClaudeDesktopGatewayModelMapping>>,
) -> Result<ClaudeAccount, String> {
    let account = claude_account::import_desktop_gateway(
        &api_key,
        account_name.as_deref(),
        claude_account::ClaudeApiKeyProviderConfig {
            api_base_url,
            api_provider_id,
            api_provider_name,
            api_provider_source_tag,
            api_provider_website,
            api_provider_api_key_url,
            api_key_field,
            api_model_catalog,
            api_extra_env,
        },
        auth_scheme.as_deref(),
        desktop_gateway_models,
        desktop_gateway_connection_mode.as_deref(),
        desktop_gateway_upstream_models,
        desktop_gateway_model_mappings,
    )?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub async fn update_claude_desktop_gateway(
    app: AppHandle,
    account_id: String,
    api_key: String,
    account_name: Option<String>,
    api_base_url: Option<String>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_provider_source_tag: Option<String>,
    api_provider_website: Option<String>,
    api_provider_api_key_url: Option<String>,
    api_key_field: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_extra_env: Option<BTreeMap<String, String>>,
    auth_scheme: Option<String>,
    desktop_gateway_models: Option<Vec<String>>,
    desktop_gateway_connection_mode: Option<String>,
    desktop_gateway_upstream_models: Option<Vec<String>>,
    desktop_gateway_model_mappings: Option<Vec<ClaudeDesktopGatewayModelMapping>>,
) -> Result<ClaudeAccount, String> {
    let account = claude_account::update_desktop_gateway(
        &account_id,
        &api_key,
        account_name.as_deref(),
        claude_account::ClaudeApiKeyProviderConfig {
            api_base_url,
            api_provider_id,
            api_provider_name,
            api_provider_source_tag,
            api_provider_website,
            api_provider_api_key_url,
            api_key_field,
            api_model_catalog,
            api_extra_env,
        },
        auth_scheme.as_deref(),
        desktop_gateway_models,
        desktop_gateway_connection_mode.as_deref(),
        desktop_gateway_upstream_models,
        desktop_gateway_model_mappings,
    )?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub async fn claude_desktop_gateway_list_models(
    api_key: String,
    api_base_url: String,
    auth_scheme: Option<String>,
) -> Result<ClaudeDesktopGatewayModelsResult, String> {
    claude_account::list_desktop_gateway_models(&api_base_url, &api_key, auth_scheme.as_deref())
        .await
}

#[tauri::command]
pub fn claude_oauth_login_prepare() -> Result<ClaudeOAuthStartResponse, String> {
    claude_account::start_oauth_login()
}

#[tauri::command]
pub async fn claude_oauth_login_start(app: AppHandle) -> Result<ClaudeOAuthStartResponse, String> {
    let response = claude_account::start_oauth_login()?;
    if let Err(error) = app
        .opener()
        .open_url(&response.verification_uri, None::<String>)
    {
        let _ = claude_account::cancel_oauth_login(Some(response.login_id.as_str()));
        return Err(format!("Không mở được trang uỷ quyền Claude OAuth: {}", error));
    }
    Ok(response)
}

#[tauri::command]
pub async fn claude_oauth_login_complete(
    app: AppHandle,
    login_id: String,
    callback_or_code: String,
    email_hint: Option<String>,
) -> Result<ClaudeAccount, String> {
    let account =
        claude_account::complete_oauth_login(&login_id, &callback_or_code, email_hint.as_deref())
            .await?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub fn claude_oauth_login_cancel(login_id: Option<String>) -> Result<(), String> {
    claude_account::cancel_oauth_login(login_id.as_deref())
}

#[tauri::command]
pub async fn import_claude_cli_from_local(app: AppHandle) -> Result<ClaudeAccount, String> {
    let account = claude_account::import_cli_from_local()?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub async fn claude_desktop_login_start(
    app: AppHandle,
    progress_id: Option<String>,
) -> Result<ClaudeDesktopLoginStartResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        claude_account::start_desktop_login(Some(app), progress_id)
    })
    .await
    .map_err(|error| format!("Không bắt đầu được đăng nhập Claude: {}", error))?
}

#[tauri::command]
pub async fn claude_desktop_login_complete(
    app: AppHandle,
    login_id: String,
    account_name: Option<String>,
) -> Result<ClaudeAccount, String> {
    let account = tauri::async_runtime::spawn_blocking(move || {
        claude_account::complete_desktop_login(&login_id, account_name.as_deref())
    })
    .await
    .map_err(|error| format!("Không hoàn tất được đăng nhập Claude: {}", error))??;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(account)
}

#[tauri::command]
pub fn claude_desktop_login_cancel(login_id: Option<String>) -> Result<(), String> {
    claude_account::cancel_desktop_login(login_id.as_deref())
}

#[tauri::command]
pub async fn claude_open_verification_window(account_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        claude_account::open_desktop_verification_window(&account_id)
    })
    .await
    .map_err(|error| format!("Không mở được cửa sổ xác minh Claude: {}", error))?
}

#[tauri::command]
pub fn export_claude_accounts(account_ids: Vec<String>) -> Result<String, String> {
    claude_account::export_accounts(&account_ids)
}

#[tauri::command]
pub async fn refresh_claude_quota(
    app: AppHandle,
    account_id: String,
) -> Result<ClaudeAccount, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Claude Command] Bắt đầu làm mới tài khoản theo yêu cầu: account_id={}",
        account_id
    ));

    let account = claude_account::refresh_account_quota(&account_id).await?;
    let _ = crate::modules::tray::update_tray_menu(&app);
    if let Some(error) = &account.quota_error {
        logger::log_warn(&format!(
            "[Claude Command] Làm mới thất bại: account_id={}, code={}, elapsed={}ms",
            account.id,
            error.code.as_deref().unwrap_or("unknown"),
            started_at.elapsed().as_millis()
        ));
    } else {
        logger::log_info(&format!(
            "[Claude Command] Đã làm mới: account_id={}, email={}, elapsed={}ms",
            account.id,
            account.email,
            started_at.elapsed().as_millis()
        ));
    }
    Ok(account)
}

#[tauri::command]
pub async fn refresh_all_claude_quotas(app: AppHandle) -> Result<i32, String> {
    let started_at = Instant::now();
    logger::log_info("[Claude Command] Bắt đầu làm mới hàng loạt");
    let results = claude_account::refresh_all_quotas().await?;
    let success_count = results
        .iter()
        .filter(|(_, item)| item.as_ref().is_ok_and(|account| account.quota_error.is_none()))
        .count();
    let failed_count = results.len().saturating_sub(success_count);
    let _ = crate::modules::tray::update_tray_menu(&app);
    logger::log_info(&format!(
        "[Claude Command] Đã làm mới hàng loạt: success={}, failed={}, elapsed={}ms",
        success_count,
        failed_count,
        started_at.elapsed().as_millis()
    ));
    Ok(success_count as i32)
}

#[tauri::command]
pub fn update_claude_account_tags(
    account_id: String,
    tags: Vec<String>,
) -> Result<ClaudeAccount, String> {
    claude_account::update_account_tags(&account_id, tags)
}

#[tauri::command]
pub fn update_claude_account_plan(
    account_id: String,
    plan_type: Option<String>,
) -> Result<ClaudeAccount, String> {
    claude_account::update_account_plan(&account_id, plan_type.as_deref())
}

#[tauri::command]
pub fn update_claude_account_note(
    account_id: String,
    note: Option<String>,
) -> Result<ClaudeAccount, String> {
    claude_account::update_account_note(&account_id, note.as_deref())
}

#[tauri::command]
pub fn get_claude_accounts_index_path() -> Result<String, String> {
    claude_account::accounts_index_path_string()
}

#[tauri::command]
pub fn claude_get_cli_launch_command(
    app: AppHandle,
    account_id: String,
    working_dir: String,
) -> Result<ClaudeCliLaunchInfo, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Claude CLI] Chuẩn bị lệnh khởi động: account_id={}, working_dir={}",
        account_id, working_dir
    ));

    let (account, normalized_working_dir, command) =
        prepare_claude_cli_launch(&account_id, &working_dir)?;
    let _ = crate::modules::tray::update_tray_menu(&app);

    logger::log_info(&format!(
        "[Claude CLI] Đã chuẩn bị lệnh khởi động: account_id={}, email={}, elapsed={}ms",
        account.id,
        account.email,
        started_at.elapsed().as_millis()
    ));

    Ok(ClaudeCliLaunchInfo {
        account_id: account.id,
        account_email: account.email,
        working_dir: normalized_working_dir,
        launch_command: command,
    })
}

#[tauri::command]
pub fn claude_execute_cli_launch_command(
    app: AppHandle,
    account_id: String,
    working_dir: String,
    terminal: Option<String>,
) -> Result<String, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Claude CLI] Bắt đầu chạy trong cửa sổ dòng lệnh: account_id={}, working_dir={}",
        account_id, working_dir
    ));

    let (account, _normalized_working_dir, command) =
        prepare_claude_cli_launch(&account_id, &working_dir)?;
    let result = execute_claude_cli_command(&command, terminal)?;
    let _ = crate::modules::tray::update_tray_menu(&app);

    logger::log_info(&format!(
        "[Claude CLI] Đã chạy trong cửa sổ dòng lệnh: account_id={}, email={}, elapsed={}ms",
        account.id,
        account.email,
        started_at.elapsed().as_millis()
    ));
    Ok(result)
}

#[tauri::command]
pub fn claude_launch_cli(
    app: AppHandle,
    account_id: String,
    working_dir: String,
    terminal: Option<String>,
) -> Result<String, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Claude CLI] Bắt đầu khởi động: account_id={}, working_dir={}",
        account_id, working_dir
    ));

    let (account, _normalized_working_dir, command) =
        prepare_claude_cli_launch(&account_id, &working_dir)?;
    let result = execute_claude_cli_command(&command, terminal)?;
    let _ = crate::modules::tray::update_tray_menu(&app);

    logger::log_info(&format!(
        "[Claude CLI] Đã khởi động: account_id={}, email={}, elapsed={}ms",
        account.id,
        account.email,
        started_at.elapsed().as_millis()
    ));
    Ok(result)
}

#[tauri::command]
pub async fn switch_claude_account(app: AppHandle, account_id: String) -> Result<String, String> {
    let result = tauri::async_runtime::spawn_blocking(move || switch_claude_account_impl(account_id))
        .await
        .map_err(|error| error.to_string())?;
    if result.is_ok() {
        let _ = crate::modules::tray::update_tray_menu(&app);
    }
    result
}

fn switch_claude_account_impl(account_id: String) -> Result<String, String> {
    let started_at = Instant::now();
    logger::log_info(&format!(
        "[Claude Switch] Bắt đầu đổi tài khoản: account_id={}",
        account_id
    ));

    let account = claude_account::load_account(&account_id)
        .ok_or_else(|| format!("Claude account not found: {}", account_id))?;
    let sync_warning = claude_account::inject_to_claude(&account_id)?;
    claude_account::touch_last_used(&account_id)?;
    let current_platform = if matches!(
        account.auth_mode,
        ClaudeAuthMode::DesktopOAuth | ClaudeAuthMode::DesktopGateway
    ) {
        "claude_desktop_account"
    } else {
        "claude_code_account"
    };
    crate::modules::provider_current_state::set_current_account_id(
        current_platform,
        Some(account_id.as_str()),
    )?;

    logger::log_info(&format!(
        "[Claude Switch] Đã đổi tài khoản: account_id={}, email={}, elapsed={}ms",
        account.id,
        account.email,
        started_at.elapsed().as_millis()
    ));
    let message = match account.auth_mode {
        ClaudeAuthMode::DesktopGateway => {
            format!("Đã áp dụng cấu hình nhà cung cấp cho Claude Desktop: {}", account.email)
        }
        ClaudeAuthMode::DesktopOAuth => format!("Đã đổi tài khoản đăng nhập Claude Desktop: {}", account.email),
        ClaudeAuthMode::ApiKey => format!("Đã áp dụng API key cho Claude Code: {}", account.email),
        _ => format!("Đã đổi xong: {}", account.email),
    };
    Ok(match sync_warning {
        Some(warning) => format!("{message} ({warning})"),
        None => message,
    })
}
