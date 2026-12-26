//! Commands of the unified proxy: read, preview, turn on, turn off, and sync again after a proxy resource changed.
//!
//! Only a reference and a snapshot are stored and account files are not rewritten. Accounts without their own
//! binding use the unified proxy; an account's own binding always wins.
use crate::modules::codex_proxy_catalog as catalog;
use crate::modules::codex_unified_proxy::{self as unified, Reference};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static APPLY_LOCK: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedProxyView {
    mode: String,
    binding: Option<serde_json::Value>,
    eligible_account_ids: Vec<String>,
    independent_account_ids: Vec<String>,
    disabled_account_ids: Vec<String>,
    stale_error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedProxyPreview {
    binding: serde_json::Value,
    eligible_account_ids: Vec<String>,
    independent_account_ids: Vec<String>,
    disabled_account_ids: Vec<String>,
}

/// Usable accounts and those with their own binding. Reading accounts hits the disk, so keep it off the async thread.
async fn account_totals() -> Result<(Vec<String>, Vec<String>, Vec<String>), String> {
    crate::modules::codex_proxy_targets::account_totals().await
}

async fn current_view() -> Result<UnifiedProxyView, String> {
    let state = unified::ensure_loaded().await?;
    let (eligible_account_ids, independent_account_ids, disabled_account_ids) = account_totals().await?;
    Ok(UnifiedProxyView {
        mode: state.mode,
        binding: state.snapshot.as_deref().and_then(crate::modules::codex_proxy_catalog_binding::summary),
        eligible_account_ids,
        independent_account_ids,
        disabled_account_ids,
        stale_error: state.stale_error,
    })
}

#[tauri::command]
pub async fn codex_unified_proxy_get() -> Result<UnifiedProxyView, String> {
    current_view().await
}

#[tauri::command]
pub async fn codex_unified_proxy_preview(
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
    group_id: Option<String>,
) -> Result<UnifiedProxyPreview, String> {
    let _guard = catalog::SourceGuard::new(source_id.clone())?;
    let snapshot =
        catalog::snapshot_with_group(source_id, item_id, selections, group_id).await?;
    let binding = crate::modules::codex_proxy_catalog_binding::summary(&snapshot)
        .ok_or_else(|| "UNIFIED_PROXY_STALE".to_string())?;
    let (eligible_account_ids, independent_account_ids, disabled_account_ids) = account_totals().await?;
    Ok(UnifiedProxyPreview {
        binding,
        eligible_account_ids,
        independent_account_ids,
        disabled_account_ids,
    })
}

#[tauri::command]
pub async fn codex_unified_proxy_apply(
    source_id: String,
    item_id: String,
    selections: BTreeMap<String, String>,
    group_id: Option<String>,
) -> Result<UnifiedProxyView, String> {
    crate::modules::codex_proxy_engine_preflight::require().await?;
    let _apply = APPLY_LOCK.try_lock().map_err(|_| "UNIFIED_PROXY_BUSY")?;
    let _guard = catalog::SourceGuard::new(source_id.clone())?;
    let snapshot = catalog::snapshot_with_group(
        source_id.clone(),
        item_id.clone(),
        selections.clone(),
        group_id.clone(),
    )
    .await?;
    // Snapshot validation is local. Egress probes remain an explicit action and
    // cannot veto an otherwise valid shared-exit configuration.
    let decoded = crate::modules::codex_proxy_catalog_binding::decode(&snapshot)
        .map_err(|_| "UNIFIED_PROXY_STALE".to_string())?;
    let reference = Reference {
        source_id: decoded.source_id,
        source_name: decoded.source_name,
        item_id,
        group_id,
        name: decoded.name,
        selections,
    };
    tauri::async_runtime::spawn_blocking(move || unified::enable(reference, snapshot))
        .await
        .map_err(|_| "UNIFIED_PROXY_FAILED".to_string())??;
    crate::modules::codex_proxy_runtime::spawn_reload_after_unified_change();
    current_view().await
}

#[tauri::command]
pub async fn codex_unified_proxy_disable() -> Result<UnifiedProxyView, String> {
    let _apply = APPLY_LOCK.try_lock().map_err(|_| "UNIFIED_PROXY_BUSY")?;
    tauri::async_runtime::spawn_blocking(unified::disable)
        .await
        .map_err(|_| "UNIFIED_PROXY_FAILED".to_string())??;
    crate::modules::codex_proxy_runtime::spawn_reload_after_unified_change();
    current_view().await
}
