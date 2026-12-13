use crate::modules::ai_browser_embedded::{
    self as host, EmbeddedAction, EmbeddedActivation, EmbeddedStatus,
};
use crate::modules::ai_browser_embedded_policy::{trusted_shell_origin, EmbeddedBounds};
use tauri::{AppHandle, WebviewWindow};

/// Defence in depth: every command is callable only by the local main shell.
/// Remote browser children are raw WRY and never receive any Tauri IPC bridge.
fn trusted_shell(window: &WebviewWindow) -> Result<(), String> {
    let url = window.url().map_err(|_| "AI_BROWSER_EMBEDDED_UNTRUSTED")?;
    let local = trusted_shell_origin(&url, cfg!(debug_assertions));
    if window.label() != "main" || !local {
        return Err("AI_BROWSER_EMBEDDED_UNTRUSTED".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_browser_embedded_status(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<EmbeddedStatus, String> {
    trusted_shell(&window)?;
    host::status(&app).await
}
#[tauri::command]
pub async fn ai_browser_embedded_activate(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    bounds: EmbeddedBounds,
    request_id: u64,
    url: Option<String>,
) -> Result<EmbeddedActivation, String> {
    trusted_shell(&window)?;
    host::activate(&app, profile_id, bounds, request_id, url).await
}
#[tauri::command]
pub async fn ai_browser_embedded_set_bounds(
    app: AppHandle,
    window: WebviewWindow,
    bounds: EmbeddedBounds,
    profile_id: Option<String>,
    request_id: Option<u64>,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::set_bounds(&app, bounds, profile_id, request_id).await
}
#[tauri::command]
pub async fn ai_browser_embedded_set_visible(
    app: AppHandle,
    window: WebviewWindow,
    visible: bool,
    request_id: u64,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::set_visible(&app, visible, request_id).await
}
#[tauri::command]
pub async fn ai_browser_embedded_action(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    action: EmbeddedAction,
    zoom_factor: Option<f64>,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::action(&app, profile_id, action, zoom_factor).await
}
#[tauri::command]
pub async fn ai_browser_embedded_close(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::close(&app, profile_id).await
}
#[tauri::command]
pub async fn ai_browser_embedded_set_lightsession(
    app: AppHandle,
    window: WebviewWindow,
    profile_id: String,
    enabled: bool,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::set_lightsession(&app, profile_id, enabled).await
}
#[tauri::command]
pub async fn ai_browser_embedded_open_external(
    app: AppHandle,
    window: WebviewWindow,
    request_id: String,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::open_external(&app, request_id).await
}
#[tauri::command]
pub async fn ai_browser_embedded_discard_external(
    app: AppHandle,
    window: WebviewWindow,
    request_id: String,
) -> Result<(), String> {
    trusted_shell(&window)?;
    host::discard_external(&app, request_id).await
}

#[tauri::command]
pub async fn ai_browser_embedded_downloads(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
    trusted_shell(&window)?;
    host::download_list(&app).await
}

#[tauri::command]
pub async fn ai_browser_embedded_download_action(
    app: AppHandle,
    window: WebviewWindow,
    id: Option<String>,
    action: String,
) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
    trusted_shell(&window)?;
    host::download_action(&app, id, action).await
}
