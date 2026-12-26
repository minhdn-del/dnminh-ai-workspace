pub fn is_managed_auth_refresh_due(account: &CodexAccount) -> bool {
    if account.is_api_key_auth() || account.requires_reauth || !account_has_refresh_token(account) {
        return false;
    }

    if managed_account_tokens_need_refresh(account) {
        return true;
    }

    account
        .token_updated_at
        .map(|updated_at| updated_at <= now_timestamp() - CODEX_PROACTIVE_REFRESH_INTERVAL_SECONDS)
        .unwrap_or(true)
}

async fn perform_managed_token_refresh(
    mut account: CodexAccount,
    reason: &str,
    force: bool,
    allow_transient_fallback: bool,
) -> Result<CodexAccount, String> {
    crate::modules::codex_auth_diagnostic::log_event(
        "managed_token_refresh_start",
        serde_json::json!({
            "account_id": account.id,
            "email": account.email,
            "reason": reason,
            "force": force,
            "token_generation": account.token_generation,
            "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&account.tokens),
        }),
    );
    let refresh_token = match account
        .tokens
        .refresh_token
        .clone()
        .filter(|token| !token.trim().is_empty())
    {
        Some(token) => token,
        None => {
            logger::log_warn(&format!(
                "Codex Token Authority bỏ qua làm mới: tài khoản thiếu refresh_token, tiếp tục dùng access_token hiện tại: account_id={}, email={}, reason={}",
                account.id, account.email, reason
            ));
            if force || codex_oauth::is_token_expired(&account.tokens.access_token) {
                mark_account_requires_reauth(
                    &mut account,
                    CODEX_MISSING_REFRESH_TOKEN_REAUTH_REASON,
                )?;
                return Err(CODEX_MISSING_REFRESH_TOKEN_REAUTH_REASON.to_string());
            }
            return Ok(account);
        }
    };

    logger::log_info(&format!(
        "Codex Token Authority bắt đầu làm mới: account_id={}, email={}, reason={}",
        account.id, account.email, reason
    ));

    match codex_oauth::refresh_access_token_with_account_proxy(
        &refresh_token,
        Some(account.tokens.id_token.as_str()),
        Some(&account),
    )
    .await
    {
        Ok(new_tokens) => {
            let (current, saved) = persist_refreshed_account(&account, new_tokens)?;
            account = current;
            if !saved {
                return Ok(account);
            }
            sync_managed_account_sidecar(&account);
            crate::modules::codex_auth_diagnostic::log_event(
                "managed_token_refresh_saved",
                serde_json::json!({
                    "account_id": account.id,
                    "email": account.email,
                    "reason": reason,
                    "token_generation": account.token_generation,
                    "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&account.tokens),
                }),
            );
            logger::log_info(&format!(
                "Codex Token Authority đã làm mới: account_id={}, generation={}",
                account.id, account.token_generation
            ));
            Ok(account)
        }
        Err(err) => {
            // Another authorization/import may have replaced the chain while
            // this request was in flight. A stale failure (including reused)
            // must neither return old credentials nor invalidate the new chain.
            let current = load_account(&account.id)
                .ok_or_else(|| format!("Tài khoản đã bị xoá hoặc không đọc được, từ chối ghi kết quả làm mới: account_id={}", account.id))?;
            if !account_matches_refresh_snapshot(&current, &account) {
                return Ok(current);
            }
            account = current;
            let user_error = format_refresh_error_for_user(&err);
            crate::modules::codex_auth_diagnostic::log_event(
                "managed_token_refresh_error",
                serde_json::json!({
                    "account_id": account.id,
                    "email": account.email,
                    "reason": reason,
                    "force": force,
                    "error": user_error,
                    "refresh_error_kind": format!("{:?}", classify_refresh_error(&err)),
                }),
            );
            if allow_transient_fallback
                && !force
                && !account.requires_reauth
                && !account_has_remote_api_auth_rejection(&account)
                && can_reuse_codex_access_token(
                    &account.tokens.access_token,
                    &err,
                    chrono::Utc::now().timestamp(),
                )
            {
                logger::log_warn(&format!(
                    "Codex tạm thời chưa gia hạn sớm được, tiếp tục dùng access_token còn hạn: account_id={}, reason={}, error={}",
                    account.id, reason, err
                ));
                return Ok(account);
            }
            if is_reauth_required_refresh_error(&err) {
                let (current, marked) = update_account_after_refresh_if_current(
                    &account,
                    |current| {
                        current.requires_reauth = true;
                        current.reauth_reason = Some(user_error.clone());
                    },
                )?;
                if !marked {
                    return Ok(current);
                }
                return Err(user_error);
            }
            Err(user_error)
        }
    }
}

async fn validate_managed_account_for_client_locked(
    mut account: CodexAccount,
    reason: &str,
) -> Result<CodexAccount, String> {
    if account.is_api_key_auth()
        || account.is_agent_identity_auth()
        || account.is_web_session_auth()
    {
        return Ok(account);
    }
    if let Err(error) = clear_stale_id_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Không xoá được dấu cần đăng nhập lại kiểu cũ của id_token, tiếp tục kiểm tra thông tin đăng nhập trên máy: account_id={}, error={}",
            account.id, error
        ));
    }
    let access_expired =
        !codex_oauth::is_access_token_usable_for_client(&account.tokens.access_token);
    // Keep the stored reauthorization status for the next refresh while the
    // current access token is still usable for this launch.
    if account.requires_reauth
        && (access_expired
            || !account
                .reauth_reason
                .as_deref()
                .is_some_and(is_refresh_grant_only_failure)
            || account_has_remote_api_auth_rejection(&account))
    {
        return Err(account
            .reauth_reason
            .clone()
            .unwrap_or_else(|| "Tài khoản cần đăng nhập lại".to_string()));
    }
    if access_expired {
        return Err("access_token đã hết hạn nên không mở được, hãy đăng nhập lại".to_string());
    }
    reject_known_access_token_revocation(&account)?;
    logger::log_info(&format!(
        "Thông tin đăng nhập Codex trên máy hợp lệ để mở: account_id={}, email={}, reason={}",
        account.id, account.email, reason
    ));
    Ok(account)
}

async fn refresh_managed_account_locked(
    account_id: &str,
    force: bool,
    reason: &str,
    observed_generation: Option<u64>,
    validate_for_client: bool,
    retry_known_reauth: bool,
) -> Result<CodexAccount, String> {
    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() || account.is_agent_identity_auth() {
        return finish_managed_runtime_account_refresh(account, validate_for_client);
    }
    let official_runtime_has_account = running_codex_oauth_account_ids()
        .map(|account_ids| account_ids.contains(&account.id))
        .unwrap_or(false);
    let sync_result = if official_runtime_has_account {
        sync_account_from_live_authority_sources(&mut account)
    } else {
        sync_account_from_authority_sources(&mut account)
    };
    if let Err(err) = sync_result {
        logger::log_warn(&format!(
            "Không đồng bộ được thông tin đăng nhập chính thức trước khi làm mới tài khoản Codex, tiếp tục dùng kho tài khoản: account_id={}, error={}",
            account.id, err
        ));
    }
    clear_refresh_token_reused_state(&mut account)?;
    if let Err(err) = clear_stale_missing_refresh_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Codex không xoá được dấu cần đăng nhập lại đã cũ do thiếu refresh_token, tiếp tục xử lý: account_id={}, error={}",
            account.id, err
        ));
    }
    if let Err(err) = clear_stale_id_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Codex không xoá được dấu cần đăng nhập lại kiểu cũ của id_token, tiếp tục xử lý: account_id={}, error={}",
            account.id, err
        ));
    }
    let token_refresh_due = if validate_for_client {
        managed_account_runtime_tokens_need_refresh(&account)
    } else {
        managed_account_tokens_need_refresh(&account)
    };
    let should_revalidate_known_reauth =
        retry_known_reauth && account.requires_reauth && token_refresh_due;
    if account.requires_reauth && token_refresh_due && !should_revalidate_known_reauth {
        return Err(account
            .reauth_reason
            .clone()
            .unwrap_or_else(|| "Tài khoản cần đăng nhập lại".to_string()));
    }
    if let Some(observed_generation) = observed_generation {
        if account.token_generation > observed_generation {
            let needs_refresh = if validate_for_client {
                managed_account_runtime_tokens_need_refresh(&account)
            } else {
                managed_account_tokens_need_refresh(&account)
            };
            if !needs_refresh && !should_revalidate_known_reauth {
                logger::log_info(&format!(
                    "Codex Token Authority dùng lại kết quả làm mới đã có: account_id={}, observed_generation={}, current_generation={}, reason={}",
                    account.id,
                    observed_generation,
                    account.token_generation,
                    reason
                ));
                return finish_managed_runtime_account_refresh(account, validate_for_client);
            }
            logger::log_warn(&format!(
                "Codex Token Authority thấy đã có lần làm mới khác nhưng token OAuth vẫn hết hạn, tiếp tục làm mới: account_id={}, observed_generation={}, current_generation={}, reason={}",
                account.id,
                observed_generation,
                account.token_generation,
                reason
            ));
        }
    }
    let needs_refresh = managed_account_refresh_needed_for_request(
        &account,
        validate_for_client,
        should_revalidate_known_reauth,
    );
    if !force && !needs_refresh {
        return finish_managed_runtime_account_refresh(account, validate_for_client);
    }

    let account = perform_managed_token_refresh(account, reason, force, true).await?;
    finish_managed_runtime_account_refresh(account, validate_for_client)
}

async fn refresh_managed_account_with_authority(
    account_id: &str,
    force: bool,
    reason: &str,
    observed_generation: Option<u64>,
) -> Result<CodexAccount, String> {
    // A force refresh can be requested after a stale 401 response. Capture the
    // generation before waiting for the lock so a refresh completed by another
    // caller/process is reused instead of consuming the rotated refresh token
    // a second time.
    let observed_generation =
        observed_generation.or_else(|| loaded_account_token_generation(account_id));
    let mut account = load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if !force && !managed_account_refresh_needed_for_request(&account, false, false) {
        clear_refresh_token_reused_state(&mut account)?;
        clear_stale_missing_refresh_token_reauth(&mut account)?;
        clear_stale_id_token_reauth(&mut account)?;
        return finish_managed_runtime_account_refresh(account, false);
    }
    let lock = codex_token_lock_for(account_id);
    let _guard = lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(account_id, reason).await?;
    refresh_managed_account_locked(account_id, force, reason, observed_generation, false, false)
        .await
}

async fn refresh_bound_oauth_account_for_api_key(
    api_key_account: &CodexAccount,
    reason: &str,
    validate_for_client: bool,
    retry_known_reauth: bool,
) -> Result<CodexAccount, String> {
    let bound_id = api_key_account
        .bound_oauth_account_id
        .as_deref()
        .ok_or_else(|| "Tài khoản API Key cần gắn tài khoản OAuth trước".to_string())?
        .to_string();
    let _ = validate_api_key_bound_oauth_account(api_key_account, &bound_id)?;
    let observed_generation = loaded_account_token_generation(&bound_id);
    let account = load_account(&bound_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", bound_id))?;
    let needs_refresh = managed_account_refresh_needed_for_request(
        &account,
        validate_for_client,
        retry_known_reauth,
    );
    if !needs_refresh {
        return if validate_for_client {
            validate_managed_account_for_client_locked(account, reason).await
        } else {
            Ok(account)
        };
    }
    let lock = codex_token_lock_for(&bound_id);
    let _guard = lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(&bound_id, reason).await?;
    let account = refresh_managed_account_locked(
        &bound_id,
        false,
        reason,
        observed_generation,
        validate_for_client,
        retry_known_reauth,
    )
    .await?;
    if validate_for_client {
        validate_managed_account_for_client_locked(account, reason).await
    } else {
        Ok(account)
    }
}

async fn refresh_bound_oauth_account_for_api_key_locked(
    api_key_account: &CodexAccount,
    reason: &str,
    validate_for_client: bool,
    retry_known_reauth: bool,
) -> Result<CodexAccount, String> {
    let bound_id = api_key_account
        .bound_oauth_account_id
        .as_deref()
        .ok_or_else(|| "Tài khoản API Key cần gắn tài khoản OAuth trước".to_string())?
        .to_string();
    let _ = validate_api_key_bound_oauth_account(api_key_account, &bound_id)?;
    let account = refresh_managed_account_locked(
        &bound_id,
        false,
        reason,
        None,
        validate_for_client,
        retry_known_reauth,
    )
    .await?;
    if validate_for_client {
        validate_managed_account_for_client_locked(account, reason).await
    } else {
        Ok(account)
    }
}

pub async fn ensure_managed_account_fresh(account_id: &str) -> Result<CodexAccount, String> {
    refresh_managed_account_with_authority(account_id, false, "prepare", None).await
}

pub async fn force_refresh_managed_account(
    account_id: &str,
    reason: &str,
) -> Result<CodexAccount, String> {
    refresh_managed_account_with_authority(account_id, true, reason, None).await
}

pub async fn force_refresh_managed_account_after_observed(
    account_id: &str,
    observed_generation: u64,
    reason: &str,
) -> Result<CodexAccount, String> {
    refresh_managed_account_with_authority(account_id, true, reason, Some(observed_generation))
        .await
}

pub(crate) enum CodexKeepaliveOutcome {
    Unchanged,
    Updated(CodexAccount),
    DeferredToDefaultProfile,
}

fn default_profile_uses_keepalive_token(profile: &Path, refresh_token: &str) -> bool {
    !refresh_token.trim().is_empty()
        && read_official_oauth_tokens(profile)
            .and_then(|tokens| tokens.refresh_token)
            .as_deref()
            == Some(refresh_token)
}

pub(crate) async fn keepalive_managed_account(
    account_id: &str,
    reason: &str,
) -> Result<CodexKeepaliveOutcome, String> {
    let lock = codex_token_lock_for(account_id);
    let _guard = lock.lock().await;
    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() || account.is_agent_identity_auth() {
        return Ok(CodexKeepaliveOutcome::Unchanged);
    }
    if !is_managed_auth_refresh_due(&account) {
        return Ok(CodexKeepaliveOutcome::Unchanged);
    }
    let Some(_file_guard) = try_acquire_codex_token_refresh_file_lock(account_id, reason).await?
    else {
        return Ok(CodexKeepaliveOutcome::Unchanged);
    };
    let official_runtime_has_account = running_codex_oauth_account_ids()
        .map(|account_ids| account_ids.contains(&account.id))
        .unwrap_or(false);
    let sync_result = if official_runtime_has_account {
        sync_account_from_live_authority_sources(&mut account)
    } else {
        sync_account_from_authority_sources(&mut account)
    };
    let synced = sync_result.unwrap_or_else(|err| {
        logger::log_warn(&format!(
            "Codex giữ đăng nhập: không đồng bộ được thông tin chính thức, tiếp tục dùng kho tài khoản: account_id={}, error={}",
            account.id, err
        ));
        false
    });
    clear_refresh_token_reused_state(&mut account)?;
    if let Err(err) = clear_stale_missing_refresh_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Codex giữ đăng nhập: không xoá được dấu cần đăng nhập lại đã cũ do thiếu refresh_token, tiếp tục xử lý: account_id={}, error={}",
            account.id, err
        ));
    }
    if account.requires_reauth {
        return Err(account
            .reauth_reason
            .clone()
            .unwrap_or_else(|| "Tài khoản cần đăng nhập lại".to_string()));
    }
    if !is_managed_auth_refresh_due(&account) {
        return Ok(if synced {
            CodexKeepaliveOutcome::Updated(account)
        } else {
            CodexKeepaliveOutcome::Unchanged
        });
    }

    // The default CLI/app-server may start after this job and reuse the token
    // still in its auth store. Give that client ownership of the shared chain.
    let refresh_token = account.tokens.refresh_token.clone().unwrap_or_default();
    let default_profile_owns_token = tauri::async_runtime::spawn_blocking(move || {
        default_profile_uses_keepalive_token(&get_codex_home(), &refresh_token)
    })
    .await
    .map_err(|err| format!("Không đọc được thông tin đăng nhập trong cấu hình mặc định của Codex: {}", err))?;
    if default_profile_owns_token {
        return Ok(CodexKeepaliveOutcome::DeferredToDefaultProfile);
    }

    perform_managed_token_refresh(account, reason, false, false)
        .await
        .map(CodexKeepaliveOutcome::Updated)
}

/// Prepare the account: adopt newer official credentials first. The target profile is written only by this injection.
pub async fn prepare_account_for_injection_from_auth_dir(
    account_id: &str,
    auth_dir: Option<&Path>,
) -> Result<CodexAccount, String> {
    prepare_account_for_injection_from_auth_dir_impl(account_id, auth_dir, false).await
}

/// Credentials for an instance launch.
///
/// Only local refresh and write; no further network check here.
pub async fn prepare_account_for_instance_launch_from_auth_dir(
    account_id: &str,
    auth_dir: Option<&Path>,
) -> Result<CodexAccount, String> {
    prepare_account_for_injection_from_auth_dir_impl(account_id, auth_dir, true).await
}

/// Check the credentials before the old runtime of the instance is closed. Only an expired access_token is refreshed,
/// inside the token authority. The target profile is not written yet.
pub async fn prepare_account_for_instance_launch_preflight(
    account_id: &str,
) -> Result<CodexAccount, String> {
    let account = load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_agent_identity_auth() {
        return Err("Tài khoản Agent Identity chỉ dùng cho Dịch vụ API, không mở ứng dụng hay CLI được".to_string());
    }
    if account.is_web_session_auth() {
        return Err("Tài khoản Web Session chỉ xem được hạn mức, không mở ứng dụng hay CLI được".to_string());
    }
    if account.is_api_key_auth() {
        if let Some(bound_id) = normalize_optional_ref(account.bound_oauth_account_id.as_deref()) {
            let _ = validate_api_key_bound_oauth_account(&account, &bound_id)?;
            let _ =
                refresh_bound_oauth_account_for_api_key(&account, "prepare", true, true).await?;
        }
        return Ok(account);
    }
    if !managed_account_refresh_needed_for_request(&account, true, true) {
        return validate_managed_account_for_client_locked(account, "prepare").await;
    }

    let lock = codex_token_lock_for(account_id);
    let _guard = lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(account_id, "prepare").await?;
    refresh_managed_account_locked(account_id, false, "prepare", None, true, true).await
}

/// After the check, write the newest stored credentials to the instance folder, without network access
/// or another refresh_token rotation.
pub async fn project_preflighted_account_for_instance_launch(
    account_id: &str,
    auth_dir: &Path,
) -> Result<CodexAccount, String> {
    let account = load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_agent_identity_auth() {
        return Err("Tài khoản Agent Identity chỉ dùng cho Dịch vụ API, không mở ứng dụng hay CLI được".to_string());
    }
    if account.is_web_session_auth() {
        return Err("Tài khoản Web Session chỉ xem được hạn mức, không mở ứng dụng hay CLI được".to_string());
    }

    if !managed_account_refresh_needed_for_request(&account, false, false) {
        if account.is_api_key_auth() {
            if let Some(bound_id) =
                normalize_optional_ref(account.bound_oauth_account_id.as_deref())
            {
                let oauth_account = load_account(&bound_id)
                    .ok_or_else(|| format!("Tài khoản OAuth được gắn không tồn tại: {}", bound_id))?;
                write_api_key_account_bundle_with_oauth_to_dir(auth_dir, &account, &oauth_account)?;
            } else {
                write_prepared_account_bundle_to_dir(auth_dir, &account)?;
            }
        } else {
            write_prepared_account_bundle_to_dir(auth_dir, &account)?;
        }
        return Ok(account);
    }

    let lock_account_id = if account.is_api_key_auth() {
        normalize_optional_ref(account.bound_oauth_account_id.as_deref())
            .unwrap_or_else(|| account.id.clone())
    } else {
        account.id.clone()
    };
    let lock = codex_token_lock_for(&lock_account_id);
    let _guard = lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(&lock_account_id, "project").await?;
    let account = load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() {
        if let Some(bound_id) = normalize_optional_ref(account.bound_oauth_account_id.as_deref()) {
            let oauth_account = load_account(&bound_id)
                .ok_or_else(|| format!("Tài khoản OAuth được gắn không tồn tại: {}", bound_id))?;
            write_api_key_account_bundle_with_oauth_to_dir(auth_dir, &account, &oauth_account)?;
        } else {
            write_prepared_account_bundle_to_dir(auth_dir, &account)?;
        }
    } else {
        write_prepared_account_bundle_to_dir(auth_dir, &account)?;
    }
    Ok(account)
}

async fn prepare_account_for_injection_from_auth_dir_impl(
    account_id: &str,
    auth_dir: Option<&Path>,
    retry_known_reauth: bool,
) -> Result<CodexAccount, String> {
    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_agent_identity_auth() {
        return Err("Tài khoản Agent Identity chỉ dùng cho Dịch vụ API, không mở ứng dụng hay CLI được".to_string());
    }
    if account.is_web_session_auth() {
        return Err("Tài khoản Web Session chỉ xem được hạn mức, không mở ứng dụng hay CLI được".to_string());
    }
    clear_refresh_token_reused_state(&mut account)?;
    if let Err(err) = clear_stale_missing_refresh_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Không xoá được dấu cần đăng nhập lại đã cũ do thiếu refresh_token, tiếp tục chuẩn bị thông tin đăng nhập: account_id={}, error={}",
            account.id, err
        ));
    }
    if let Err(err) = clear_stale_id_token_reauth(&mut account) {
        logger::log_warn(&format!(
            "Không xoá được dấu cần đăng nhập lại kiểu cũ của id_token, tiếp tục chuẩn bị thông tin đăng nhập: account_id={}, error={}",
            account.id, err
        ));
    }
    if account.is_api_key_auth() {
        if let Some(dir) = auth_dir {
            if normalize_optional_ref(account.bound_oauth_account_id.as_deref()).is_some() {
                let oauth_account = refresh_bound_oauth_account_for_api_key(
                    &account,
                    "prepare",
                    false,
                    retry_known_reauth,
                )
                .await?;
                write_api_key_account_bundle_with_oauth_to_dir(dir, &account, &oauth_account)?;
            } else {
                write_prepared_account_bundle_to_dir(dir, &account)?;
            }
        }
        return Ok(account);
    }
    if !managed_account_refresh_needed_for_request(&account, false, retry_known_reauth) {
        if let Some(dir) = auth_dir {
            write_prepared_account_bundle_to_dir(dir, &account)?;
        }
        return Ok(account);
    }

    let lock = codex_token_lock_for(account_id);
    let _guard = lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(account_id, "prepare").await?;
    let account = refresh_managed_account_locked(
        account_id,
        false,
        "prepare",
        None,
        false,
        retry_known_reauth,
    )
    .await?;
    if let Some(dir) = auth_dir {
        write_prepared_account_bundle_to_dir(dir, &account)?;
    }
    Ok(account)
}

pub async fn prepare_account_for_injection(account_id: &str) -> Result<CodexAccount, String> {
    prepare_account_for_injection_from_store(account_id).await
}

/// Prepare the account in the account library only;
/// adopt the newest valid official credentials before refreshing.
pub async fn prepare_account_for_injection_from_store(
    account_id: &str,
) -> Result<CodexAccount, String> {
    if let Some(account) = load_account(account_id) {
        reject_chatgpt_plan_client_injection(&account)?;
    }
    ensure_managed_account_fresh(account_id).await
}

fn switch_account_with_prepared(
    account_id: &str,
    account_for_write: CodexAccount,
) -> Result<CodexAccount, String> {
    let codex_home = get_codex_home();
    let auth_path = codex_home.join("auth.json");
    logger::log_info(&format!(
        "[Codex đổi tài khoản] Bắt đầu đổi: account_id={}, email={}, target_dir={}",
        account_for_write.id,
        account_for_write.email,
        codex_home.display()
    ));
    write_prepared_account_bundle_to_dir(&codex_home, &account_for_write)?;
    logger::log_info(&format!(
        "[Codex đổi tài khoản] Đã thay thông tin đăng nhập trong thư mục: target_dir={}, target_file={}",
        codex_home.display(),
        auth_path.display()
    ));
    sync_default_codex_account_to_wsl(&account_for_write.id, |wsl_dir| {
        write_prepared_account_bundle_to_dir(wsl_dir, &account_for_write)
    });

    let mut index = load_account_index();
    index.current_account_id = Some(account_id.to_string());
    save_account_index(&index)?;

    let mut updated_account = account_for_write.clone();
    updated_account.update_last_used();
    updated_account.last_switched_at = Some(updated_account.last_used);
    save_account(&updated_account)?;

    logger::log_info(&format!("Đã chuyển sang tài khoản Codex: {}", updated_account.email));

    Ok(updated_account)
}

async fn activate_provider_gateway_after_switch_if_needed(
    base_dir: &Path,
    account: &CodexAccount,
    prepared_oauth: Option<&CodexAccount>,
) -> Result<(), String> {
    if crate::modules::codex_local_access::account_requires_provider_gateway(account) {
        logger::log_info(&format!(
            "[Codex đổi tài khoản] Chuẩn bị cấu hình gateway nhà cung cấp cho phiên bản: account_id={}, target_dir={}",
            account.id,
            base_dir.display()
        ));
        crate::modules::codex_local_access::activate_provider_gateway_for_dir_with_prepared_oauth(
            base_dir,
            &account.id,
            prepared_oauth,
        )
        .await?;
        crate::modules::codex_cli_daemon::after_provider_gateway_profile_write(base_dir, &account.id);
        return Ok(());
    }

    if crate::modules::codex_local_access::account_requires_bound_oauth_local_gateway(account) {
        logger::log_info(&format!(
            "[Codex đổi tài khoản] Tài khoản API Key gắn OAuth và tắt image_generation, bật gateway Responses trên máy: account_id={}, target_dir={}",
            account.id,
            base_dir.display()
        ));
        crate::modules::codex_local_access::ensure_bound_oauth_local_gateway_for_dir(
            base_dir,
            &account.id,
        )
        .await?;
        return Ok(());
    }

    crate::modules::codex_local_access::stop_provider_gateways_for_profile(base_dir).await;
    Ok(())
}

/// If the import contains the active account, switch to it again so the running client does not keep old credentials.
/// Returns the account when that worked. A failure is only logged; the import still succeeded.
pub async fn reactivate_if_imported_matches_current(
    imported: &[CodexAccount],
) -> Option<CodexAccount> {
    let current_id = load_account_index().current_account_id?;
    if !imported
        .iter()
        .any(|account| account.id.as_str() == current_id.as_str())
    {
        return None;
    }

    match switch_account_managed(&current_id).await {
        Ok(account) => {
            logger::log_info(&format!(
                "[Codex nhập tài khoản] Đã kích hoạt lại tài khoản hiện tại: id={}, email={}",
                account.id, account.email
            ));
            Some(account)
        }
        Err(error) => {
            logger::log_error(&format!(
                "[Codex nhập tài khoản] Không kích hoạt lại được tài khoản hiện tại (đã nhập xong): id={}, error={}",
                current_id, error
            ));
            None
        }
    }
}

enum PreparedCodexAccountSwitch {
    Account(CodexAccount),
    ApiKeyWithOauth {
        api_key_account: CodexAccount,
        oauth_account: CodexAccount,
    },
}

async fn prepare_account_switch_locked(
    account_id: &str,
    retry_known_reauth: bool,
) -> Result<PreparedCodexAccountSwitch, String> {
    let account = load_account_after_index_repair(account_id)
        .ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_agent_identity_auth() {
        return Err("Tài khoản Agent Identity chỉ dùng cho Dịch vụ API, không chuyển như tài khoản thường được".to_string());
    }
    if account.is_web_session_auth() {
        return Err("Tài khoản Web Session chỉ xem được hạn mức, không chuyển hay mở như tài khoản thường được".to_string());
    }
    if account.is_api_key_auth() {
        if normalize_optional_ref(account.bound_oauth_account_id.as_deref()).is_none() {
            return Ok(PreparedCodexAccountSwitch::Account(account));
        }
        let oauth_account = refresh_bound_oauth_account_for_api_key_locked(
            &account,
            "switch",
            true,
            retry_known_reauth,
        )
        .await?;
        return Ok(PreparedCodexAccountSwitch::ApiKeyWithOauth {
            api_key_account: account,
            oauth_account,
        });
    }

    let account =
        refresh_managed_account_locked(account_id, false, "switch", None, true, retry_known_reauth)
            .await?;
    let account = validate_managed_account_for_client_locked(account, "switch").await?;
    Ok(PreparedCodexAccountSwitch::Account(account))
}

fn prepare_freshly_reauthorized_account_switch_local_locked(
    account_id: &str,
    expected_token_generation: u64,
) -> Result<CodexAccount, String> {
    let account = load_account_after_index_repair(account_id)
        .ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth()
        || account.is_agent_identity_auth()
        || account.is_web_session_auth()
    {
        return Err("Đổi nhanh sau khi đăng nhập lại chỉ dùng cho tài khoản OAuth thường".to_string());
    }
    if account.token_generation != expected_token_generation {
        return Err("Thông tin đăng nhập của tài khoản đã thay đổi sau khi đăng nhập lại, đã dừng tự đổi. Hãy bấm chuyển lại.".to_string());
    }
    if codex_oauth::is_token_expired(&account.tokens.access_token) {
        return Err("access_token nhận được sau khi đăng nhập lại đã hết hạn hoặc không hợp lệ, đã dừng tự đổi tài khoản.".to_string());
    }
    Ok(account)
}

async fn prepare_freshly_reauthorized_account_switch_locked(
    account_id: &str,
    expected_token_generation: u64,
) -> Result<PreparedCodexAccountSwitch, String> {
    let account = prepare_freshly_reauthorized_account_switch_local_locked(
        account_id,
        expected_token_generation,
    )?;
    let account = validate_managed_account_for_client_locked(account, "reauth-switch").await?;
    Ok(PreparedCodexAccountSwitch::Account(account))
}

async fn commit_account_switch_locked(
    account_id: &str,
    prepared: PreparedCodexAccountSwitch,
) -> Result<CodexAccount, String> {
    match prepared {
        PreparedCodexAccountSwitch::Account(account) => {
            let updated_account = switch_account_with_prepared(account_id, account)?;
            let codex_home = get_codex_home();
            activate_provider_gateway_after_switch_if_needed(&codex_home, &updated_account, None).await?;
            Ok(updated_account)
        }
        PreparedCodexAccountSwitch::ApiKeyWithOauth {
            api_key_account: account,
            oauth_account,
        } => {
            let codex_home = get_codex_home();
            let auth_path = codex_home.join("auth.json");
            logger::log_info(&format!(
                "[Codex đổi tài khoản] Bắt đầu đổi tài khoản API Key gắn OAuth: api_account_id={}, oauth_account_id={}, target_dir={}",
                account.id,
                oauth_account.id,
                codex_home.display()
            ));
            write_api_key_account_bundle_with_oauth_to_dir(&codex_home, &account, &oauth_account)?;
            logger::log_info(&format!(
                "[Codex đổi tài khoản] Đã thay thông tin đăng nhập trong thư mục: target_dir={}, target_file={}",
                codex_home.display(),
                auth_path.display()
            ));
            sync_default_codex_account_to_wsl(&account.id, |wsl_dir| {
                write_api_key_account_bundle_with_oauth_to_dir(wsl_dir, &account, &oauth_account)
            });

            let mut index = load_account_index();
            index.current_account_id = Some(account_id.to_string());
            save_account_index(&index)?;

            let mut updated_account = account.clone();
            updated_account.update_last_used();
    updated_account.last_switched_at = Some(updated_account.last_used);
            save_account(&updated_account)?;

            logger::log_info(&format!(
                "Đã chuyển sang tài khoản Codex API Key: {}, đăng nhập gắn với OAuth: {}",
                updated_account.email, oauth_account.email
            ));

            activate_provider_gateway_after_switch_if_needed(
                &codex_home,
                &updated_account,
                Some(&oauth_account),
            )
            .await?;

            Ok(updated_account)
        }
    }
}

pub async fn switch_account_managed(account_id: &str) -> Result<CodexAccount, String> {
    switch_account_managed_with_before_commit(account_id, || async { Ok(()) }).await
}

/// Switch: sync the current official credentials and prepare the target first, then stop Codex and commit.
/// If preparing fails, the client stays open. If `before_commit` fails, neither auth.json, the keyring nor
/// the current account changes.
pub async fn switch_account_managed_with_before_commit<F, Fut>(
    account_id: &str,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    switch_account_managed_with_before_commit_options(account_id, false, before_commit).await
}

pub async fn switch_account_managed_with_before_commit_and_revalidation_options<F, Fut>(
    account_id: &str,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    switch_account_managed_with_before_commit_options(account_id, true, before_commit).await
}

/// Switch after a successful repeated sign-in.
///
/// The new token was just saved, so do not sync from the old running client or rotate refresh_token again. Check the token
/// generation and the access_token expiry before stopping the old runtime. id_token is saved but never blocks.
pub async fn switch_account_managed_after_reauth_with_before_commit<F, Fut>(
    account_id: &str,
    expected_token_generation: u64,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    switch_account_managed_after_reauth_with_before_commit_options(
        account_id,
        expected_token_generation,
        before_commit,
    )
    .await
}

pub async fn switch_account_managed_after_reauth_with_before_commit_options<F, Fut>(
    account_id: &str,
    expected_token_generation: u64,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    crate::modules::codex_auth_diagnostic::log_event(
        "reauth_switch_start",
        serde_json::json!({
            "account_id": account_id,
            "expected_token_generation": expected_token_generation,
        }),
    );
    let _switch_guard = CODEX_ACCOUNT_SWITCH_LOCK.lock().await;
    let token_lock = codex_token_lock_for(account_id);
    let _token_guard = token_lock.lock().await;
    let _file_guard = acquire_codex_token_refresh_file_lock(account_id, "reauth-switch").await?;
    let prepared =
        prepare_freshly_reauthorized_account_switch_locked(account_id, expected_token_generation)
            .await?;
    before_commit().await?;
    let result = commit_account_switch_locked(account_id, prepared).await;
    crate::modules::codex_auth_diagnostic::log_event(
        "reauth_switch_finished",
        match &result {
            Ok(account) => serde_json::json!({
                "account_id": account.id,
                "success": true,
                "token_generation": account.token_generation,
                "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&account.tokens),
            }),
            Err(error) => serde_json::json!({
                "account_id": account_id,
                "success": false,
                "error": error,
            }),
        },
    );
    result
}

pub async fn switch_account_managed_with_before_commit_options<F, Fut>(
    account_id: &str,
    retry_known_reauth: bool,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    switch_account_managed_with_before_commit_internal(
        account_id,
        retry_known_reauth,
        before_commit,
    )
    .await
}
async fn switch_account_managed_with_before_commit_internal<F, Fut>(
    account_id: &str,
    retry_known_reauth: bool,
    before_commit: F,
) -> Result<CodexAccount, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let _switch_guard = CODEX_ACCOUNT_SWITCH_LOCK.lock().await;
    if let Some(account) = load_account(account_id) {
        reject_chatgpt_plan_client_injection(&account)?;
    }
    sync_active_official_account_before_switch().await?;

    let switch_lock_account_id = load_account_after_index_repair(account_id)
        .ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))
        .map(|account| {
            if account.is_api_key_auth() {
                account
                    .bound_oauth_account_id
                    .clone()
                    .unwrap_or_else(|| account.id.clone())
            } else {
                account.id.clone()
            }
        })?;
    // Keep the token lock through preparation, stopping the old runtime, and
    // the final auth.json/keyring commit. Otherwise a background refresh can
    // update the account store between those phases and the prepared stale
    // snapshot would overwrite the fresh token during commit.
    let token_lock = codex_token_lock_for(&switch_lock_account_id);
    let _token_guard = token_lock.lock().await;
    let _file_guard =
        acquire_codex_token_refresh_file_lock(&switch_lock_account_id, "switch").await?;
    // Prepare the target first. The account's token lock orders refresh and write,
    // but another instance using the same OAuth account does not block the switch.
    let prepared = prepare_account_switch_locked(account_id, retry_known_reauth).await?;
    // Close the old runtime and commit only after the target credentials passed the check and were saved.
    before_commit().await?;
    commit_account_switch_locked(account_id, prepared).await
}
