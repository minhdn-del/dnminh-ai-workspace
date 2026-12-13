#[path = "../../../src-tauri/src/modules/ai_browser_downloads.rs"]
pub mod ai_browser_downloads;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_policy.rs"]
pub mod ai_browser_embedded_policy;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded.rs"]
pub mod ai_browser_embedded;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_scheduling.rs"]
pub mod ai_browser_embedded_scheduling;
#[path = "../../../src-tauri/src/modules/ai_browser_embedded_security_windows.rs"]
pub mod ai_browser_embedded_security_windows;
#[path = "../../../src-tauri/src/modules/ai_browser_native_dispatch_windows.rs"]
pub mod ai_browser_native_dispatch_windows;
#[path = "../../../src-tauri/src/modules/ai_browser_profiles.rs"]
pub mod ai_browser_profiles;
#[path = "../../../src-tauri/src/modules/atomic_write.rs"]
pub mod atomic_write;

// Diagnostic text only. All browser, storage, dispatch and opener code above
// is included directly from production, with real platform dependencies.
pub mod logger { pub fn log_warn(_: &str) {} }
pub mod windows_operation {
    pub fn format_permission_io_error(_: &str, _: &str, _: &str, _: &std::io::Error) -> Option<String> { None }
}
