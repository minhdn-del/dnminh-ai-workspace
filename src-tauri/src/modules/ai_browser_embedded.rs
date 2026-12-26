//! Embedded browser facade. Persistent identity belongs to ProfileStore;
//! renderer handles remain on the GUI thread and never enter a Rust worker.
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
    Downloads,
    DownloadFolder,
}

#[path = "ai_browser_embedded_windows.rs"]
mod platform;
pub use platform::*;

