fn request_ordered_account_ids(
    collection: &CodexLocalAccessCollection,
    scoped_account_ids: &[String],
    strategy: CodexLocalAccessRoutingStrategy,
    start: usize,
    priority_account_ids: &[String],
) -> Vec<String> {
    let ordered = if strategy == CodexLocalAccessRoutingStrategy::Custom {
        let scoped: HashSet<&str> = scoped_account_ids.iter().map(String::as_str).collect();
        collection
            .account_ids
            .iter()
            .filter(|account_id| scoped.contains(account_id.as_str()))
            .cloned()
            .collect()
    } else {
        build_ordered_account_ids(scoped_account_ids, start, None)
    };
    prioritize_account_ids(ordered, priority_account_ids)
}

fn allocate_random_local_port(bind_host: &str) -> Result<u16, String> {
    allocate_random_local_port_excluding(bind_host, None)
}

fn allocate_random_local_port_excluding(
    bind_host: &str,
    excluded_port: Option<u16>,
) -> Result<u16, String> {
    let listener =
        StdTcpListener::bind((bind_host, 0)).map_err(|e| format!("Không cấp được cổng cho dịch vụ trên máy: {}", e))?;
    let port = listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("Không đọc được cổng của dịch vụ trên máy: {}", e))?;
    if Some(port) == excluded_port {
        // Keep the first listener alive while the OS chooses a different port.
        let replacement = allocate_random_local_port(bind_host);
        drop(listener);
        return replacement;
    }
    Ok(port)
}

fn configured_initial_local_access_port() -> Option<u16> {
    if let Ok(raw) = std::env::var(CODEX_LOCAL_ACCESS_API_PORT_ENV) {
        if let Ok(port) = raw.trim().parse::<u16>() {
            if port > 0 {
                return Some(port);
            }
        }
    }

    if account::is_dev_profile() {
        return Some(CODEX_LOCAL_ACCESS_DEV_DEFAULT_PORT);
    }

    None
}

fn allocate_initial_local_port(bind_host: &str) -> Result<u16, String> {
    configured_initial_local_access_port()
        .map(Ok)
        .unwrap_or_else(|| allocate_random_local_port(bind_host))
}

fn load_collection_from_disk() -> Result<Option<CodexLocalAccessCollection>, String> {
    let path = local_access_file_path()?;
    load_collection_from_path(&path)
}

fn load_collection_from_path(path: &Path) -> Result<Option<CodexLocalAccessCollection>, String> {
    if !path.exists() {
        return Ok(None);
    }

    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("Không đọc được cấu hình dịch vụ trên máy: {}", e))?;
    match serde_json::from_str::<CodexLocalAccessCollection>(&content) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(error) => {
            match crate::modules::atomic_write::quarantine_file(&path, "invalid-json") {
                Ok(Some(backup_path)) => logger::log_codex_api_warn(&format!(
                    "Cấu hình dịch vụ trên máy bị hỏng, đã tách riêng và dùng cấu hình mặc định (tắt): path={}, backup={}, error={}",
                    path.display(),
                    backup_path.display(),
                    error
                )),
                Ok(None) => logger::log_codex_api_warn(&format!(
                    "Cấu hình dịch vụ trên máy bị hỏng và tệp không còn, dùng cấu hình mặc định (tắt): path={}, error={}",
                    path.display(),
                    error
                )),
                Err(backup_error) => logger::log_codex_api_warn(&format!(
                    "Cấu hình dịch vụ trên máy bị hỏng và không tách riêng được, dùng cấu hình mặc định (tắt): path={}, parse_error={}, backup_error={}",
                    path.display(),
                    error,
                    backup_error
                )),
            }
            Ok(None)
        }
    }
}

fn load_collection_for_runtime_from_path(
    path: &Path,
) -> Result<Option<CodexLocalAccessCollection>, String> {
    let Some(parsed) = load_collection_from_path(path)? else {
        return Ok(None);
    };
    if !parsed.native_gateway_default_migrated
        || parsed.gateway_mode != CodexLocalAccessGatewayMode::Native
    {
        // Only cold runtime initialization may migrate. Catalog and import reads
        // must not modify the configuration underlying their revision snapshots.
        return migrate_native_gateway_default_on_disk(path).map(Some);
    }
    Ok(Some(parsed))
}

fn migrate_native_gateway_default_on_disk(
    path: &Path,
) -> Result<CodexLocalAccessCollection, String> {
    let mut loaded = None;
    update_string_atomic(path, |current| {
        let current = current.ok_or_else(|| "API service configuration is missing".to_string())?;
        let collection: CodexLocalAccessCollection =
            serde_json::from_str(current).map_err(|error| error.to_string())?;
        let content = if !collection.native_gateway_default_migrated
            || collection.gateway_mode != CodexLocalAccessGatewayMode::Native
        {
            native_patch_mode(current, CodexLocalAccessGatewayMode::Native)?
        } else {
            current.to_string()
        };
        loaded = Some(serde_json::from_str(&content).map_err(|error| error.to_string())?);
        Ok(content)
    })?;
    loaded.ok_or_else(|| "API service configuration is missing".to_string())
}

fn save_collection_to_disk(collection: &CodexLocalAccessCollection) -> Result<(), String> {
    let path = local_access_file_path()?;
    save_collection_to_path(&path, collection)
}

fn save_collection_to_path(
    path: &Path,
    collection: &CodexLocalAccessCollection,
) -> Result<(), String> {
    update_string_atomic(path, |current| {
        let mut next = collection.clone();
        next.gateway_mode = CodexLocalAccessGatewayMode::Native;
        next.native_gateway_default_migrated = true;
        next.image_generation_main_model =
            normalize_image_generation_main_model(next.image_generation_main_model.clone())
                .unwrap_or(None);
        if let Some(current) = current {
            // Background statistics and unrelated settings may hold an older snapshot.
            // Explicit body-recording choices must survive every full collection write.
            match serde_json::from_str::<Value>(current) {
                Ok(current) => {
                    if next.account_pool_revision
                        < current.get("accountPoolRevision").and_then(Value::as_u64).unwrap_or(0)
                    {
                        return Err("Nhóm tài khoản vừa được cập nhật, hãy thử lại".into());
                    }
                    if next.chatgpt_plan_service_revision
                        < current
                            .get("chatgptPlanServiceRevision")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    {
                        return Err("CHATGPT_PLAN_SERVICE_CHANGED".to_string());
                    }
                    // Only membership transactions resume a paused member. A
                    // settings snapshot may remove it explicitly but cannot resume it.
                    if let Some(paused) = current.get("pausedAccountIds") {
                        let paused: Vec<String> = serde_json::from_value(paused.clone())
                            .map_err(|_| "CHATGPT_PLAN_STORAGE_FAILED")?;
                        next.paused_account_ids = paused
                            .into_iter()
                            .filter(|id| next.account_ids.contains(id))
                            .collect();
                    }
                    if let Some(fingerprints) = current.get("serviceAccountIdentityFingerprints") {
                        next.service_account_identity_fingerprints =
                            serde_json::from_value(fingerprints.clone())
                                .map_err(|_| "CHATGPT_PLAN_STORAGE_FAILED")?;
                        next.service_account_identity_fingerprints
                            .retain(|id, _| next.account_ids.contains(id));
                    }
                    if let Some(bindings) = current.get("officialAccountBindings") {
                        next.official_account_bindings =
                            serde_json::from_value(bindings.clone())
                                .map_err(|_| "CHATGPT_PLAN_STORAGE_FAILED")?;
                        next.official_account_bindings
                            .retain(|id, _| next.account_ids.contains(id));
                    }
                    if let Some(origins) = current.get("officialAccountSourceIds") {
                        next.official_account_source_ids = serde_json::from_value(origins.clone())
                            .map_err(|_| "CHATGPT_PLAN_STORAGE_FAILED")?;
                    }
                    // A stale pre-upgrade snapshot must not clear the migration marker.
                    next.native_gateway_default_migrated |= current
                        .get("nativeGatewayDefaultMigrated")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    // Stale settings and statistics must never restore the retired engine.
                    next.gateway_mode = CodexLocalAccessGatewayMode::Native;
                    next.native_gateway_default_migrated = true;
                    // Ordinary full-snapshot writers do not own the image model directory.
                    // The dedicated field transaction alone can add/delete/restore a model.
                    if current.get("imageGenerationModels").is_some() {
                        let latest: CodexLocalAccessCollection =
                            serde_json::from_value(current.clone())
                                .map_err(|error| format!("Không đọc được danh mục mô hình tạo ảnh mới nhất: {}", error))?;
                        copy_image_model_catalog_fields(&mut next, &latest);
                    }
                    // Only the dedicated image settings transaction changes this field.
                    // Normalize the newest disk value, not an older stats snapshot.
                    next.image_generation_main_model = normalize_image_generation_main_model(
                        current
                            .get("imageGenerationMainModel")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    )
                    .unwrap_or(None);
                    next.request_payload_logging = current
                        .get("requestPayloadLogging")
                        .and_then(Value::as_bool)
                        .unwrap_or_else(|| REQUEST_PAYLOAD_LOGGING_ENABLED.load(Ordering::SeqCst));
                    // Capability declarations have a dedicated field transaction too.
                    // Keep the latest choice, while pruning references removed by this write.
                    if let Some(config) = current.get("capabilityFallback") {
                        next.capability_fallback = serde_json::from_value(config.clone())
                            .map_err(|_| "CAPABILITY_FALLBACK_STORAGE".to_string())?;
                        prune_capability_fallback_references(&mut next);
                    }
                    if let Some(config) = current.get("multiAgent") {
                        next.multi_agent = serde_json::from_value(config.clone())
                            .map_err(|_| "MULTI_AGENT_STORAGE".to_string())?;
                        prune_multi_agent_references(&mut next);
                    }
                    next.account_quota_floors = current.get("accountQuotaFloors").cloned()
                        .map(serde_json::from_value).transpose().map_err(|error| error.to_string())?
                        .unwrap_or_default();
                    prune_account_quota_floors(&mut next);
                    next.account_speeds = current.get("accountSpeeds").cloned()
                        .map(serde_json::from_value).transpose().map_err(|error| error.to_string())?
                        .unwrap_or_default();
                    prune_account_speeds(&mut next);
                    next.account_concurrency_limits = current.get("accountConcurrencyLimits").cloned()
                        .map(serde_json::from_value).transpose().map_err(|error| error.to_string())?
                        .unwrap_or_default();
                    prune_account_concurrency_limits(&mut next);
                    if let Some(updated_at) = current.get("updatedAt").and_then(Value::as_i64) {
                        next.updated_at = next.updated_at.max(updated_at);
                    }
                    let previous_keys = current.get("apiKeys").and_then(Value::as_array)
                        .map(|keys| keys.iter().map(|value| serde_json::from_value::<CodexLocalAccessApiKey>(value.clone())
                            .map_err(|error| format!("Cannot preserve API key accounting: {error}"))).collect::<Result<Vec<_>, _>>())
                        .transpose()?.unwrap_or_default();
                    for key in &mut next.api_keys {
                        if let Some(previous) = previous_keys.iter().find(|value| value.id == key.id) {
                            key.token_used = key.token_used.max(previous.token_used);
                            merge_key_budget_usage(&mut key.budget_usage, &previous.budget_usage);
                            if previous.updated_at > key.updated_at { key.budget = previous.budget.clone(); }
                        }
                    }
                }
                Err(error) => {
                    // Keep the existing recovery path for damaged files. With no readable
                    // choice, use the last published setting (off before initial loading).
                    next.request_payload_logging =
                        REQUEST_PAYLOAD_LOGGING_ENABLED.load(Ordering::SeqCst);
                    logger::log_codex_api_warn(&format!(
                        "Cấu hình dịch vụ trên máy bị hỏng, đã lưu phần dùng được và giữ cài đặt ghi nội dung đang chạy: line={}, column={}",
                        error.line(), error.column()
                    ));
                }
            }
        }
        // Validate the final snapshot after preserving the engine's current
        // disk choice. This also closes joining-vs-engine-switch races.
        enforce_chatgpt_plan_image_policy(&mut next, &[]);
        native_validate_chatgpt_plan_mode(&next, next.gateway_mode)?;
        serde_json::to_string_pretty(&next)
            .map_err(|error| format!("Không chuyển được cấu hình dịch vụ trên máy sang JSON: {error}"))
    })
}

fn normalize_stats_metadata(stats: &mut CodexLocalAccessStats) {
    let now = now_ms();
    if stats.since <= 0 {
        stats.since = now;
    }
    if stats.updated_at <= 0 {
        stats.updated_at = stats.since;
    }
    sort_stats_rows(stats);
}

fn sort_stats_rows(stats: &mut CodexLocalAccessStats) {
    sort_usage_accounts(&mut stats.accounts);
    sort_usage_models(&mut stats.models);
    sort_usage_api_keys(&mut stats.api_keys);
    for window in [&mut stats.daily, &mut stats.weekly, &mut stats.monthly] {
        sort_usage_accounts(&mut window.accounts);
        sort_usage_models(&mut window.models);
        sort_usage_api_keys(&mut window.api_keys);
    }
}

fn stats_snapshot_without_events(stats: &CodexLocalAccessStats) -> CodexLocalAccessStats {
    CodexLocalAccessStats {
        since: stats.since,
        updated_at: stats.updated_at,
        totals: stats.totals.clone(),
        accounts: stats.accounts.clone(),
        models: stats.models.clone(),
        api_keys: stats.api_keys.clone(),
        daily: stats.daily.clone(),
        weekly: stats.weekly.clone(),
        monthly: stats.monthly.clone(),
        events: Vec::new(),
    }
}

fn invalid_stats_backup_path(path: &Path) -> PathBuf {
    let timestamp = chrono::Utc::now().timestamp_millis();
    let file_name = path
        .file_name()
        .and_then(|item| item.to_str())
        .unwrap_or(CODEX_LOCAL_ACCESS_STATS_FILE);
    path.with_file_name(format!("{}.invalid-{}", file_name, timestamp))
}

fn recover_invalid_stats_file(
    path: &Path,
    parse_error: &serde_json::Error,
) -> CodexLocalAccessStats {
    let empty = empty_stats_snapshot();
    let backup_path = invalid_stats_backup_path(path);
    match std::fs::rename(path, &backup_path) {
        Ok(()) => {
            logger::log_codex_api_warn(&format!(
                "Tệp thống kê Dịch vụ API bị hỏng, đã tách riêng và tạo thống kê trống: path={}, backup={}, error={}",
                path.display(),
                backup_path.display(),
                parse_error
            ));
        }
        Err(rename_error) => {
            logger::log_codex_api_warn(&format!(
                "Tệp thống kê Dịch vụ API bị hỏng và không tách riêng được, thử tạo lại trực tiếp: path={}, backup={}, parse_error={}, rename_error={}",
                path.display(),
                backup_path.display(),
                parse_error,
                rename_error
            ));
            match serde_json::to_string_pretty(&empty) {
                Ok(content) => {
                    if let Err(write_error) = write_string_atomic(path, &content) {
                        logger::log_codex_api_warn(&format!(
                            "Không tạo lại được tệp thống kê Dịch vụ API, lần chạy này dùng thống kê trống: path={}, error={}",
                            path.display(),
                            write_error
                        ));
                    }
                }
                Err(serialize_error) => {
                    logger::log_codex_api_warn(&format!(
                        "Không chuyển được thống kê trống của Dịch vụ API sang JSON, lần chạy này dùng thống kê trống trong bộ nhớ: path={}, error={}",
                        path.display(),
                        serialize_error
                    ));
                }
            }
        }
    }
    empty
}

fn load_stats_snapshot_from_disk() -> Result<CodexLocalAccessStats, String> {
    let path = local_access_stats_file_path()?;
    if path.exists() {
        let content =
            std::fs::read_to_string(&path).map_err(|e| format!("Không đọc được thống kê Dịch vụ API: {}", e))?;
        match serde_json::from_str::<CodexLocalAccessStats>(&content) {
            Ok(parsed) => Ok(parsed),
            Err(error) => Ok(recover_invalid_stats_file(&path, &error)),
        }
    } else {
        Ok(empty_stats_snapshot())
    }
}

fn load_stats_from_disk() -> Result<CodexLocalAccessStats, String> {
    let mut parsed = load_stats_snapshot_from_disk()?;
    let json_events = std::mem::take(&mut parsed.events);
    let request_logs_schema_state = match inspect_request_logs_schema_state() {
        Ok(state) => state,
        Err(error) => {
            logger::log_codex_api_warn(&format!(
                "Không kiểm tra được cấu trúc nhật ký Dịch vụ API, xử lý như bản cũ chờ chuyển: {}",
                error
            ));
            RequestLogsSchemaState::MissingTable
        }
    };
    let bootstrap_without_service_tier = matches!(
        request_logs_schema_state,
        RequestLogsSchemaState::MissingTable
    ) && !json_events.is_empty();
    if let Err(error) =
        migrate_local_access_json_events(&json_events, !bootstrap_without_service_tier)
    {
        logger::log_codex_api_warn(&format!(
            "Không chuyển được nhật ký yêu cầu Dịch vụ API, tiếp tục dùng sự kiện gần đây trong bản chụp thống kê: {}",
            error
        ));
    }
    let now = now_ms();
    let (_, week_since, month_since) = local_calendar_window_starts(now);
    let retention_since = week_since.min(month_since);
    match load_stats_windows_and_recent_events(now) {
        Ok((daily, weekly, monthly, recent_events)) => {
            parsed.daily = daily;
            parsed.weekly = weekly;
            parsed.monthly = monthly;
            parsed.events = recent_events;
        }
        Err(error) => {
            logger::log_codex_api_warn(&format!(
                "Không đọc được nhật ký yêu cầu Dịch vụ API, tiếp tục dùng sự kiện gần đây trong bản chụp thống kê: {}",
                error
            ));
            let (day_since, week_since, month_since) = local_calendar_window_starts(now);
            parsed.daily = empty_stats_window(day_since, now);
            parsed.weekly = empty_stats_window(week_since, now);
            parsed.monthly = empty_stats_window(month_since, now);
            parsed.events.clear();
            for event in json_events
                .into_iter()
                .filter(|event| event.timestamp >= retention_since)
            {
                apply_snapshot_usage_event_to_current_windows(&mut parsed, event, now);
            }
        }
    }
    normalize_stats_metadata(&mut parsed);
    Ok(parsed)
}

fn collection_content_fingerprint(
    collection: &CodexLocalAccessCollection,
) -> Result<Vec<u8>, String> {
    // Stable byte identity for CAS: any concurrent user edit must change the fingerprint.
    let mut value = serde_json::to_value(collection)
        .map_err(|error| format!("Không tạo được dấu nhận dạng cấu hình Dịch vụ API: {}", error))?;
    // HashMap iteration order changes when the same disk snapshot is decoded.
    value.sort_all_objects();
    serde_json::to_vec(&value)
        .map_err(|error| format!("Không tạo được dấu nhận dạng cấu hình Dịch vụ API: {}", error))
}

fn collection_disk_snapshot_for_cas(
    runtime_fingerprint: &[u8],
) -> Result<Option<(PathBuf, [u8; 32])>, String> {
    let path = local_access_file_path()?;
    let content = match std::fs::read(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Không đọc được bản chụp CAS của cấu hình Dịch vụ API: path={}, error={}",
                path.display(),
                error
            ));
        }
    };
    let disk_collection =
        serde_json::from_slice::<CodexLocalAccessCollection>(&content).map_err(|error| {
            format!(
                "Bản chụp CAS của cấu hình Dịch vụ API bị hỏng: path={}, error={}",
                path.display(),
                error
            )
        })?;
    if collection_content_fingerprint(&disk_collection)? != runtime_fingerprint {
        return Ok(None);
    }
    Ok(Some((path, Sha256::digest(&content).into())))
}

/// Background membership prune. Never writes a stale clone over a newer collection:
/// sanitize against a snapshot, then commit only if runtime still matches that snapshot.
fn run_collection_account_sanitize_once() -> Result<bool, String> {
    const MAX_CAS_RETRIES: u32 = 8;

    for attempt in 0..MAX_CAS_RETRIES {
        let base = {
            let runtime = gateway_runtime().blocking_lock();
            if !runtime.loaded {
                return Ok(false);
            }
            match runtime.collection.clone() {
                Some(collection) => collection,
                None => return Ok(false),
            }
        };
        let base_fingerprint = collection_content_fingerprint(&base)?;
        let Some((collection_path, expected_disk_hash)) =
            collection_disk_snapshot_for_cas(&base_fingerprint)?
        else {
            logger::log_codex_api_info(&format!(
                "Dọn tài khoản nền của Dịch vụ API: cấu hình trên đĩa đang được cập nhật, đọc lại bản chụp: attempt={}",
                attempt + 1
            ));
            std::thread::sleep(std::time::Duration::from_millis(5));
            continue;
        };

        // Refresh the account snapshot on every retry. If a concurrent account import/delete
        // also changes collection membership, the next CAS round must not reuse stale accounts.
        let accounts = codex_account::list_accounts_checked()?;

        let mut next = base;
        let (changed, _) = sanitize_collection_with_accounts(&mut next, &accounts)?;
        if !changed {
            let mut runtime = gateway_runtime().blocking_lock();
            sync_runtime_quota_cooldowns(&mut runtime, &accounts, now_ms());
            return Ok(true);
        }
        next.updated_at = now_ms();
        let next_content = serde_json::to_string_pretty(&next)
            .map_err(|error| format!("Không chuyển được cấu hình dọn nền của Dịch vụ API sang JSON: {}", error))?;

        // Double CAS: runtime fingerprint catches already-published mutations; the disk hash
        // catches a mutation that has persisted but has not published its runtime state yet.
        let committed = {
            let mut runtime = gateway_runtime().blocking_lock();
            if !runtime.loaded {
                return Ok(false);
            }
            let Some(current) = runtime.collection.as_ref() else {
                return Ok(false);
            };
            if collection_content_fingerprint(current)? != base_fingerprint {
                logger::log_codex_api_info(&format!(
                    "Dọn tài khoản nền của Dịch vụ API: cấu hình đã đổi, bỏ bản chụp cũ và thử lại: attempt={}",
                    attempt + 1
                ));
                false
            } else {
                let written = write_string_atomic_if_hash_matches(
                    &collection_path,
                    expected_disk_hash,
                    || Ok(next_content),
                )?;
                if written {
                    sync_runtime_collection(&mut runtime, next);
                }
                written
            }
        };
        if committed {
            return Ok(true);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    Err(format!(
        "Dọn tài khoản nền của Dịch vụ API vẫn xung đột với cấu hình người dùng sau {} lần thử CAS",
        MAX_CAS_RETRIES
    ))
}

fn ensure_collection_account_sanitize_started() {
    if GATEWAY_COLLECTION_ACCOUNT_SANITIZE_COMPLETED.load(Ordering::SeqCst) {
        return;
    }
    if GATEWAY_COLLECTION_ACCOUNT_SANITIZE_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let result =
            tauri::async_runtime::spawn_blocking(run_collection_account_sanitize_once).await;
        match result {
            Ok(Ok(true)) => {
                GATEWAY_COLLECTION_ACCOUNT_SANITIZE_COMPLETED.store(true, Ordering::SeqCst);
            }
            Ok(Ok(false)) => {
                // Runtime not ready yet — leave COMPLETED clear so the next state read retries.
            }
            Ok(Err(error)) => logger::log_codex_api_warn(&format!(
                "Dọn tài khoản nền của Dịch vụ API thất bại, sẽ thử lại ở lần đọc trạng thái sau: {}",
                error
            )),
            Err(error) => logger::log_codex_api_warn(&format!(
                "Việc dọn tài khoản nền của Dịch vụ API bị lỗi, sẽ thử lại ở lần đọc trạng thái sau: {}",
                error
            )),
        }
        GATEWAY_COLLECTION_ACCOUNT_SANITIZE_RUNNING.store(false, Ordering::SeqCst);
    });
}

fn replace_stats_window_if_more_complete(
    current: &mut CodexLocalAccessStatsWindow,
    candidate: CodexLocalAccessStatsWindow,
) {
    if candidate.since != current.since {
        return;
    }
    let candidate_count = candidate.totals.request_count;
    let current_count = current.totals.request_count;
    if candidate_count > current_count
        || (candidate_count == current_count && candidate.updated_at >= current.updated_at)
    {
        *current = candidate;
    }
}

fn ensure_stats_maintenance_started() {
    ensure_request_log_error_maintenance_started();
    ensure_remote_analytics_started();
    if GATEWAY_STATS_MAINTENANCE_COMPLETED.load(Ordering::SeqCst) {
        return;
    }
    if GATEWAY_STATS_MAINTENANCE_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let baseline_revision = {
            let runtime = gateway_runtime().lock().await;
            runtime.stats_revision
        };
        let result = tauri::async_runtime::spawn_blocking(load_stats_from_disk).await;
        match result {
            Ok(Ok(mut maintained)) => {
                let mut runtime = gateway_runtime().lock().await;
                if runtime.loaded && runtime.stats_revision == baseline_revision {
                    // Merge only the bounded recent event list with live events. The windows
                    // have already been aggregated while streaming SQLite rows and must not be
                    // recomputed from the bounded list.
                    let mut events_by_key = maintained
                        .events
                        .drain(..)
                        .map(|event| (local_access_log_event_key(&event), event))
                        .collect::<HashMap<_, _>>();
                    for event in runtime.stats.events.iter().cloned() {
                        let key = local_access_log_event_key(&event);
                        events_by_key.insert(key, event);
                    }
                    maintained.events = events_by_key.into_values().collect();
                    maintained.events.sort_by_key(|event| event.timestamp);
                    if maintained.events.len() > STATE_RECENT_USAGE_EVENT_LIMIT {
                        let remove_count = maintained.events.len() - STATE_RECENT_USAGE_EVENT_LIMIT;
                        maintained.events.drain(..remove_count);
                    }
                    sort_stats_rows(&mut maintained);

                    // Keep runtime top-level lifetime aggregates (they include live traffic).
                    // Only backfill account/model/api_key rows that runtime never saw.
                    merge_missing_usage_accounts(&mut runtime.stats.accounts, &maintained.accounts);
                    merge_missing_usage_models(&mut runtime.stats.models, &maintained.models);
                    merge_missing_usage_api_keys(&mut runtime.stats.api_keys, &maintained.api_keys);
                    sort_usage_accounts(&mut runtime.stats.accounts);
                    sort_usage_models(&mut runtime.stats.models);
                    sort_usage_api_keys(&mut runtime.stats.api_keys);

                    runtime.stats.events = maintained.events;
                    replace_stats_window_if_more_complete(
                        &mut runtime.stats.daily,
                        maintained.daily,
                    );
                    replace_stats_window_if_more_complete(
                        &mut runtime.stats.weekly,
                        maintained.weekly,
                    );
                    replace_stats_window_if_more_complete(
                        &mut runtime.stats.monthly,
                        maintained.monthly,
                    );
                    runtime.stats.updated_at = runtime.stats.updated_at.max(maintained.updated_at);
                    if runtime.stats.since <= 0 {
                        runtime.stats.since = maintained.since;
                    } else if maintained.since > 0 {
                        runtime.stats.since = runtime.stats.since.min(maintained.since);
                    }
                } else if runtime.loaded {
                    logger::log_codex_api_info(
                        "Trạng thái đã đổi trong lúc bảo trì thống kê Dịch vụ API, giữ thống kê hiện tại để không ghi đè số mới",
                    );
                }
                GATEWAY_STATS_MAINTENANCE_COMPLETED.store(true, Ordering::SeqCst);
            }
            Ok(Err(error)) => logger::log_codex_api_warn(&format!(
                "Bảo trì thống kê Dịch vụ API thất bại, sẽ thử lại ở lần đọc trạng thái sau: {}",
                error
            )),
            Err(error) => logger::log_codex_api_warn(&format!(
                "Việc bảo trì thống kê Dịch vụ API bị lỗi, sẽ thử lại ở lần đọc trạng thái sau: {}",
                error
            )),
        }
        GATEWAY_STATS_MAINTENANCE_RUNNING.store(false, Ordering::SeqCst);
    });
}

fn save_stats_to_disk(stats: &CodexLocalAccessStats) -> Result<(), String> {
    let path = local_access_stats_file_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục thống kê Dịch vụ API: {}", e))?;
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct StatsSnapshotWithoutEvents<'a> {
        since: i64,
        updated_at: i64,
        totals: &'a CodexLocalAccessUsageStats,
        accounts: &'a [CodexLocalAccessAccountStats],
        models: &'a [CodexLocalAccessModelStats],
        api_keys: &'a [CodexLocalAccessApiKeyStats],
        daily: &'a CodexLocalAccessStatsWindow,
        weekly: &'a CodexLocalAccessStatsWindow,
        monthly: &'a CodexLocalAccessStatsWindow,
        events: &'a [CodexLocalAccessUsageEvent],
    }

    let snapshot = StatsSnapshotWithoutEvents {
        since: stats.since,
        updated_at: stats.updated_at,
        totals: &stats.totals,
        accounts: &stats.accounts,
        models: &stats.models,
        api_keys: &stats.api_keys,
        daily: &stats.daily,
        weekly: &stats.weekly,
        monthly: &stats.monthly,
        events: &[],
    };
    let content = serde_json::to_string_pretty(&snapshot)
        .map_err(|e| format!("Không chuyển được thống kê Dịch vụ API sang JSON: {}", e))?;
    write_string_atomic(&path, &content)
}

fn prune_runtime_routing_state(runtime: &mut GatewayRuntime, now: i64) {
    let session_affinity_ttl_ms = runtime
        .collection
        .as_ref()
        .map(|collection| {
            collection
                .session_affinity_ttl_ms
                .clamp(SESSION_AFFINITY_TTL_MIN_MS, SESSION_AFFINITY_TTL_MAX_MS)
        })
        .unwrap_or(DEFAULT_SESSION_AFFINITY_TTL_MS);
    runtime.response_affinity.retain(|key, binding| {
        let ttl_ms = if key.starts_with("session:") {
            session_affinity_ttl_ms
        } else {
            RESPONSE_AFFINITY_TTL_MS
        };
        now.saturating_sub(binding.updated_at_ms) <= ttl_ms
    });
    runtime
        .model_cooldowns
        .retain(|_, cooldown| cooldown.next_retry_at_ms > now);
    runtime
        .recovery_suppressed_accounts
        .retain(|_, suppressed_until_ms| *suppressed_until_ms > now);

    if runtime.response_affinity.len() <= MAX_RESPONSE_AFFINITY_BINDINGS {
        return;
    }

    let mut bindings: Vec<(String, i64)> = runtime
        .response_affinity
        .iter()
        .map(|(response_id, binding)| (response_id.clone(), binding.updated_at_ms))
        .collect();
    bindings.sort_by_key(|(_, updated_at_ms)| *updated_at_ms);

    let remove_count = runtime
        .response_affinity
        .len()
        .saturating_sub(MAX_RESPONSE_AFFINITY_BINDINGS);
    for (response_id, _) in bindings.into_iter().take(remove_count) {
        runtime.response_affinity.remove(&response_id);
    }
}

fn extract_body_string_path(value: &Value, path: &[&str]) -> Option<String> {
    let mut cursor = value;
    for key in path {
        cursor = cursor.get(*key)?;
    }
    cursor
        .as_str()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
}

fn extract_session_affinity_key(request: &ParsedRequest) -> Option<String> {
    for header in [
        "session-id",
        "session_id",
        "x-session-id",
        "thread-id",
        "x-client-request-id",
        "x-amp-thread-id",
    ] {
        if let Some(value) = request
            .headers
            .get(header)
            .map(String::as_str)
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            return Some(format!("{}={}", header, value));
        }
    }

    let body = parse_request_body_json(&request.body)?;
    extract_body_string_path(&body, &["metadata", "user_id"])
        .or_else(|| extract_body_string_path(&body, &["conversation_id"]))
        .or_else(|| extract_body_string_path(&body, &["thread_id"]))
        .map(|value| format!("body={}", value))
}

fn header_value<'a>(headers: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    headers
        .get(&name.to_ascii_lowercase())
        .map(String::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn stable_uuid_from_text(value: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(value.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

fn stable_prompt_cache_key(api_key: &ResolvedLocalApiKey) -> String {
    stable_uuid_from_text(&format!("agtools:codex:prompt-cache:{}", api_key.id))
}

fn stable_codex_installation_id(api_key: &ResolvedLocalApiKey) -> String {
    stable_uuid_from_text(&format!("agtools:codex:installation:{}", api_key.id))
}

fn stable_codex_turn_id(api_key: &ResolvedLocalApiKey, session_id: &str) -> String {
    stable_uuid_from_text(&format!("agtools:codex:turn:{}:{}", api_key.id, session_id))
}

fn extract_prompt_cache_key_from_value(value: &Value) -> Option<String> {
    value
        .get("prompt_cache_key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn resolve_prompt_cache_key(
    headers: &HashMap<String, String>,
    body_value: Option<&Value>,
    api_key: &ResolvedLocalApiKey,
) -> String {
    body_value
        .and_then(extract_prompt_cache_key_from_value)
        .or_else(|| header_value(headers, "session-id").map(str::to_string))
        .or_else(|| header_value(headers, "session_id").map(str::to_string))
        .unwrap_or_else(|| stable_prompt_cache_key(api_key))
}

pub(crate) fn is_valid_gpt_reasoning_signature(raw_signature: &str) -> bool {
    if raw_signature.is_empty()
        || raw_signature.len() > MAX_GPT_REASONING_SIGNATURE_LEN
        || raw_signature != raw_signature.trim()
        || !raw_signature.starts_with("gAAAA")
        || raw_signature
            .chars()
            .any(|ch| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_' && ch != '=')
    {
        return false;
    }

    let decoded = general_purpose::URL_SAFE_NO_PAD
        .decode(raw_signature)
        .or_else(|_| general_purpose::URL_SAFE.decode(raw_signature));
    let Ok(decoded) = decoded else {
        return false;
    };
    if decoded.len() < 73 || decoded.first().copied() != Some(0x80) {
        return false;
    }
    let ciphertext_len = decoded.len().saturating_sub(1 + 8 + 16 + 32);
    ciphertext_len > 0 && ciphertext_len % 16 == 0
}

fn sanitize_codex_reasoning_encrypted_content(body_value: &mut Value) -> bool {
    let Some(input_items) = body_value.get_mut("input").and_then(Value::as_array_mut) else {
        return false;
    };

    let mut changed = false;
    for item in input_items {
        let Some(item_obj) = item.as_object_mut() else {
            continue;
        };
        if item_obj.get("type").and_then(Value::as_str).map(str::trim) != Some("reasoning") {
            continue;
        }

        let should_remove = match item_obj.get("encrypted_content") {
            Some(Value::String(value)) => !is_valid_gpt_reasoning_signature(value),
            Some(_) => true,
            None => false,
        };
        if should_remove {
            item_obj.remove("encrypted_content");
            changed = true;
        }
    }
    changed
}

fn build_codex_turn_metadata(session_id: &str, turn_id: &str) -> String {
    let window_id = format!("{}:0", session_id);
    serde_json::to_string(&json!({
        "prompt_cache_key": session_id,
        "turn_id": turn_id,
        "window_id": window_id,
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

fn apply_codex_client_metadata(
    body_obj: &mut Map<String, Value>,
    request: &mut ParsedRequest,
    api_key: &ResolvedLocalApiKey,
    session_id: &str,
) {
    let installation_id = stable_codex_installation_id(api_key);
    let turn_id = stable_codex_turn_id(api_key, session_id);
    let window_id = format!("{}:0", session_id);
    let turn_metadata = build_codex_turn_metadata(session_id, &turn_id);

    let client_metadata = body_obj
        .entry("client_metadata".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !client_metadata.is_object() {
        *client_metadata = Value::Object(Map::new());
    }
    if let Some(metadata_obj) = client_metadata.as_object_mut() {
        metadata_obj
            .entry("x-codex-installation-id".to_string())
            .or_insert_with(|| Value::String(installation_id));
        metadata_obj.insert(
            "x-codex-window-id".to_string(),
            Value::String(window_id.clone()),
        );
        metadata_obj.insert(
            "x-codex-turn-metadata".to_string(),
            Value::String(turn_metadata.clone()),
        );
    }

    request
        .headers
        .insert("x-client-request-id".to_string(), session_id.to_string());
    request
        .headers
        .insert("thread-id".to_string(), session_id.to_string());
    request
        .headers
        .insert("x-codex-window-id".to_string(), window_id);
    request
        .headers
        .insert("x-codex-turn-metadata".to_string(), turn_metadata);
}

fn ensure_request_header(headers: &mut HashMap<String, String>, name: &str, value: &str) {
    headers
        .entry(name.to_ascii_lowercase())
        .or_insert_with(|| value.to_string());
}

fn apply_codex_official_headers(request: &mut ParsedRequest) {
    if !(is_responses_request(&request.target) || is_responses_compact_request(&request.target)) {
        return;
    }

    for header in CODEX_OFFICIAL_EMPTY_HEADERS {
        ensure_request_header(&mut request.headers, header, "");
    }
}

fn align_codex_prompt_cache(
    request: &mut ParsedRequest,
    api_key: &ResolvedLocalApiKey,
) -> Result<Option<String>, String> {
    if !(is_responses_request(&request.target) || is_responses_compact_request(&request.target)) {
        return Ok(None);
    }

    let mut body_value = parse_request_body_json(&request.body);
    let session_id = resolve_prompt_cache_key(&request.headers, body_value.as_ref(), api_key);
    request
        .headers
        .insert("session-id".to_string(), session_id.clone());
    request
        .headers
        .insert("conversation_id".to_string(), session_id.clone());

    if let Some(Value::Object(body_obj)) = body_value.as_mut() {
        body_obj.insert(
            "prompt_cache_key".to_string(),
            Value::String(session_id.clone()),
        );
        apply_codex_client_metadata(body_obj, request, api_key, &session_id);
    }
    if let Some(body_value) = body_value.as_mut() {
        sanitize_codex_reasoning_encrypted_content(body_value);
        request.body = serde_json::to_vec(body_value)
            .map_err(|e| format!("Không chuyển được nội dung yêu cầu prompt_cache_key sang JSON: {}", e))?;
    }

    Ok(Some(session_id))
}

fn ensure_local_port_available(
    bind_host: &str,
    port: u16,
    current_port: Option<u16>,
) -> Result<(), String> {
    if port == 0 {
        return Err("Cổng phải từ 1 đến 65535".to_string());
    }
    if current_port == Some(port) {
        return Ok(());
    }
    let listener = StdTcpListener::bind((bind_host, port))
        .map_err(|e| format!("Cổng {} không dùng được: {}", port, e))?;
    drop(listener);
    Ok(())
}

fn is_local_access_port_bindable(bind_host: &str, port: u16) -> Result<bool, std::io::Error> {
    match StdTcpListener::bind((bind_host, port)) {
        Ok(listener) => {
            drop(listener);
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => Ok(false),
        Err(error) => Err(error),
    }
}

async fn wait_for_gateway_port_release(bind_host: &str, port: u16) -> Result<(), String> {
    let deadline = Instant::now() + GATEWAY_PORT_RELEASE_TIMEOUT;

    loop {
        match is_local_access_port_bindable(bind_host, port) {
            Ok(true) => return Ok(()),
            Ok(false) if Instant::now() < deadline => {
                tokio::time::sleep(GATEWAY_PORT_RELEASE_POLL_INTERVAL).await;
            }
            Ok(false) => {
                return Err(format!("Cổng {} của Dịch vụ API chưa được nhả sau khi dừng, hãy thử lại sau", port));
            }
            Err(error) => {
                return Err(format!(
                    "Không kiểm tra được cổng {} của Dịch vụ API đã nhả chưa: {}",
                    port, error
                ));
            }
        }
    }
}

/// Whether a port lies in one of the reserved ranges (both ends included).
pub fn port_in_reserved_ranges(port: u16, ranges: &[(u16, u16)]) -> bool {
    ranges
        .iter()
        .any(|(start, end)| port >= *start.min(end) && port <= *start.max(end))
}

/// Text for a failed gateway bind; adds a hint when the port is reserved by Windows.
pub fn format_gateway_bind_error_message(
    bind_host: &str,
    port: u16,
    error: &std::io::Error,
    reserved_ranges: &[(u16, u16)],
) -> String {
    if error.kind() == std::io::ErrorKind::AddrInUse {
        let mut message = format!(
            "Không khởi động được dịch vụ trên máy: {}:{} đang bị dùng, hãy giải phóng cổng hoặc chọn cổng khác ({})",
            bind_host, port, error
        );
        if port_in_reserved_ranges(port, reserved_ranges) {
            message.push_str(&format!(
                ". Gợi ý: cổng {} có thể nằm trong dải cổng Windows giữ riêng (Hyper-V/WSL…), hãy đổi cổng hoặc dùng netsh xem excludedportrange",
                port
            ));
        }
        return message;
    }
    format!("Không khởi động được dịch vụ trên máy: {}", error)
}

/// Parses the port ranges printed by `netsh ... excludedportrange`.
pub fn parse_windows_excluded_port_ranges(output: &str) -> Vec<(u16, u16)> {
    let mut ranges = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let Ok(start) = parts[0].parse::<u16>() else {
            continue;
        };
        let Ok(end) = parts[1].parse::<u16>() else {
            continue;
        };
        ranges.push((start, end));
    }
    ranges
}

fn is_free_plan_type(plan_type: Option<&str>) -> bool {
    let Some(plan_type) = plan_type else {
        return false;
    };
    let normalized = plan_type.trim().to_ascii_lowercase();
    !normalized.is_empty() && normalized.contains("free")
}

fn local_access_account_has_oauth_token(account: &CodexAccount) -> bool {
    account.is_agent_identity_auth()
        || !account.tokens.access_token.trim().is_empty()
        || !account.tokens.id_token.trim().is_empty()
        || codex_account::account_has_refresh_token(account)
}

fn local_access_ineligible_reason(account: &CodexAccount) -> Option<&'static str> {
    // PENDING / incomplete OAuth: no usable credentials for API service routing.
    if codex_account::is_pending_oauth_account(account)
        || (!account.is_api_key_auth() && !local_access_account_has_oauth_token(account))
    {
        return Some("pending_oauth");
    }
    // A ChatGPT web session only supports quota lookup and must stay out of the API service.
    if account.is_web_session_auth() {
        return Some("web_session_quota_only");
    }
    None
}

fn is_local_access_eligible_account(account: &CodexAccount) -> bool {
    local_access_ineligible_reason(account).is_none()
}

fn normalize_upstream_proxy_url(upstream_proxy_url: Option<String>) -> Option<String> {
    upstream_proxy_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| {
            if value.contains("://") {
                value.to_owned()
            } else {
                format!("http://{value}")
            }
        })
}

fn validate_upstream_proxy_config(
    upstream_proxy_url: Option<String>,
) -> Result<Option<String>, String> {
    let normalized = normalize_upstream_proxy_url(upstream_proxy_url);
    if let Some(proxy_url) = normalized.as_deref() {
        crate::modules::codex_account_proxy::normalize_direct_proxy(proxy_url)
            .map_err(|error| format!("Địa chỉ proxy API không hợp lệ: {error}"))?;
    }
    Ok(normalized)
}

fn clamp_timeout_ms(value: u64, fallback: u64, max: u64) -> u64 {
    let base = if value == 0 { fallback } else { value };
    base.clamp(LOCAL_ACCESS_TIMEOUT_MIN_MS, max)
}

fn clamp_retry_delay_ms(value: u64, fallback: u64) -> u64 {
    let base = if value == 0 { fallback } else { value };
    base.clamp(
        LOCAL_ACCESS_RETRY_DELAY_MIN_MS,
        LOCAL_ACCESS_RETRY_DELAY_MAX_MS,
    )
}

fn normalize_timeouts(timeouts: &mut CodexLocalAccessTimeouts) -> bool {
    let original = timeouts.clone();
    let defaults = CodexLocalAccessTimeouts::default();
    timeouts.legacy_request_read_timeout_ms = clamp_timeout_ms(
        timeouts.legacy_request_read_timeout_ms,
        defaults.legacy_request_read_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.legacy_upstream_connect_timeout_ms = clamp_timeout_ms(
        timeouts.legacy_upstream_connect_timeout_ms,
        defaults.legacy_upstream_connect_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.legacy_stream_idle_timeout_ms = clamp_timeout_ms(
        timeouts.legacy_stream_idle_timeout_ms,
        defaults.legacy_stream_idle_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.legacy_stream_total_timeout_ms = clamp_timeout_ms(
        timeouts.legacy_stream_total_timeout_ms,
        defaults.legacy_stream_total_timeout_ms,
        LEGACY_STREAM_TOTAL_TIMEOUT_MAX_MS,
    );
    if timeouts.legacy_stream_total_timeout_ms < timeouts.legacy_stream_idle_timeout_ms {
        timeouts.legacy_stream_total_timeout_ms = timeouts.legacy_stream_idle_timeout_ms;
    }
    timeouts.sidecar_stream_open_timeout_ms = clamp_timeout_ms(
        timeouts.sidecar_stream_open_timeout_ms,
        defaults.sidecar_stream_open_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.sidecar_stream_idle_timeout_ms = clamp_timeout_ms(
        timeouts.sidecar_stream_idle_timeout_ms,
        defaults.sidecar_stream_idle_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.sidecar_image_stream_open_timeout_ms = clamp_timeout_ms(
        timeouts.sidecar_image_stream_open_timeout_ms,
        defaults.sidecar_image_stream_open_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.sidecar_image_stream_idle_timeout_ms = clamp_timeout_ms(
        timeouts.sidecar_image_stream_idle_timeout_ms,
        defaults.sidecar_image_stream_idle_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.sidecar_stream_open_max_attempts = timeouts.sidecar_stream_open_max_attempts.clamp(
        SIDECAR_STREAM_OPEN_ATTEMPTS_MIN,
        SIDECAR_STREAM_OPEN_ATTEMPTS_MAX,
    );
    timeouts.sidecar_stream_keepalive_seconds = timeouts.sidecar_stream_keepalive_seconds.clamp(
        SIDECAR_STREAM_KEEPALIVE_MIN_SECONDS,
        SIDECAR_STREAM_KEEPALIVE_MAX_SECONDS,
    );
    timeouts.websocket_connect_timeout_ms = clamp_timeout_ms(
        timeouts.websocket_connect_timeout_ms,
        defaults.websocket_connect_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.websocket_initial_message_timeout_ms = clamp_timeout_ms(
        timeouts.websocket_initial_message_timeout_ms,
        defaults.websocket_initial_message_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.websocket_fragment_timeout_ms = clamp_timeout_ms(
        timeouts.websocket_fragment_timeout_ms,
        defaults.websocket_fragment_timeout_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.websocket_idle_timeout_ms = clamp_timeout_ms(
        timeouts.websocket_idle_timeout_ms,
        defaults.websocket_idle_timeout_ms,
        WEBSOCKET_IDLE_TIMEOUT_MAX_MS,
    );
    timeouts.websocket_heartbeat_interval_ms = clamp_timeout_ms(
        timeouts.websocket_heartbeat_interval_ms,
        defaults.websocket_heartbeat_interval_ms,
        LOCAL_ACCESS_TIMEOUT_MAX_MS,
    );
    timeouts.upstream_send_retry_attempts = timeouts.upstream_send_retry_attempts.clamp(
        LOCAL_ACCESS_RETRY_ATTEMPTS_MIN,
        LOCAL_ACCESS_RETRY_ATTEMPTS_MAX,
    );
    timeouts.upstream_send_retry_base_delay_ms = clamp_retry_delay_ms(
        timeouts.upstream_send_retry_base_delay_ms,
        defaults.upstream_send_retry_base_delay_ms,
    );
    timeouts.upstream_send_retry_max_delay_ms = clamp_retry_delay_ms(
        timeouts.upstream_send_retry_max_delay_ms,
        defaults.upstream_send_retry_max_delay_ms,
    );
    if timeouts.upstream_send_retry_max_delay_ms < timeouts.upstream_send_retry_base_delay_ms {
        timeouts.upstream_send_retry_max_delay_ms = timeouts.upstream_send_retry_base_delay_ms;
    }
    timeouts.single_account_status_retry_attempts =
        timeouts.single_account_status_retry_attempts.clamp(
            LOCAL_ACCESS_RETRY_ATTEMPTS_MIN,
            LOCAL_ACCESS_RETRY_ATTEMPTS_MAX,
        );
    timeouts.single_account_status_retry_base_delay_ms = clamp_retry_delay_ms(
        timeouts.single_account_status_retry_base_delay_ms,
        defaults.single_account_status_retry_base_delay_ms,
    );
    timeouts.single_account_status_retry_max_delay_ms = clamp_retry_delay_ms(
        timeouts.single_account_status_retry_max_delay_ms,
        defaults.single_account_status_retry_max_delay_ms,
    );
    if timeouts.single_account_status_retry_max_delay_ms
        < timeouts.single_account_status_retry_base_delay_ms
    {
        timeouts.single_account_status_retry_max_delay_ms =
            timeouts.single_account_status_retry_base_delay_ms;
    }
    timeouts.sidecar_streaming_bootstrap_retries =
        timeouts.sidecar_streaming_bootstrap_retries.clamp(
            LOCAL_ACCESS_RETRY_ATTEMPTS_MIN,
            LOCAL_ACCESS_RETRY_ATTEMPTS_MAX,
        );
    *timeouts != original
}

fn collection_timeouts(collection: &CodexLocalAccessCollection) -> CodexLocalAccessTimeouts {
    let mut timeouts = collection.timeouts.clone();
    normalize_timeouts(&mut timeouts);
    timeouts
}

fn normalize_timeout_preset_name(name: &str) -> String {
    name.trim()
        .chars()
        .take(TIMEOUT_PRESET_NAME_MAX_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

fn normalize_timeout_preset_id(id: &str) -> Option<String> {
    let normalized = id.trim();
    if normalized.is_empty()
        || normalized == BUILTIN_TIMEOUT_PRESET_LONG_WAIT_ID
        || normalized == BUILTIN_TIMEOUT_PRESET_SHORT_WAIT_ID
    {
        return None;
    }
    Some(normalized.to_string())
}

fn normalize_timeout_presets(presets: &mut Vec<CodexLocalAccessTimeoutPreset>) -> bool {
    let original = presets.clone();
    let now = now_ms();
    let mut normalized = Vec::new();
    let mut seen = HashSet::new();

    for mut preset in std::mem::take(presets) {
        if normalized.len() >= MAX_CUSTOM_TIMEOUT_PRESETS {
            break;
        }
        let Some(id) = normalize_timeout_preset_id(&preset.id) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        let name = normalize_timeout_preset_name(&preset.name);
        if name.is_empty() {
            continue;
        }
        normalize_timeouts(&mut preset.timeouts);
        preset.id = id;
        preset.name = name;
        if preset.created_at <= 0 {
            preset.created_at = now;
        }
        if preset.updated_at <= 0 {
            preset.updated_at = preset.created_at;
        }
        normalized.push(preset);
    }

    *presets = normalized;
    *presets != original
}

fn normalize_active_timeout_preset_id(collection: &mut CodexLocalAccessCollection) -> bool {
    let original = collection.active_timeout_preset_id.clone();
    let current = collection.active_timeout_preset_id.trim();
    let normalized = if current == BUILTIN_TIMEOUT_PRESET_SHORT_WAIT_ID
        || collection
            .timeout_presets
            .iter()
            .any(|preset| preset.id == current)
    {
        current.to_string()
    } else {
        BUILTIN_TIMEOUT_PRESET_LONG_WAIT_ID.to_string()
    };
    collection.active_timeout_preset_id = normalized;
    collection.active_timeout_preset_id != original
}

fn migrate_session_affinity_default_enabled(collection: &mut CodexLocalAccessCollection) -> bool {
    if collection.session_affinity_default_enabled_migrated {
        return false;
    }

    collection.session_affinity = true;
    collection.session_affinity_default_enabled_migrated = true;
    true
}

fn migrate_availability_defaults(collection: &mut CodexLocalAccessCollection) -> bool {
    if collection.availability_defaults_v1_migrated {
        return false;
    }

    if collection.max_account_concurrency == 2 {
        collection.max_account_concurrency = DEFAULT_MAX_ACCOUNT_CONCURRENCY;
    }
    if collection.max_retry_interval_ms == 3_000 {
        collection.max_retry_interval_ms = DEFAULT_MAX_RETRY_INTERVAL_MS;
    }
    if collection.active_timeout_preset_id == BUILTIN_TIMEOUT_PRESET_LONG_WAIT_ID {
        let defaults = CodexLocalAccessTimeouts::default();
        let timeouts = &mut collection.timeouts;
        if timeouts.sidecar_stream_open_timeout_ms == 60_000 {
            timeouts.sidecar_stream_open_timeout_ms = defaults.sidecar_stream_open_timeout_ms;
        }
        if timeouts.sidecar_stream_idle_timeout_ms == 120_000 {
            timeouts.sidecar_stream_idle_timeout_ms = defaults.sidecar_stream_idle_timeout_ms;
        }
        if timeouts.upstream_send_retry_attempts == 3 {
            timeouts.upstream_send_retry_attempts = defaults.upstream_send_retry_attempts;
        }
        // Keep the old base when raising it would override a custom retry cap.
        if timeouts.upstream_send_retry_max_delay_ms == 1_200 {
            timeouts.upstream_send_retry_max_delay_ms = defaults.upstream_send_retry_max_delay_ms;
        }
        if timeouts.upstream_send_retry_base_delay_ms == 200
            && timeouts.upstream_send_retry_max_delay_ms >= defaults.upstream_send_retry_base_delay_ms
        {
            timeouts.upstream_send_retry_base_delay_ms = defaults.upstream_send_retry_base_delay_ms;
        }
        if timeouts.single_account_status_retry_attempts == 2 {
            timeouts.single_account_status_retry_attempts = defaults.single_account_status_retry_attempts;
        }
        if timeouts.single_account_status_retry_max_delay_ms == 1_500 {
            timeouts.single_account_status_retry_max_delay_ms = defaults.single_account_status_retry_max_delay_ms;
        }
        if timeouts.single_account_status_retry_base_delay_ms == 300
            && timeouts.single_account_status_retry_max_delay_ms >= defaults.single_account_status_retry_base_delay_ms
        {
            timeouts.single_account_status_retry_base_delay_ms = defaults.single_account_status_retry_base_delay_ms;
        }
        if timeouts.sidecar_streaming_bootstrap_retries == 1 {
            timeouts.sidecar_streaming_bootstrap_retries = defaults.sidecar_streaming_bootstrap_retries;
        }
    }
    collection.availability_defaults_v1_migrated = true;
    true
}

fn sanitize_collection(
    collection: &mut CodexLocalAccessCollection,
) -> Result<(bool, HashSet<String>), String> {
    let accounts = codex_account::list_accounts_checked()?;
    sanitize_collection_with_accounts(collection, &accounts)
}

/// Structure-only sanitize for cold start: ports, keys, pricing, timeouts.
/// Does **not** load account details or prune membership lists.
fn sanitize_collection_structure(
    collection: &mut CodexLocalAccessCollection,
) -> Result<bool, String> {
    let mut changed = false;
    changed |= prune_capability_fallback_references(collection);
    changed |= prune_multi_agent_references(collection);
    changed |= enforce_chatgpt_plan_image_policy(collection, &[]);

    // Persisted global collections already migrate to native during loading.
    // Keep the legacy fallback for unpersisted compatibility/profile snapshots.
    changed |= migrate_legacy_gateway_mode(collection);

    // The collection-wide image_generation switch is gone since v1.3.4. A leftover Disabled / ImagesOnly still removes
    // gpt-image-2 from the sidecar manifest while the Codex catalog lists it, which ends in model_not_available.
    // The per-request controls stay: the Responses Lite header and x-agtools-disable-image-generation.
    if collection.image_generation_mode != CodexLocalAccessImageGenerationMode::Enabled {
        collection.image_generation_mode = CodexLocalAccessImageGenerationMode::Enabled;
        changed = true;
    }
    let normalized_main_model =
        normalize_image_generation_main_model(collection.image_generation_main_model.clone())
            .unwrap_or(None);
    if normalized_main_model != collection.image_generation_main_model {
        collection.image_generation_main_model = normalized_main_model;
        changed = true;
    }
    let normalized_image_generation_model = collection.image_generation_model.trim().to_string();
    if normalized_image_generation_model.is_empty()
        || normalized_image_generation_model.chars().count() > 200
    {
        collection.image_generation_model = DEFAULT_CODEX_IMAGE_GENERATION_MODEL.to_string();
        changed = true;
    } else if normalized_image_generation_model != collection.image_generation_model {
        collection.image_generation_model = normalized_image_generation_model;
        changed = true;
    }

    changed |= sanitize_image_model_catalog(collection);

    if collection.port == 0 {
        collection.port = allocate_initial_local_port(bind_host_for_collection(collection))?;
        changed = true;
    }
    if collection.api_key.trim().is_empty() {
        collection.api_key = generate_local_api_key();
        changed = true;
    }
    changed |= migrate_session_affinity_default_enabled(collection);
    changed |= normalize_collection_api_keys(collection);
    if collection.created_at <= 0 {
        collection.created_at = now_ms();
        changed = true;
    }
    if collection.updated_at <= 0 {
        collection.updated_at = now_ms();
        changed = true;
    }
    let normalized_upstream_proxy_url =
        normalize_upstream_proxy_url(collection.upstream_proxy_url.clone());
    if normalized_upstream_proxy_url != collection.upstream_proxy_url {
        collection.upstream_proxy_url = normalized_upstream_proxy_url;
        changed = true;
    }
    let normalized_bound_oauth_account_id =
        normalize_optional_account_ref(collection.bound_oauth_account_id.as_deref());
    if normalized_bound_oauth_account_id != collection.bound_oauth_account_id {
        collection.bound_oauth_account_id = normalized_bound_oauth_account_id;
        changed = true;
    }

    let has_bound_oauth_account = collection.bound_oauth_account_id.is_some();
    changed |= normalize_bound_oauth_quota_reserve(&mut collection.bound_oauth_quota_reserve, has_bound_oauth_account);

    changed |= prune_account_quota_floors(collection);
    changed |= prune_account_speeds(collection);
    changed |= prune_account_concurrency_limits(collection);

    let original_custom_routing_rules = std::mem::take(&mut collection.custom_routing_rules);
    let normalized_custom_routing_rules = normalize_custom_routing_rules(
        original_custom_routing_rules.clone(),
        &collection.account_ids,
    );
    if normalized_custom_routing_rules != original_custom_routing_rules {
        changed = true;
    }
    collection.custom_routing_rules = normalized_custom_routing_rules;

    let original_account_model_rules = std::mem::take(&mut collection.account_model_rules);
    let normalized_account_model_rules = normalize_account_model_rules(
        original_account_model_rules.clone(),
        &collection.account_ids,
    );
    if normalized_account_model_rules != original_account_model_rules {
        changed = true;
    }
    collection.account_model_rules = normalized_account_model_rules;

    let original_model_aliases = std::mem::take(&mut collection.model_aliases);
    let normalized_model_aliases = normalize_model_aliases(original_model_aliases.clone());
    if normalized_model_aliases != original_model_aliases {
        changed = true;
    }
    collection.model_aliases = normalized_model_aliases;

    let original_model_pricings = std::mem::take(&mut collection.model_pricings);
    let normalized_model_pricings = normalize_model_pricings(original_model_pricings.clone());
    if normalized_model_pricings != original_model_pricings {
        changed = true;
    }
    collection.model_pricings = if collection.model_pricing_version < DEFAULT_MODEL_PRICING_VERSION
    {
        drop_superseded_default_56_model_pricings(normalized_model_pricings)
    } else {
        normalized_model_pricings
    };
    if collection.model_pricings != original_model_pricings {
        changed = true;
    }
    if collection.model_pricing_version < DEFAULT_MODEL_PRICING_VERSION {
        // Versions before 3 require a full reseed; subsequent price updates
        // discard only recognized old defaults above and preserve user rates.
        if collection.model_pricing_version < 3 {
            collection.model_pricings = Vec::new();
        }
        collection.model_pricing_version = DEFAULT_MODEL_PRICING_VERSION;
        changed = true;
    }

    let original_excluded_models = std::mem::take(&mut collection.excluded_models);
    let normalized_excluded_models = normalize_model_rule_list(original_excluded_models.clone());
    if normalized_excluded_models != original_excluded_models {
        changed = true;
    }
    collection.excluded_models = normalized_excluded_models;

    let normalized_session_affinity_ttl_ms = collection
        .session_affinity_ttl_ms
        .clamp(SESSION_AFFINITY_TTL_MIN_MS, SESSION_AFFINITY_TTL_MAX_MS);
    if normalized_session_affinity_ttl_ms != collection.session_affinity_ttl_ms {
        collection.session_affinity_ttl_ms = normalized_session_affinity_ttl_ms;
        changed = true;
    }
    let normalized_max_retry_credentials = collection
        .max_retry_credentials
        .min(MAX_RETRY_CREDENTIALS_PER_REQUEST as u16);
    if normalized_max_retry_credentials != collection.max_retry_credentials {
        collection.max_retry_credentials = normalized_max_retry_credentials;
        changed = true;
    }
    changed |= migrate_availability_defaults(collection);
    let normalized_max_retry_interval_ms = collection
        .max_retry_interval_ms
        .clamp(MAX_RETRY_INTERVAL_MIN_MS, MAX_RETRY_INTERVAL_MAX_MS);
    if normalized_max_retry_interval_ms != collection.max_retry_interval_ms {
        collection.max_retry_interval_ms = normalized_max_retry_interval_ms;
        changed = true;
    }
    if !collection.account_concurrency_default_migrated {
        // A saved zero is an explicit unlimited limit, not a missing default.
        // Missing fields already receive the new default during deserialization.
        collection.account_concurrency_default_migrated = true;
        changed = true;
    }
    let normalized_max_account_concurrency = collection
        .max_account_concurrency
        .min(MAX_ACCOUNT_CONCURRENCY_LIMIT);
    if normalized_max_account_concurrency != collection.max_account_concurrency {
        collection.max_account_concurrency = normalized_max_account_concurrency;
        changed = true;
    }
    let normalized_account_concurrency_wait_ms = collection.account_concurrency_wait_ms.clamp(
        ACCOUNT_CONCURRENCY_WAIT_MIN_MS,
        ACCOUNT_CONCURRENCY_WAIT_MAX_MS,
    );
    if normalized_account_concurrency_wait_ms != collection.account_concurrency_wait_ms {
        collection.account_concurrency_wait_ms = normalized_account_concurrency_wait_ms;
        changed = true;
    }
    changed |= normalize_timeouts(&mut collection.timeouts);
    changed |= normalize_timeout_presets(&mut collection.timeout_presets);
    changed |= normalize_active_timeout_preset_id(collection);

    Ok(changed)
}

fn sanitize_collection_with_accounts(
    collection: &mut CodexLocalAccessCollection,
    accounts: &[CodexAccount],
) -> Result<(bool, HashSet<String>), String> {
    let mut changed = sanitize_collection_structure(collection)?;
    changed |= enforce_chatgpt_plan_image_policy(collection, accounts);

    let valid_bound_oauth_account_ids: HashSet<String> = accounts
        .iter()
        .filter(|account| {
            !account.is_api_key_auth()
                && !account.is_agent_identity_auth()
                && codex_account::account_has_refresh_token(account)
        })
        .map(|account| account.id.clone())
        .collect();
    let valid_image_source_ids: HashSet<String> = accounts
        .iter()
        // Declared sources must survive a selected-model mismatch; an empty image scope
        // would silently fall back to the conversation provider. Dispatch validates exact ID.
        .filter(|account| {
            !account.is_agent_identity_auth()
                && (account.is_api_key_auth() || codex_account::account_has_refresh_token(account))
        })
        .map(|account| account.id.clone())
        .collect();
    let valid_account_ids: HashSet<String> = accounts
        .iter()
        .filter(|account| {
            is_local_access_eligible_account(account)
                || (collection
                    .official_account_bindings
                    .contains_key(&account.id)
                    && !account.is_api_key_auth()
                    && !account.is_agent_identity_auth()
                    && !account.is_web_session_auth())
        })
        .map(|account| account.id.clone())
        .collect();
    let valid_provider_gateway_account_ids: HashSet<String> = accounts
        .iter()
        .filter(|account| is_provider_gateway_eligible_account(account))
        .map(|account| account.id.clone())
        .collect();

    let known_account_ids: HashSet<&str> =
        accounts.iter().map(|account| account.id.as_str()).collect();
    // Account enumeration can be partial during credential rewrites or storage failures.
    // Only a known ineligible account or an explicit deletion revokes membership.
    let explicitly_deleted_ids: HashSet<String> = effective_sidecar_account_ids(collection)
        .into_iter()
        .chain(collection.account_pools.iter().flat_map(|pool| pool.account_ids.iter().cloned()))
        .chain(collection.bound_oauth_account_id.iter().cloned())
        .filter(|id| {
            matches!(
                codex_account::account_storage_status(id),
                Ok(codex_account::CodexAccountStorageStatus::Deleted)
            )
        })
        .collect();
    let paused_ids: HashSet<String> = collection.paused_account_ids.iter().cloned().collect();
    let keep_reference = |id: &str, valid_ids: &HashSet<String>| {
        !explicitly_deleted_ids.contains(id)
            && (paused_ids.contains(id)
                || !known_account_ids.contains(id)
                || valid_ids.contains(id))
    };

    if let Some(bound_id) = collection.bound_oauth_account_id.as_deref() {
        if !keep_reference(bound_id, &valid_bound_oauth_account_ids) {
            collection.bound_oauth_account_id = None;
            changed |= normalize_bound_oauth_quota_reserve(&mut collection.bound_oauth_quota_reserve, false);
            changed = true;
        }
    }

    let mut deduped = Vec::new();
    let mut seen = HashSet::new();
    for account_id in &collection.account_ids {
        if !keep_reference(account_id, &valid_account_ids) {
            changed = true;
            continue;
        }
        if !seen.insert(account_id.clone()) {
            changed = true;
            continue;
        }
        deduped.push(account_id.clone());
    }
    if deduped != collection.account_ids {
        collection.account_ids = deduped;
        changed = true;
    }

    // The image pool takes OAuth accounts and API keys that match the current image model.
    let before_image_accounts = collection.image_generation_account_ids.clone();
    let mut deduped_image_accounts: Vec<String> = Vec::new();
    for account_id in &collection.image_generation_account_ids {
        if !keep_reference(account_id, &valid_image_source_ids) {
            changed = true;
            continue;
        }
        if deduped_image_accounts
            .iter()
            .any(|value| value == account_id)
        {
            changed = true;
            continue;
        }
        deduped_image_accounts.push(account_id.clone());
    }
    if deduped_image_accounts != before_image_accounts {
        collection.image_generation_account_ids = deduped_image_accounts;
        changed = true;
    }

    let before_image_models = collection.image_generation_account_models.clone();
    collection
        .image_generation_account_models
        .retain(|id, _| collection.image_generation_account_ids.contains(id));
    changed |= collection.image_generation_account_models != before_image_models;

    // Remove policies of accounts that left both pools, but keep Enabled for an instance that is its own image source.
    let before_image_policies = collection.image_generation_account_policies.clone();
    let pool_account_ids: HashSet<&str> = collection
        .account_ids
        .iter()
        .chain(collection.image_generation_account_ids.iter())
        .map(String::as_str)
        .collect();
    collection
        .image_generation_account_policies
        .retain(|account_id, _| pool_account_ids.contains(account_id.as_str()));
    if collection.image_generation_account_policies != before_image_policies {
        changed = true;
    }

    // A missing/unreadable account is not an explicit deletion. Keep its declared
    // key scope; routing still checks actual credentials and explicit removals clean references.
    for pool in &mut collection.account_pools {
        let before = pool.account_ids.len();
        pool.account_ids.retain(|id| keep_reference(id, &valid_account_ids));
        changed |= before != pool.account_ids.len();
    }
    changed |= apply_named_account_pool_scopes(collection);
    for api_key in &mut collection.api_keys {
        let before = api_key.account_ids.clone();
        let valid_scope_account_ids = if api_key.provider_gateway.is_some() {
            &valid_provider_gateway_account_ids
        } else {
            &valid_account_ids
        };
        api_key
            .account_ids
            .retain(|account_id| keep_reference(account_id, valid_scope_account_ids));
        if api_key.account_ids != before {
            changed = true;
        }
    }

    // Re-normalize rules against pruned membership.
    let original_custom_routing_rules = std::mem::take(&mut collection.custom_routing_rules);
    let normalized_custom_routing_rules = normalize_custom_routing_rules(
        original_custom_routing_rules.clone(),
        &collection.account_ids,
    );
    if normalized_custom_routing_rules != original_custom_routing_rules {
        changed = true;
    }
    collection.custom_routing_rules = normalized_custom_routing_rules;

    let original_account_model_rules = std::mem::take(&mut collection.account_model_rules);
    let normalized_account_model_rules = normalize_account_model_rules(
        original_account_model_rules.clone(),
        &collection.account_ids,
    );
    if normalized_account_model_rules != original_account_model_rules {
        changed = true;
    }
    collection.account_model_rules = normalized_account_model_rules;

    changed |= prune_capability_fallback_references(collection);
    changed |= prune_multi_agent_references(collection);

    Ok((changed, valid_account_ids))
}

async fn ensure_runtime_loaded_without_start_with_profile_restore(
    restore_disabled_profiles: bool,
) -> Result<(), String> {
    loop {
        {
            let runtime = gateway_runtime().lock().await;
            if runtime.loaded {
                drop(runtime);
                ensure_stats_maintenance_started();
                ensure_collection_account_sanitize_started();
                return Ok(());
            }
        }
        if GATEWAY_RUNTIME_LOAD_IN_FLIGHT
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            break;
        }
        let notified = gateway_runtime_load_notify().notified();
        if GATEWAY_RUNTIME_LOAD_IN_FLIGHT.load(Ordering::SeqCst) {
            notified.await;
        }
    }

    // Load only the compact collection/stat snapshot before publishing runtime. SQLite migration
    // and month-event rebuilding start independently after the base state becomes available.
    let load_guard = GatewayRuntimeLoadGuard;
    tauri::async_runtime::spawn_blocking(move || {
        let _load_guard = load_guard;
        let loaded_collection = load_collection_for_runtime_from_path(&local_access_file_path()?)?;
        refresh_api_service_experimental_model_ids();
        let mut next_collection = loaded_collection;
        let mut persist_after_load = false;

        if next_collection.is_none() {
            next_collection = Some(CodexLocalAccessCollection {
                enabled: false,
                port: allocate_initial_local_port(CODEX_LOCAL_ACCESS_LOCALHOST_BIND_HOST)?,
                api_key: generate_local_api_key(),
                api_keys: Vec::new(),
                account_pools: Vec::new(),
                account_pool_revision: 0,
                access_scope: CodexLocalAccessScope::Localhost,
                client_base_url_host: CodexLocalAccessClientBaseUrlHost::default(),
                image_generation_mode: CodexLocalAccessImageGenerationMode::default(),
                image_generation_model: DEFAULT_CODEX_IMAGE_GENERATION_MODEL.to_string(),
        image_generation_models: crate::models::codex_local_access::default_image_generation_models(),
        image_generation_deleted_models: Vec::new(),
        image_generation_model_catalog_revision: 0,
                image_generation_main_model: None,
                image_generation_account_policies: HashMap::new(),
                chatgpt_plan_codex_image_policies: HashMap::new(),
                chatgpt_plan_service_revision: 0,
                paused_account_ids: Vec::new(),
                official_account_source_ids: HashMap::new(),
            official_account_bindings: HashMap::new(),
        service_account_identity_fingerprints: HashMap::new(),
                image_generation_account_ids: Vec::new(),
        image_generation_account_models: HashMap::new(),
                gateway_mode: CodexLocalAccessGatewayMode::default(),
                capability_fallback: Default::default(),
        multi_agent: Default::default(),
                native_gateway_default_migrated: true,
                upstream_proxy_url: None,
                routing_strategy: CodexLocalAccessRoutingStrategy::default(),
                custom_routing_rules: Vec::new(),
                account_model_rules: Vec::new(),
                account_quota_floors: HashMap::new(),
                account_speeds: HashMap::new(),
                account_concurrency_limits: HashMap::new(),
                model_aliases: Vec::new(),
                suppress_oauth_model_alias: false,
                model_pricing_version: DEFAULT_MODEL_PRICING_VERSION,
                model_pricings: Vec::new(),
                excluded_models: Vec::new(),
                session_affinity: true,
                session_identity_mapping_enabled: true,
                session_affinity_ttl_ms: DEFAULT_SESSION_AFFINITY_TTL_MS,
                session_affinity_default_enabled_migrated: true,
                responses_websockets_enabled: false,
                max_retry_credentials: 0,
                max_retry_interval_ms: DEFAULT_MAX_RETRY_INTERVAL_MS,
                availability_defaults_v1_migrated: true,
                timeouts: CodexLocalAccessTimeouts::default(),
                active_timeout_preset_id: "long_wait".to_string(),
                timeout_presets: Vec::new(),
                disable_cooling: false,
                restrict_free_accounts: true,
                debug_logs: true,
        request_payload_logging: false,
                immediate_sse_response: false,
                max_concurrent_image_requests: 1,
                max_account_concurrency: DEFAULT_MAX_ACCOUNT_CONCURRENCY,
                account_concurrency_default_migrated: true,
                account_concurrency_wait_ms: DEFAULT_ACCOUNT_CONCURRENCY_WAIT_MS,
                bound_oauth_account_id: None,
                bound_oauth_quota_reserve: None,
                account_ids: Vec::new(),
                created_at: now_ms(),
                updated_at: now_ms(),
            });
            persist_after_load = true;
        }

        let mut pricing_book_resealed = false;
        if let Some(collection) = next_collection.as_mut() {
            let previous_pricing_version = collection.model_pricing_version;
            // Cold start must not list/decrypt every Codex account before publishing
            // runtime. Membership pruning runs in ensure_collection_account_sanitize_started.
            let changed = sanitize_collection_structure(collection)?;
            pricing_book_resealed = previous_pricing_version < DEFAULT_MODEL_PRICING_VERSION;
            persist_after_load = persist_after_load || changed;
        }

        if persist_after_load {
            if let Some(collection) = next_collection.as_ref() {
                save_collection_to_disk(collection)?;
            }
        }

        let mut loaded_stats = load_stats_snapshot_from_disk()?;
        sort_usage_accounts(&mut loaded_stats.accounts);
        sort_usage_models(&mut loaded_stats.models);
        sort_usage_api_keys(&mut loaded_stats.api_keys);
        loaded_stats.events.sort_by_key(|event| event.timestamp);
        if loaded_stats.events.len() > STATE_RECENT_USAGE_EVENT_LIMIT {
            let remove_count = loaded_stats.events.len() - STATE_RECENT_USAGE_EVENT_LIMIT;
            loaded_stats.events.drain(..remove_count);
        }

        {
            let mut runtime = gateway_runtime().blocking_lock();
            runtime.stats_dirty = false;
            runtime.stats_flush_inflight = false;
            runtime.stats_revision = 0;
            runtime.stats = loaded_stats;
            if let Some(collection) = next_collection.clone() {
                sync_runtime_collection(&mut runtime, collection);
            } else {
                runtime.loaded = true;
                runtime.collection = None;
                NATIVE_RESPONSE_TIMINGS_ENABLED.store(false, Ordering::Relaxed);
                runtime.last_error = None;
                prune_prepared_account_cache(&mut runtime, now_ms());
            }
        }

        // After the base runtime is visible, prune stale account membership in background.
        ensure_collection_account_sanitize_started();

        if restore_disabled_profiles
            && next_collection
                .as_ref()
                .is_some_and(|collection| !collection.enabled)
        {
            if let Some(collection) = next_collection.clone() {
                let _ = std::thread::Builder::new()
                    .name("codex-api-profile-restore".to_string())
                    .spawn(move || {
                        if let Err(error) = restore_takeover_profiles_after_disable(&collection) {
                            logger::log_codex_api_warn(&format!(
                                "Dịch vụ API Codex đang tắt nhưng không khôi phục nền được cấu hình đang dùng: {}",
                                error
                            ));
                        }
                    });
            }
        }

        ensure_stats_maintenance_started();
        if pricing_book_resealed {
            if let (Some(collection), Some(app)) =
                (next_collection, crate::get_app_handle().cloned())
            {
                tauri::async_runtime::spawn(async move {
                    let model_ids = effective_price_book_model_ids(Some(&collection));
                    logger::log_codex_api_info(
                        "Bảng giá mặc định của Dịch vụ API Codex đã nâng cấp, chi phí cũ đang được tính lại ở nền",
                    );
                    queue_model_pricing_reprice(app, collection, model_ids).await;
                });
            } else {
                logger::log_codex_api_warn(
                    "Bảng giá mặc định của Dịch vụ API Codex đã nâng cấp nhưng ứng dụng chưa sẵn sàng, chi phí cũ sẽ được tính lại ở lần mở sau",
                );
            }
        }

        Ok::<_, String>(())
    })
    .await
    .map_err(|e| format!("Không tải được cấu hình/thống kê Dịch vụ API Codex: {}", e))??;

    Ok(())
}

async fn ensure_runtime_loaded_without_start() -> Result<(), String> {
    ensure_runtime_loaded_without_start_with_profile_restore(true).await
}

async fn ensure_runtime_loaded() -> Result<(), String> {
    ensure_runtime_loaded_without_start().await?;
    ensure_bound_oauth_quota_monitor_started();

    let should_start = {
        let runtime = gateway_runtime().lock().await;
        runtime
            .collection
            .as_ref()
            .map(|collection| collection.enabled)
            .unwrap_or(false)
    };

    if should_start {
        ensure_gateway_matches_runtime().await?;
        ensure_local_access_profile_takeovers_from_runtime().await?;
    }

    trigger_bound_oauth_quota_refresh_in_background("API service quota monitor", BOUND_OAUTH_QUOTA_RESERVE_REFRESH_INTERVAL);
    Ok(())
}

async fn ensure_runtime_loaded_for_app_startup() -> Result<(), String> {
    ensure_runtime_loaded_without_start_with_profile_restore(false).await?;
    ensure_bound_oauth_quota_monitor_started();

    let should_start = {
        let runtime = gateway_runtime().lock().await;
        runtime
            .collection
            .as_ref()
            .map(|collection| collection.enabled)
            .unwrap_or(false)
    };

    if should_start {
        ensure_gateway_matches_runtime().await?;
        let collection = {
            let runtime = gateway_runtime().lock().await;
            runtime.collection.clone()
        };
        if let Some(collection) = collection.as_ref() {
            if crate::modules::config::get_user_config().codex_auto_restore_takeover_on_launch
                && local_access_profile_takeovers_need_sync(collection)
            {
                ensure_local_access_profile_takeovers_from_runtime().await?;
            }
        }
    }

    trigger_bound_oauth_quota_refresh_in_background("API service quota monitor", BOUND_OAUTH_QUOTA_RESERVE_REFRESH_INTERVAL);
    Ok(())
}

async fn ensure_gateway_matches_runtime() -> Result<(), String> {
    let (result, generation) = {
        let _lifecycle_guard = gateway_lifecycle_lock().lock().await;
        let generation = current_gateway_lifecycle_generation();
        (ensure_gateway_matches_runtime_locked().await, generation)
    };
    let result = defer_gateway_key_preparation_error(result, generation).await;
    if result.is_ok() && GATEWAY_STOP_REQUESTS.load(Ordering::SeqCst) == 0 {
        let collection = {
            let runtime = gateway_runtime().lock().await;
            runtime
                .collection
                .clone()
                .filter(|collection| collection.enabled && runtime.running)
        };
        if let Some(collection) = collection.filter(|item| collection_gateway_mode(item) == CodexLocalAccessGatewayMode::Sidecar) {
            trigger_sidecar_account_refresh_in_background(collection);
        }
    }
    result
}

fn reload_gateway_in_background<F>(reason: &'static str, reload: F)
where
    F: std::future::Future<Output = Result<(), String>> + Send + 'static,
{
    tauri::async_runtime::spawn(async move {
        match reload.await {
            Ok(()) => {
                let mut runtime = gateway_runtime().lock().await;
                if !gateway_key_recovery_snapshot().0 { runtime.last_error = None; }
                logger::log_codex_api_info(&format!(
                    "[CodexLocalAccess] Đã nạp lại gateway ở nền: {}",
                    reason
                ));
            }
            Err(error) => {
                let mut runtime = gateway_runtime().lock().await;
                runtime.last_error = Some(error.clone());
                logger::log_codex_api_warn(&format!(
                    "[CodexLocalAccess] Không nạp lại được gateway ở nền: reason={}, error={}",
                    reason, error
                ));
            }
        }
    });
}

pub fn trigger_gateway_reload_in_background(reason: &'static str) {
    reload_gateway_in_background(reason, ensure_runtime_loaded());
}

pub fn collection_contains_account(account_id: &str) -> bool {
    let account_id = account_id.trim();
    if account_id.is_empty() {
        return false;
    }
    load_collection_from_disk()
        .ok()
        .flatten()
        .is_some_and(|collection| {
            collection
                .account_ids
                .iter()
                .any(|item| item.trim() == account_id)
        })
}

pub async fn on_account_quota_refreshed(account_id: &str, refresh_succeeded: bool) {
    let account_id = account_id.trim();
    if account_id.is_empty() {
        return;
    }
    notify_quota_reserve_changed(account_id);
    if let Ok(mut failures) = bound_oauth_quota_refresh_failures().lock() {
        if refresh_succeeded { failures.remove(account_id); } else { failures.insert(account_id.to_string()); }
    }
    let refreshed_account = if refresh_succeeded {
        let account_id = account_id.to_owned();
        tokio::task::spawn_blocking(move || codex_account::load_account(&account_id)).await.ok().flatten()
    } else { None };
    let collection = {
        let mut runtime = gateway_runtime().lock().await;
        runtime.prepared_accounts.remove(account_id);
        if let Some(account) = refreshed_account.as_ref() {
            sync_runtime_quota_cooldowns(&mut runtime, std::slice::from_ref(account), now_ms());
        }
        runtime.collection.clone()
    };
    if let Some(collection) = collection.filter(|collection| {
        collection_gateway_mode(collection) == CodexLocalAccessGatewayMode::Sidecar
    }) {
        let reserve_collection = collection.clone();
        if let Err(error) = tokio::task::spawn_blocking(move || {
            write_sidecar_quota_pool_state(&collection)?;
            write_sidecar_quota_reserve_state(&reserve_collection)?;
            Ok::<_, String>(())
        }).await.unwrap_or_else(|error| Err(error.to_string())) {
            logger::log_codex_api_warn(&format!(
                "[CodexLocalAccess] Không cập nhật được bản chụp hạn mức nhóm tài khoản Dịch vụ API: {}",
                error
            ));
        }
    }
}

fn refresh_gateway_process_status(runtime: &mut GatewayRuntime) -> Option<SidecarProcessExit> {
    if !runtime.running {
        return None;
    }
    if let Some(handle) = runtime.native_handle.as_ref() {
        if handle.is_finished() {
            NATIVE_API_RUNNING.store(false, Ordering::Release);
            runtime.running = false;
            runtime.actual_port = None;
            runtime.actual_bind_host = None;
            runtime.last_error = Some("NATIVE_API_STOPPED".into());
            runtime.native_handle = None;
        }
        return None;
    }
    let Some(child) = runtime.sidecar_child.as_mut() else {
        return None;
    };
    let pid = child.id().unwrap_or_default();
    let generation = runtime
        .sidecar_generation
        .unwrap_or_else(current_gateway_lifecycle_generation);
    let message = match child.try_wait() {
        Ok(Some(status)) => Some(format!("Tiến trình Dịch vụ API đã thoát: {}", status)),
        Ok(None) => None,
        Err(error) => {
            let message = format!("Không kiểm tra được trạng thái tiến trình Dịch vụ API: {}", error);
            log_gateway_mode_warn(CodexLocalAccessGatewayMode::Sidecar, &message);
            return None;
        }
    };
    let Some(message) = message else {
        return None;
    };
    log_gateway_mode_warn(CodexLocalAccessGatewayMode::Sidecar, &message);
    runtime.running = false;
    runtime.actual_port = None;
    runtime.actual_bind_host = None;
    runtime.sidecar_config_fingerprint = None;
    runtime.last_error = Some(message.clone());
    runtime.sidecar_generation = None;
    runtime.sidecar_child = None;
    Some(SidecarProcessExit {
        pid,
        generation,
        message,
    })
}

fn is_retryable_sidecar_bind_error(error: &str) -> bool {
    let normalized = error.to_ascii_lowercase();
    normalized.contains("listen tcp")
        && (normalized.contains("bind:")
            || normalized.contains("address already in use")
            || normalized.contains("access permissions")
            || normalized.contains("permission denied"))
}

async fn persist_recovered_local_access_port(new_port: u16) -> Result<u16, String> {
    let mut collection = {
        let runtime = gateway_runtime().lock().await;
        runtime
            .collection
            .clone()
            .ok_or_else(|| "Chưa tạo nhóm tài khoản cho dịch vụ trên máy".to_string())?
    };
    let previous_port = collection.port;
    if previous_port == new_port {
        return Ok(previous_port);
    }

    collection.port = new_port;
    collection.updated_at = now_ms();
    let collection_to_save = collection.clone();
    tauri::async_runtime::spawn_blocking(move || save_collection_to_disk(&collection_to_save))
        .await
        .map_err(|error| format!("Không lưu được cấu hình khôi phục cổng: {}", error))??;

    let mut runtime = gateway_runtime().lock().await;
    sync_runtime_collection(&mut runtime, collection);
    Ok(previous_port)
}

async fn ensure_gateway_matches_runtime_locked() -> Result<(), String> {
    let mut last_error = None;
    for attempt in 0..=LOCAL_ACCESS_PORT_RECOVERY_ATTEMPTS {
        match ensure_gateway_matches_runtime_once_locked().await {
            Ok(()) => {
                if attempt > 0 {
                    logger::log_codex_api_info(&format!(
                        "[CodexLocalAccess] Dịch vụ API đã chạy lại bằng cổng ngẫu nhiên: attempts={}",
                        attempt
                    ));
                }
                return Ok(());
            }
            Err(error) => {
                let can_retry = attempt < LOCAL_ACCESS_PORT_RECOVERY_ATTEMPTS
                    && is_retryable_sidecar_bind_error(&error);
                last_error = Some(error.clone());
                if !can_retry {
                    return Err(error);
                }

                let (bind_host, current_port) = {
                    let runtime = gateway_runtime().lock().await;
                    let collection = runtime.collection.as_ref();
                    (
                        collection
                            .map(|item| bind_host_for_collection(item))
                            .unwrap_or(CODEX_LOCAL_ACCESS_LOCALHOST_BIND_HOST)
                            .to_string(),
                        collection.map(|item| item.port).unwrap_or_default(),
                    )
                };
                let fallback_port = match allocate_random_local_port(&bind_host) {
                    Ok(port) if port != current_port => port,
                    Ok(_) => {
                        logger::log_codex_api_warn(&format!(
                            "[CodexLocalAccess] Cổng ngẫu nhiên trùng cổng cũ, tiếp tục thử: attempt={}",
                            attempt + 1
                        ));
                        continue;
                    }
                    Err(port_error) => {
                        return Err(format!("{}; cấp cổng ngẫu nhiên để thử lại cũng thất bại: {}", error, port_error));
                    }
                };
                let previous_port = persist_recovered_local_access_port(fallback_port).await?;
                logger::log_codex_api_warn(&format!(
                    "[CodexLocalAccess] Tiến trình không dùng được cổng, sẽ tự đổi cổng rồi thử lại: old_port={}, new_port={}, attempt={}, error={}",
                    previous_port,
                    fallback_port,
                    attempt + 1,
                    error
                ));
            }
        }
    }

    Err(last_error.unwrap_or_else(|| "Không khởi động được Dịch vụ API".to_string()))
}

fn bound_oauth_quota_refresh_control() -> &'static TokioMutex<BoundOauthQuotaRefreshControl> {
    BOUND_OAUTH_QUOTA_REFRESH_CONTROL
        .get_or_init(|| TokioMutex::new(BoundOauthQuotaRefreshControl::default()))
}

async fn bound_oauth_quota_refresh_target() -> Option<String> {
    let runtime = gateway_runtime().lock().await;
    let collection = runtime.collection.as_ref()?;
    if (!runtime.running && !native_api_running()) || !collection.enabled || collection.bound_oauth_quota_reserve.is_none() {
        return None;
    }
    normalize_optional_account_ref(collection.bound_oauth_account_id.as_deref())
}

async fn refresh_bound_oauth_quota_if_due(reason: &'static str, min_interval: Duration) {
    let Some(account_id) = bound_oauth_quota_refresh_target().await else {
        return;
    };

    {
        let control = bound_oauth_quota_refresh_control().lock().await;
        if control.in_flight { return; }
        if control.last_account_id.as_deref() == Some(account_id.as_str())
            && (control.retry_at.is_some_and(|at| at > Instant::now())
                || control.last_started_at.is_some_and(|at| at.elapsed() < min_interval.min(Duration::from_secs(5)))) {
            return;
        }
    }
    let read_id = account_id.clone();
    let account = tokio::task::spawn_blocking(move || codex_account::load_account(&read_id)).await.ok().flatten();
    let dynamic = bound_oauth_dynamic_refresh_interval(account.as_ref());
    let critical = {
        let runtime = quota_reserve_coordinator().lock().ok();
        runtime.as_ref().and_then(|runtime| runtime.watched_reserve.as_ref().map(|reserve|
            account.as_ref().is_none_or(|account| {
                let decision = quota_reserve_decision(reserve, account, runtime.accounts.get(&account.id));
                decision.0 || decision.1
            }))).unwrap_or(true)
    };
    let min_interval = if critical { min_interval.min(dynamic) } else { dynamic };
    {
        let mut control = bound_oauth_quota_refresh_control().lock().await;
        if control.in_flight { return; }
        if control.last_account_id.as_deref() != Some(account_id.as_str()) {
            control.failures = 0;
            control.retry_at = None;
        }
        if control.retry_at.is_some_and(|at| at > Instant::now()) { return; }
        if control.last_account_id.as_deref() == Some(account_id.as_str())
            && control
                .last_started_at
                .map(|started_at| started_at.elapsed() < min_interval)
                .unwrap_or(false)
        {
            return;
        }
        control.in_flight = true;
        control.last_account_id = Some(account_id.clone());
        control.last_started_at = Some(Instant::now());
    }

    let refresh_started = Instant::now();
    let result = timeout(Duration::from_secs(10), codex_quota::refresh_account_quota_background(&account_id))
        .await.unwrap_or_else(|_| Err("OAuth quota refresh timed out".to_string()));
    {
        let mut control = bound_oauth_quota_refresh_control().lock().await;
        control.in_flight = false;
        if result.is_ok() {
            control.failures = 0;
            control.retry_at = None;
        } else {
            control.failures = control.failures.saturating_add(1);
            control.retry_at = Some(Instant::now() + quota_refresh_failure_backoff(control.failures,
                result.as_ref().err().map(String::as_str)));
        }
    }
    if result.is_err() {
        note_gateway_quota_refresh_failure(&account_id, refresh_started);
    }

    match result {
        Ok(_) => logger::log_codex_api_info(&format!(
            "[CodexLocalAccess] Đã làm mới hạn mức OAuth được gắn: reason={}, account_id={}",
            reason, account_id
        )),
        Err(error) => logger::log_codex_api_warn(&format!(
            "[CodexLocalAccess] Không làm mới được hạn mức OAuth được gắn: reason={}, account_id={}, error={}",
            reason, account_id, error
        )),
    }
}

fn trigger_bound_oauth_quota_refresh_in_background(reason: &'static str, min_interval: Duration) {
    tauri::async_runtime::spawn(refresh_bound_oauth_quota_if_due(reason, min_interval));
}

fn ensure_bound_oauth_quota_monitor_started() {
    if BOUND_OAUTH_QUOTA_MONITOR_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(BOUND_OAUTH_QUOTA_RESERVE_MONITOR_TICK);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            refresh_bound_oauth_quota_if_due(
                "Theo dõi định kỳ Dịch vụ API",
                BOUND_OAUTH_QUOTA_RESERVE_REFRESH_INTERVAL,
            )
            .await;
        }
    });
}

pub async fn reevaluate_bound_oauth_quota_reserve_after_refresh(account_id: &str, refresh_succeeded: bool) {
    on_account_quota_refreshed(account_id, refresh_succeeded).await;
}
