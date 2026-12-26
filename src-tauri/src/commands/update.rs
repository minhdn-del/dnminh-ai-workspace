use crate::modules::update_checker::{self, ReleaseHistoryItem, ReleaseNotes, VersionJumpInfo};

/// Report a version change since the previous run, for the "what's new" dialog.
#[tauri::command]
pub fn check_version_jump() -> Result<Option<VersionJumpInfo>, String> {
    update_checker::check_version_jump()
}

/// Read the changelog bundled with the application.
#[tauri::command]
pub async fn get_release_history(
    locale: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ReleaseHistoryItem>, String> {
    tokio::task::spawn_blocking(move || {
        update_checker::get_local_release_history(locale.as_deref(), limit)
    })
    .await
    .map_err(|error| error.to_string())
}

/// Return the bundled notes for one version.
#[tauri::command]
pub async fn get_bundled_release_notes(version: String) -> Result<ReleaseNotes, String> {
    tokio::task::spawn_blocking(move || update_checker::get_bundled_release_notes(&version))
        .await
        .map_err(|error| error.to_string())
}
