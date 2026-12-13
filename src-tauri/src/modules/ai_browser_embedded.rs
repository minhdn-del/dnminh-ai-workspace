//! Embedded browser facade. Persistent identity belongs to ProfileStore;
//! renderer handles remain on the GUI thread and never enter a Rust worker.
use super::ai_browser_embedded_policy::EmbeddedBounds;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedSession {
    pub profile_id: String,
    pub status: String,
    pub visible: bool,
    pub light_session_enabled: bool,
    pub zoom_factor: f64,
    pub created_at: i64,
    pub last_activated_at: i64,
    /// Verified HTTPS origin only; never a path, query, title or login assertion.
    pub current_origin: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedStatus {
    pub supported: bool,
    pub engine: &'static str,
    pub lightsession_supported: bool,
    pub active_profile_id: Option<String>,
    pub visible: bool,
    pub sessions: Vec<EmbeddedSession>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmbeddedActivation {
    pub session: EmbeddedSession,
    pub cold_start: bool,
    /// Native host setup/switch latency only; NOT ChatGPT response or interactive time.
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmbeddedAction {
    Back,
    Forward,
    Reload,
    Home,
    Zoom,
}

#[cfg(target_os = "windows")]
#[path = "ai_browser_embedded_windows.rs"]
mod platform;
#[cfg(target_os = "windows")]
pub use platform::*;

#[cfg(not(target_os = "windows"))]
mod unsupported {
    use super::*;
    fn unavailable<T>() -> Result<T, String> {
        Err("AI_BROWSER_EMBEDDED_UNSUPPORTED: Embedded ChatGPT currently requires Windows. Use the explicit Chrome/Edge fallback.".into())
    }
    pub async fn status(_: &tauri::AppHandle) -> Result<EmbeddedStatus, String> {
        Ok(EmbeddedStatus {
            supported: false,
            engine: "unsupported",
            lightsession_supported: false,
            active_profile_id: None,
            visible: false,
            sessions: vec![],
        })
    }
    pub async fn activate(
        _: &tauri::AppHandle,
        _: String,
        _: EmbeddedBounds,
        _: u64,
        _: Option<String>,
    ) -> Result<EmbeddedActivation, String> {
        unavailable()
    }
    pub async fn set_bounds(
        _: &tauri::AppHandle,
        _: EmbeddedBounds,
        _: Option<String>,
        _: Option<u64>,
    ) -> Result<(), String> {
        unavailable()
    }
    pub async fn set_visible(_: &tauri::AppHandle, _: bool, _: u64) -> Result<(), String> {
        Ok(())
    }
    pub async fn action(
        _: &tauri::AppHandle,
        _: String,
        _: EmbeddedAction,
        _: Option<f64>,
    ) -> Result<(), String> {
        unavailable()
    }
    pub async fn close(_: &tauri::AppHandle, _: String) -> Result<(), String> {
        Ok(())
    }
    pub async fn set_lightsession(_: &tauri::AppHandle, _: String, _: bool) -> Result<(), String> {
        unavailable()
    }
    pub async fn open_external(_: &tauri::AppHandle, _: String) -> Result<(), String> {
        unavailable()
    }
    pub async fn discard_external(_: &tauri::AppHandle, _: String) -> Result<(), String> {
        Ok(())
    }
    pub async fn download_list(_: &tauri::AppHandle) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
        Ok(crate::modules::ai_browser_downloads::EmbeddedDownloads { directory: None, items: vec![], revision: 0 })
    }
    pub async fn download_action(_: &tauri::AppHandle, _: Option<String>, _: String) -> Result<crate::modules::ai_browser_downloads::EmbeddedDownloads, String> {
        unavailable()
    }
    pub fn on_main_destroyed(_: &tauri::AppHandle) {}
    pub fn has_open_sessions() -> bool {
        false
    }
}
#[cfg(not(target_os = "windows"))]
pub use unsupported::*;
