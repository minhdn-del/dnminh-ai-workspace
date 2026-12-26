// The session visibility module is split by duty and pulled in through include!, so module scope stays the same.
include!("codex_session_visibility_repair_api.rs");
include!("codex_session_visibility_history_repair.rs");
#[path = "codex_local_project_recovery/mod.rs"]
mod local_projects;
include!("codex_session_visibility_projects.rs");
include!("codex_session_visibility_instance_discovery.rs");
include!("codex_session_visibility_rollout_scan.rs");
include!("codex_session_visibility_catalog.rs");
include!("codex_session_visibility_sqlite_repair.rs");
include!("codex_session_visibility_backup.rs");

#[cfg(test)]
mod tests {
    include!("codex_session_visibility_tests.rs");
    include!("codex_session_visibility_mtime_tests.rs");
    include!("codex_session_visibility_launch_tests.rs");
}
