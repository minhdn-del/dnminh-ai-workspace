// The process module is split by duty and pulled in through include!, so module scope stays the same.
include!("process_launch_candidates.rs");
include!("process_codex_launch_proxy.rs");
include!("process_passive_wsl.rs");
include!("process_path_resolution.rs");
include!("process_codex_path_recovery.rs");
include!("process_codex_windows_launch.rs");
include!("process_codex_windows_default_launch.rs");
include!("process_codex_launch_confirmation.rs");
#[path = "process_codex_package_launcher.rs"]
pub(crate) mod codex_package_launcher;
include!("process_codex_app_server.rs");
include!("process_detection_matching.rs");
#[path = "process_codex_probe_cache.rs"]
mod codex_probe_cache;
include!("process_close_lifecycle.rs");
include!("process_codex_runtime.rs");
include!("process_codex_proxy_snapshot.rs");

include!("process_tests.rs");
