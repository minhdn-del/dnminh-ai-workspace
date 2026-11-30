use crate::models::ai_browser::{
    BrowserKind, BrowserLaunchMode, BrowserOpenResult, BrowserProfile, DetectedBrowser,
};
use crate::modules::{ai_browser_launcher, ai_browser_profiles::ProfileStore};
use tauri::{AppHandle, Manager};

fn store(app: &AppHandle) -> Result<ProfileStore, String> {
    let root = app
        .path()
        .app_local_data_dir()
        .map_err(|error| {
            format!("AI_BROWSER_STORAGE: Cannot locate local application data: {error}")
        })?
        .join("ai-browser");
    Ok(ProfileStore::new(root))
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| format!("AI_BROWSER_STORAGE: Background operation failed: {error}"))?
}

#[tauri::command]
pub async fn ai_browser_list_profiles(app: AppHandle) -> Result<Vec<BrowserProfile>, String> {
    let store = store(&app)?;
    blocking(move || store.list()).await
}

#[tauri::command]
pub async fn ai_browser_detect_browsers() -> Result<Vec<DetectedBrowser>, String> {
    blocking(move || Ok(ai_browser_launcher::detect_browsers())).await
}

#[tauri::command]
pub async fn ai_browser_create_profile(
    app: AppHandle,
    name: String,
    browser: BrowserKind,
    color: String,
) -> Result<BrowserProfile, String> {
    let store = store(&app)?;
    blocking(move || store.create(&name, browser, &color)).await
}

#[tauri::command]
pub async fn ai_browser_update_profile(
    app: AppHandle,
    profile_id: String,
    name: String,
    color: String,
    archived: bool,
) -> Result<BrowserProfile, String> {
    let store = store(&app)?;
    blocking(move || store.update(&profile_id, &name, &color, archived)).await
}

#[tauri::command]
pub async fn ai_browser_open_profile(
    app: AppHandle,
    profile_id: String,
    url: Option<String>,
    mode: BrowserLaunchMode,
) -> Result<BrowserOpenResult, String> {
    let store = store(&app)?;
    blocking(move || ai_browser_launcher::open_profile(&store, &profile_id, url.as_deref(), mode))
        .await
}

#[tauri::command]
pub async fn ai_browser_save_bookmark(
    app: AppHandle,
    profile_id: String,
    title: String,
    url: String,
) -> Result<BrowserProfile, String> {
    let store = store(&app)?;
    blocking(move || store.save_bookmark(&profile_id, &title, &url)).await
}

#[tauri::command]
pub async fn ai_browser_remove_bookmark(
    app: AppHandle,
    profile_id: String,
    bookmark_id: String,
) -> Result<BrowserProfile, String> {
    let store = store(&app)?;
    blocking(move || store.remove_bookmark(&profile_id, &bookmark_id)).await
}
