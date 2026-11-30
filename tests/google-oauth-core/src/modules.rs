#[path = "../../../src-tauri/src/modules/oauth.rs"]
pub mod oauth;
#[path = "../../../crates/cockpit-core/src/modules/oauth.rs"]
pub mod core_oauth;

pub mod logger {
    pub fn log_info(_message: &str) {}
    pub fn log_warn(_message: &str) {}
    pub fn log_error(_message: &str) {}
}
