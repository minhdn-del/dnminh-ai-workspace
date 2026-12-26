// Manual quota refresh of the API service: targets of all platforms, limited concurrency, one at a time.

// A refresh may finish while an older snapshot request is still in flight.
// `fetch_due` marks that result as obsolete until the post-refresh fetch starts.
fn finish_quota_snapshot(
    value: Option<QuotaResponse>,
    fetch_due: bool,
    quota: &mut QuotaResponse,
    snapshot_pending: &mut bool,
    refresh_error: &mut Option<&'static str>,
) -> bool {
    if fetch_due {
        return false;
    }
    let was_manual = *snapshot_pending;
    *snapshot_pending = false;
    match value {
        Some(value) => *quota = value,
        None if was_manual && refresh_error.is_none() => *refresh_error = Some("refreshFailed"),
        None => {}
    }
    true
}

#[derive(Default, Debug, PartialEq, Eq)]
struct ApiServiceQuotaRefreshTargets {
    existing_account_count: usize,
    codex_ids: Vec<String>,
}

fn collect_api_service_quota_targets(accounts: &[CodexAccount]) -> ApiServiceQuotaRefreshTargets {
    let mut targets = ApiServiceQuotaRefreshTargets::default();
    let mut seen = HashSet::new();
    for account in accounts {
        if !seen.insert(&account.id) {
            continue;
        }
        targets.existing_account_count += 1;
        if codex_quota::supports_quota_refresh(account) {
            targets.codex_ids.push(account.id.clone());
        }
    }
    targets
}

async fn api_service_quota_refresh_targets() -> Result<Option<ApiServiceQuotaRefreshTargets>, String>
{
    let Some(collection) = codex_local_access::get_local_access_state()
        .await?
        .collection
    else {
        return Ok(None);
    };
    if collection.account_ids.is_empty() {
        return Ok(Some(ApiServiceQuotaRefreshTargets::default()));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let accounts: Vec<_> = collection
            .account_ids
            .iter()
            .filter_map(|id| codex_account::load_account(id))
            .collect();
        let targets = collect_api_service_quota_targets(&accounts);
        // A read failure during an atomic replace is not an empty pool.
        (targets.existing_account_count > 0).then_some(targets)
    })
    .await
    .map_err(|error| format!("Không đọc được danh sách cần làm mới hạn mức của Dịch vụ API: {}", error))
}

async fn api_service_account_pool_is_empty() -> Result<Option<bool>, String> {
    let state = codex_local_access::get_local_access_state().await?;
    Ok(state
        .collection
        .map(|collection| collection.account_ids.is_empty()))
}

async fn refresh_api_service_quota_pool(app: &AppHandle) -> Result<Option<(i32, usize)>, String> {
    let Some(targets) = api_service_quota_refresh_targets().await? else {
        return Ok(None);
    };
    if targets.existing_account_count == 0 {
        return Ok(Some((0, 0)));
    }
    let total = targets.codex_ids.len();
    if total == 0 {
        return Err("Nhóm tài khoản của Dịch vụ API không có hạn mức nào để làm mới".to_string());
    }
    let success_count = match crate::commands::codex::refresh_codex_quotas_batch(
        app.clone(),
        targets.codex_ids,
        Some(true),
        Some(false),
    )
    .await
    {
        Ok(count) => count,
        Err(error) => {
            logger::log_warn(&format!(
                "[Codex App Injection] Không làm mới được hạn mức Codex: {}",
                error
            ));
            0
        }
    };
    if success_count == 0 {
        return Err("Không làm mới được hạn mức nhóm tài khoản của Dịch vụ API".to_string());
    }
    Ok(Some((success_count, total)))
}

async fn run_quota_refresh_singleflight(app: &AppHandle) -> Result<Option<(i32, usize)>, String> {
    let lock = quota_refresh_lock();
    match lock.try_lock() {
        Ok(_guard) => refresh_api_service_quota_pool(app).await,
        Err(_) => {
            let _guard = lock.lock().await;
            let Some(targets) = api_service_quota_refresh_targets().await? else {
                return Ok(None);
            };
            Ok((targets.existing_account_count == 0).then_some((0, 0)))
        }
    }
}

#[cfg(test)]
mod quota_refresh_tests {
    use super::*;
    use crate::models::codex::{CodexApiProviderMode, CodexTokens};

    #[test]
    fn obsolete_quota_snapshot_keeps_manual_loading_and_empty_pool() {
        let mut quota = QuotaResponse::empty_pool();
        let old = QuotaResponse {
            account_count: Some(3),
            five_hour_remaining_percent: Some(282),
            ..Default::default()
        };
        let mut pending = true;
        let mut error = None;
        assert!(!finish_quota_snapshot(
            Some(old),
            true,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(pending);
        assert_eq!(quota.account_count, Some(0));
        assert_eq!(quota.five_hour_remaining_percent, None);
        assert_eq!(error, None);
        assert!(!finish_quota_snapshot(
            None,
            true,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(pending);
        assert_eq!(error, None);
    }

    #[test]
    fn current_quota_snapshot_applies_and_finishes_manual_loading() {
        let mut quota = QuotaResponse::default();
        let updated = QuotaResponse {
            account_count: Some(2),
            weekly_remaining_percent: Some(170),
            ..Default::default()
        };
        let mut pending = true;
        let mut error = None;
        assert!(finish_quota_snapshot(
            Some(updated),
            false,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(!pending);
        assert_eq!(quota.account_count, Some(2));
        assert_eq!(quota.weekly_remaining_percent, Some(170));
        assert_eq!(error, None);
    }

    #[test]
    fn automatic_quota_failure_keeps_cache_without_manual_failure_message() {
        let mut quota = QuotaResponse {
            account_count: Some(3),
            weekly_remaining_percent: Some(270),
            ..Default::default()
        };
        let mut pending = false;
        let mut error = None;
        assert!(finish_quota_snapshot(
            None,
            false,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(!pending);
        assert_eq!(quota.account_count, Some(3));
        assert_eq!(quota.weekly_remaining_percent, Some(270));
        assert_eq!(error, None);
        pending = true;
        assert!(finish_quota_snapshot(
            None,
            false,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(!pending);
        assert_eq!(quota.account_count, Some(3));
        assert_eq!(error, Some("refreshFailed"));
    }

    #[test]
    fn current_quota_failure_preserves_more_specific_partial_error() {
        let mut quota = QuotaResponse::empty_pool();
        let mut pending = true;
        let mut error = Some("refreshPartial");
        assert!(finish_quota_snapshot(
            None,
            false,
            &mut quota,
            &mut pending,
            &mut error
        ));
        assert!(!pending);
        assert_eq!(error, Some("refreshPartial"));
    }

    #[test]
    fn mixed_pool_refreshes_codex_accounts_once_and_counts_every_member() {
        let codex = CodexAccount::new(
            "oauth".into(),
            "a@example.test".into(),
            CodexTokens {
                access_token: "test".into(),
                id_token: "test".into(),
                refresh_token: None,
            },
        );
        let provider = CodexAccount::new_api_key(
            "provider".into(),
            "p@example.test".into(),
            String::new(),
            CodexApiProviderMode::Custom,
            None,
            Some("custom".into()),
            None,
            vec![],
        );
        let targets = collect_api_service_quota_targets(&[codex.clone(), provider, codex]);
        assert_eq!(targets.codex_ids, vec!["oauth"]);
        assert_eq!(targets.existing_account_count, 2);
    }
}
