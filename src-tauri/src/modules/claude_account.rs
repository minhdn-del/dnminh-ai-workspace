// Claude 账号模块统一入口。
// 业务分片按存储、OAuth/provider、桌面 profile 和认证导出组织，
// 通过 include! 保持原模块作用域，调用方和持久化行为不变。
include!("claude_account_core_storage.rs");
include!("claude_account_oauth_provider.rs");
include!("claude_account_cookie_snapshot.rs");
include!("claude_account_desktop_profile.rs");
include!("claude_account_desktop_restore.rs");
include!("claude_account_desktop_plan.rs");
include!("claude_account_desktop_auth.rs");
include!("claude_account_cli_sync.rs");
include!("claude_account_oauth_updates.rs");

// Only project the display index. Do not load account secrets or repair profiles.
pub(crate) fn workspace_display_accounts() -> Vec<serde_json::Value> {
    let Ok(index)=load_index() else{return vec![]};
    let current=crate::modules::provider_current_state::resolve_existing_current_account_id("claude_desktop_account",index.accounts.iter().map(|a|a.id.as_str()));
    index.accounts.iter().map(|a|serde_json::json!({"email":a.email,"current":Some(&a.id)==current.as_ref()})).collect()
}

#[cfg(any(test, target_os = "macos"))]
#[path = "claude_desktop_code_sessions.rs"]
mod desktop_code_sessions;

#[cfg(test)]
mod tests {
    include!("claude_account_tests.rs");
}

#[cfg(test)]
mod cookie_snapshot_tests {
    include!("claude_account_cookie_snapshot_tests.rs");
}

#[cfg(test)]
mod cli_sync_tests {
    include!("claude_account_cli_sync_tests.rs");
}

#[cfg(test)]
mod desktop_compat_tests {
    include!("claude_account_desktop_compat_tests.rs");
}
