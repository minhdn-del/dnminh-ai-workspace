/// Opens the official client on a one-time empty profile to sign in once.
///
/// After the client closes, the final credentials are read and imported, then the profile and its keychain entry are removed.
/// A failure keeps them for a retry; an explicit cancel drops them. Progress goes through codex:temp-login-progress.
#[tauri::command]
pub fn start_codex_temp_login(
    app: AppHandle,
) -> Result<crate::modules::codex_temp_login::CodexTempLoginSession, String> {
    crate::modules::codex_temp_login::start(app)
}

/// Cancels the sign-in through the official client, which still closes the client and removes the temporary profile.
#[tauri::command]
pub fn cancel_codex_temp_login(session_id: String) -> Result<(), String> {
    crate::modules::codex_temp_login::cancel(session_id.as_str())
}

#[tauri::command]
pub fn retry_codex_temp_login_import(
    app: AppHandle,
    session_id: String,
) -> Result<crate::modules::codex_temp_login::CodexTempLoginSession, String> {
    crate::modules::codex_temp_login::retry_import(app, &session_id)
}

/// Cleans leftovers by hand; the startup and periodic checks normally do it.
#[tauri::command]
pub fn cleanup_codex_temp_login_artifacts(
) -> Result<crate::modules::codex_temp_login::CodexTempLoginCleanupReport, String> {
    Ok(crate::modules::codex_temp_login::cleanup_stale_sessions())
}
