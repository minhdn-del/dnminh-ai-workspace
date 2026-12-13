#[path = "../../../src-tauri/src/modules/ai_browser_launcher.rs"]
pub mod ai_browser_launcher;
#[path = "../../../src-tauri/src/modules/ai_browser_profiles.rs"]
pub mod ai_browser_profiles;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_policy.rs"]
pub mod ai_browser_embedded_policy;
#[path = "../../../src-tauri/src/modules/ai_browser_downloads.rs"]
pub mod ai_browser_downloads;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_scheduling.rs"]
pub mod ai_browser_embedded_scheduling;
#[path = "../../../src-tauri/src/modules/atomic_write.rs"]
pub mod atomic_write;

// Only desktop diagnostic formatting is stubbed. Actual storage, atomic writes,
// launch arguments and Windows ownership/focus code are production sources.
pub mod logger {
    pub fn log_warn(_message: &str) {}
}

pub mod windows_operation {
    pub fn format_permission_io_error(
        _operation: &str,
        _action: &str,
        _path: &str,
        _error: &std::io::Error,
    ) -> Option<String> {
        None
    }
}
