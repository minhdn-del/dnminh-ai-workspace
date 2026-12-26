async fn finish_account_profile_refresh(
    account: CodexAccount,
    profile_result: Result<(Option<String>, Option<String>, Option<String>), String>,
) -> Result<CodexAccount, String> {
    let (account_name, account_structure, account_id_from_remote) = profile_result?;

    tokio::task::spawn_blocking(move || {
        persist_codex_account_profile(
            &account,
            account_name,
            account_structure,
            account_id_from_remote,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

fn persist_codex_account_profile(
    account: &CodexAccount,
    name: Option<String>,
    structure: Option<String>,
    remote_id: Option<String>,
) -> Result<CodexAccount, String> {
    let _guard = CODEX_ACCOUNT_MUTATION_LOCK
        .lock()
        .map_err(|_| "CODEX_PROFILE_WRITE_LOCK_POISONED".to_string())?;
    let mut current =
        load_account(&account.id).ok_or_else(|| "CODEX_STALE_ACCOUNT".to_string())?;
    if merge_codex_account_profile(&mut current, account, name, structure, remote_id) {
        save_account_with_tombstone_guard(&current)?;
    }
    Ok(current)
}

async fn refresh_account_profile_once(account_id: &str) -> Result<CodexAccount, String> {
    let account = prepare_account_for_injection(account_id).await?;
    if account.is_api_key_auth() || account.is_agent_identity_auth() {
        return Ok(account);
    }

    let profile_result = fetch_remote_account_profile(&account).await;
    finish_account_profile_refresh(account, profile_result).await
}

fn merge_codex_account_profile(
    current: &mut CodexAccount,
    original: &CodexAccount,
    name: Option<String>,
    structure: Option<String>,
    remote_id: Option<String>,
) -> bool {
    if current.token_generation != original.token_generation
        || current.tokens.access_token != original.tokens.access_token
        || current.account_id != original.account_id
    {
        return false;
    }
    let mut changed = false;
    for (field, initial, value) in [
        (&mut current.account_name, &original.account_name, name),
        (
            &mut current.account_structure,
            &original.account_structure,
            structure,
        ),
        (&mut current.account_id, &original.account_id, remote_id),
    ] {
        if let Some(value) = normalize_optional_value(value) {
            if field == initial && field.as_deref() != Some(value.as_str()) {
                *field = Some(value);
                changed = true;
            }
        }
    }
    changed
}

pub async fn refresh_account_profile(account_id: &str) -> Result<CodexAccount, String> {
    tokio::time::timeout(
        Duration::from_secs(30),
        refresh_account_profile_once(account_id),
    )
    .await
    .map_err(|_| "CODEX_PROFILE_REFRESH_TIMEOUT".to_string())?
}

pub fn upsert_account(tokens: CodexTokens) -> Result<CodexAccount, String> {
    upsert_account_with_hints(tokens, None, None)
}

/// The selected OAuth proxy is written with the tokens, before any quota call.
pub fn upsert_account_with_proxy(
    tokens: CodexTokens,
    proxy_url: String,
) -> Result<CodexAccount, String> {
    let normalized = crate::modules::codex_proxy_runtime::normalize_binding(&proxy_url)?;
    upsert_account_with_hints_and_reauth_target(tokens, None, None, None, None, Some(normalized))
}

fn build_agent_identity_account_draft(
    identity: CodexAgentIdentity,
) -> Result<CodexAccount, String> {
    let identity = normalize_agent_identity(identity)?;
    let email = identity
        .email
        .clone()
        .unwrap_or_else(|| identity.chatgpt_user_id.clone());
    let account_storage_id =
        build_agent_identity_account_id(&identity.account_id, &identity.chatgpt_user_id);
    let mut account = CodexAccount::new(
        account_storage_id,
        email,
        CodexTokens {
            id_token: String::new(),
            access_token: String::new(),
            refresh_token: None,
        },
    );
    account.agent_identity = Some(identity.clone());
    account.user_id = Some(identity.chatgpt_user_id.clone());
    account.account_id = Some(identity.account_id.clone());
    account.plan_type = identity.plan_type.clone();
    Ok(account)
}

pub fn upsert_agent_identity_account(identity: CodexAgentIdentity) -> Result<CodexAccount, String> {
    let draft = build_agent_identity_account_draft(identity)?;
    let identity = draft
        .agent_identity
        .clone()
        .ok_or("Thông tin Agent Identity đang trống")?;
    let account_storage_id = draft.id.clone();
    let mut index = load_account_index();
    let legacy_account_storage_id = build_legacy_agent_identity_account_id(&identity.account_id);
    let legacy_account = load_account(&legacy_account_storage_id).filter(|account| {
        account.agent_identity.as_ref().is_some_and(|stored| {
            stored.account_id.trim() == identity.account_id
                && stored.chatgpt_user_id.trim() == identity.chatgpt_user_id
        })
    });
    let mut account = load_account(&account_storage_id)
        .or(legacy_account)
        .unwrap_or(draft);
    account.email = identity
        .email
        .clone()
        .unwrap_or_else(|| identity.chatgpt_user_id.clone());
    account.auth_mode = CodexAuthMode::OAuth;
    account.openai_api_key = None;
    account.api_base_url = None;
    account.agent_identity = Some(identity.clone());
    account.user_id = Some(identity.chatgpt_user_id.clone());
    account.account_id = Some(identity.account_id.clone());
    account.plan_type = identity.plan_type.clone();
    account.tokens = CodexTokens {
        id_token: String::new(),
        access_token: String::new(),
        refresh_token: None,
    };
    account.requires_reauth = false;
    account.reauth_reason = None;
    account.authorization_status = None;
    account.update_last_used();
    save_account_from_user_action(&mut account)?;

    if let Some(summary) = index.accounts.iter_mut().find(|item| item.id == account.id) {
        summary.email = account.email.clone();
        summary.plan_type = account.plan_type.clone();
        summary.last_used = account.last_used;
    } else {
        index.accounts.push(CodexAccountSummary {
            id: account.id.clone(),
            email: account.email.clone(),
            plan_type: account.plan_type.clone(),
            subscription_active_until: account.subscription_active_until.clone(),
            created_at: account.created_at,
            last_used: account.last_used,
        });
    }
    save_account_index(&index)?;
    Ok(account)
}

pub fn upsert_account_for_reauth(
    tokens: CodexTokens,
    target_account_id: &str,
) -> Result<CodexAccount, String> {
    upsert_account_with_hints_and_reauth_target(
        tokens,
        None,
        None,
        None,
        Some(target_account_id),
        None,
    )
}

pub fn upsert_api_key_account(
    api_key: String,
    api_base_url: Option<String>,
    api_provider_mode: Option<CodexApiProviderMode>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_model_catalog: Vec<String>,
    api_sync_model_catalog_to_codex: Option<bool>,
    api_wire_api: Option<String>,
    api_supports_websockets: bool,
    api_supports_vision: bool,
    api_model_vision_support: std::collections::HashMap<String, bool>,
    api_vision_routing_model: Option<String>,
    account_name: Option<String>,
    api_model_context_windows: Option<HashMap<String, i64>>,
    api_auth_scheme: Option<String>,
) -> Result<CodexAccount, String> {
    let (api_key, api_base_url) = validate_api_key_credentials(&api_key, api_base_url.as_deref())?;
    let provider_config = resolve_api_provider_config(
        api_base_url.as_deref(),
        api_provider_mode,
        api_provider_id.as_deref(),
        api_provider_name.as_deref(),
    )?;
    let account_id = build_api_key_account_id(&api_key);
    let account_name = normalize_optional_value(account_name);
    // Initialize legacy storage before taking the lock. Re-read the saved
    // index under the lock so a parallel Key import cannot lose its row.
    let initial_index = load_account_index_inner(false)?;
    let _guard = CODEX_ACCOUNT_MUTATION_LOCK
        .lock()
        .map_err(|_| "Khoá ghi tài khoản Codex bị hỏng".to_string())?;
    let mut index = read_saved_account_index()?.unwrap_or(initial_index);

    let mut account = if let Some(mut acc) = load_account(&account_id) {
        let sync_model_catalog_to_codex =
            api_sync_model_catalog_to_codex.unwrap_or(acc.api_sync_model_catalog_to_codex);
        apply_api_key_fields(
            &mut acc,
            &api_key,
            provider_config.clone(),
            api_model_catalog.clone(),
            sync_model_catalog_to_codex,
            api_wire_api.clone(),
            api_supports_websockets,
            api_supports_vision,
            api_model_vision_support.clone(),
            api_vision_routing_model.clone(),
            api_model_context_windows.clone(),
            api_auth_scheme.clone(),
        );
        if acc.email.trim().is_empty() {
            acc.email = build_api_key_email(&api_key);
        }
        if let Some(name) = account_name.clone() {
            acc.account_name = Some(name);
        }
        acc.update_last_used();
        acc
    } else {
        let mut acc = CodexAccount::new_api_key(
            account_id.clone(),
            build_api_key_email(&api_key),
            api_key,
            provider_config.mode.clone(),
            provider_config.base_url.clone(),
            provider_config.provider_id.clone(),
            provider_config.provider_name.clone(),
            normalize_api_model_catalog(api_model_catalog.clone()),
        );
        acc.plan_type = Some(API_KEY_LOGIN_PLAN_TYPE.to_string());
        acc.account_name = account_name;
        acc.api_sync_model_catalog_to_codex = api_sync_model_catalog_to_codex.unwrap_or(false);
        acc.api_wire_api = normalize_api_wire_api(api_wire_api.clone());
        acc.api_auth_scheme = api_auth_scheme.clone();
        acc.api_supports_websockets = api_supports_websockets;
        let _ = normalize_api_key_websocket_capability(&mut acc);
        acc.api_supports_vision = api_supports_vision;
        acc.api_model_vision_support = normalize_api_model_vision_support(api_model_vision_support);
        acc.api_vision_routing_model = normalize_optional_value(api_vision_routing_model);
        acc
    };

    account.auth_mode = CodexAuthMode::Apikey;
    let _ = enforce_deepseek_responses_account(&mut account);
    let _ = upgrade_opencode_go_model_catalog(&mut account);
    if api_model_context_windows.is_some() || !account.api_model_context_windows.is_empty() {
        account.api_model_context_windows = normalize_api_model_context_windows(
            api_model_context_windows.unwrap_or_else(|| account.api_model_context_windows.clone()),
            &account.api_model_catalog,
            &account.api_model_mappings,
        );
    }
    save_account_from_user_action_unlocked(&mut account)?;

    if let Some(summary) = index.accounts.iter_mut().find(|item| item.id == account.id) {
        summary.email = account.email.clone();
        summary.plan_type = account.plan_type.clone();
        summary.subscription_active_until = account.subscription_active_until.clone();
        summary.last_used = account.last_used;
    } else {
        index.accounts.push(CodexAccountSummary {
            id: account.id.clone(),
            email: account.email.clone(),
            plan_type: account.plan_type.clone(),
            subscription_active_until: account.subscription_active_until.clone(),
            created_at: account.created_at,
            last_used: account.last_used,
        });
    }

    save_account_index(&index)?;

    logger::log_info(&format!(
        "Đã lưu tài khoản Codex API Key: account_id={}, email={}, has_base_url={}",
        account.id,
        account.email,
        normalize_optional_ref(account.api_base_url.as_deref()).is_some()
    ));
    Ok(account)
}

fn upsert_account_with_hints(
    tokens: CodexTokens,
    account_id_hint: Option<String>,
    organization_id_hint: Option<String>,
) -> Result<CodexAccount, String> {
    upsert_account_with_hints_and_reauth_target(
        tokens,
        account_id_hint,
        organization_id_hint,
        None,
        None,
        None,
    )
}

fn upsert_account_with_import_hints(
    tokens: CodexTokens,
    account_id_hint: Option<String>,
    organization_id_hint: Option<String>,
    subscription_active_until_hint: Option<String>,
) -> Result<CodexAccount, String> {
    upsert_account_with_hints_and_reauth_target(
        tokens,
        account_id_hint,
        organization_id_hint,
        subscription_active_until_hint,
        None,
        None,
    )
}

/// Reauthorization identity verification prefers the target's still-parseable
/// saved tokens: cached identity fields can go stale after legacy imports,
/// while the saved id/access tokens keep the authoritative claims.
fn verified_oauth_identity_fields(
    target: &CodexAccount,
) -> (Option<String>, Option<String>, Option<String>) {
    if let Ok((_, user_id, _, _, id_token_account_id, id_token_org_id)) =
        extract_user_info(&target.tokens.id_token)
    {
        let account_id = normalize_optional_value(
            extract_chatgpt_account_id_from_access_token(&target.tokens.access_token)
                .or(id_token_account_id),
        );
        let organization_id = normalize_optional_value(
            extract_chatgpt_organization_id_from_access_token(&target.tokens.access_token)
                .or(id_token_org_id),
        );
        return (normalize_optional_value(user_id), account_id, organization_id);
    }
    (
        normalize_optional_value(target.user_id.clone()),
        normalize_optional_value(target.account_id.clone()),
        normalize_optional_value(target.organization_id.clone()),
    )
}

fn oauth_reauth_matches_user_and_workspace(
    target: &CodexAccount,
    user_id: Option<&str>,
    account_id: Option<&str>,
    organization_id: Option<&str>,
) -> bool {
    let (verified_user_id, verified_account_id, verified_organization_id) =
        verified_oauth_identity_fields(target);
    let matches_id = |stored: Option<&str>, received: Option<&str>| {
        let stored = normalize_optional_ref(stored);
        stored.is_some() && stored == normalize_optional_ref(received)
    };
    let organization_matches = match (
        normalize_optional_ref(verified_organization_id.as_deref()),
        normalize_optional_ref(organization_id),
    ) {
        (Some(stored), Some(received)) => stored == received,
        _ => true,
    };
    !target.is_web_session_auth()
        && matches_id(verified_user_id.as_deref(), user_id)
        && matches_id(verified_account_id.as_deref(), account_id)
        && organization_matches
}

fn resolve_reauth_target_account_id(
    target_account_id: Option<&str>,
    email: &str,
    user_id: Option<&str>,
    account_id: Option<&str>,
    organization_id: Option<&str>,
    generated_id: &str,
    index_accounts: &[CodexAccountSummary],
) -> Result<Option<String>, String> {
    let Some(target_id) = normalize_optional_ref(target_account_id) else {
        return Ok(None);
    };
    let target =
        load_account(&target_id).ok_or_else(|| format!("Tài khoản cần đăng nhập lại không tồn tại: {}", target_id))?;
    if target.is_api_key_auth() {
        return Err("Tài khoản API Key không đăng nhập lại bằng OAuth được".to_string());
    }
    if !target.email.trim().is_empty() && !target.email.eq_ignore_ascii_case(email) {
        if !is_oauth_identity_candidate(&target)
            || !oauth_reauth_matches_user_and_workspace(&target, user_id, account_id, organization_id)
        {
            return Err(format!(
                "CODEX_OAUTH_RESTART_REQUIRED: email không khớp khi đăng nhập lại: tài khoản cần dùng là {}, lần này đăng nhập bằng {}",
                target.email, email
            ));
        }
        // If the new address already belongs to another record, signing in again never takes that record over:
        // the target is updated in place and the user handles the conflict.
        if index_accounts.iter().any(|item| {
            item.id != target_id
                && item.id != target.id
                && item.email.trim().eq_ignore_ascii_case(email.trim())
        }) {
            return Err(format!(
                "CODEX_OAUTH_RESTART_REQUIRED: tài khoản Codex đã tồn tại: {}",
                email
            ));
        }
        // Signing in again removes duplicates under the derived id; confirm whose record it is when the email changed.
        if generated_id != target_id
            && load_account(generated_id).is_some_and(|duplicate| {
                !is_oauth_identity_candidate(&duplicate)
                    || !oauth_reauth_matches_user_and_workspace(
                        &duplicate,
                        user_id,
                        account_id,
                        organization_id,
                    )
            })
        {
            return Err("CODEX_OAUTH_RESTART_REQUIRED: tài khoản ứng với email mới xung đột với danh tính đăng nhập lại".into());
        }
    }
    // A mixed record from older versions keeps its file and references; this sign-in is saved as a separate OAuth account.
    if !is_oauth_identity_candidate(&target) {
        return Ok(None);
    }
    let id = if target.id.trim().is_empty() {
        target_id
    } else {
        target.id
    };
    Ok(Some(id))
}

fn upsert_account_with_hints_and_reauth_target(
    mut tokens: CodexTokens,
    account_id_hint: Option<String>,
    organization_id_hint: Option<String>,
    subscription_active_until_hint: Option<String>,
    reauth_target_account_id: Option<&str>,
    selected_proxy: Option<String>,
) -> Result<CodexAccount, String> {
    crate::modules::codex_auth_diagnostic::log_event(
        if reauth_target_account_id.is_some() {
            "reauth_upsert_start"
        } else {
            "oauth_account_upsert_start"
        },
        serde_json::json!({
            "reauth_target_account_id": reauth_target_account_id,
            "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&tokens),
        }),
    );
    let (
        email,
        user_id,
        plan_type,
        token_subscription_active_until,
        id_token_account_id,
        id_token_org_id,
    ) = extract_user_info(&tokens.id_token)?;
    let subscription_active_until = normalize_optional_value(
        subscription_active_until_hint.or(token_subscription_active_until),
    );
    let account_id = normalize_optional_value(
        extract_chatgpt_account_id_from_access_token(&tokens.access_token)
            .or(id_token_account_id)
            .or(account_id_hint),
    );
    let organization_id = normalize_optional_value(
        extract_chatgpt_organization_id_from_access_token(&tokens.access_token)
            .or(id_token_org_id)
            .or(organization_id_hint),
    );

    // Prepare legacy storage first, then read and update the current index while
    // holding the same lock as imports, credential refresh and deletion.
    let initial_index = load_account_index_inner(false)?;
    let _guard = CODEX_ACCOUNT_MUTATION_LOCK
        .lock()
        .map_err(|_| "Khoá ghi tài khoản Codex bị hỏng".to_string())?;
    let mut index = read_saved_account_index()?.unwrap_or(initial_index);
    let generated_id =
        build_account_storage_id(&email, account_id.as_deref(), organization_id.as_deref());
    let reauth_target = resolve_reauth_target_account_id(
        reauth_target_account_id,
        &email,
        user_id.as_deref(),
        account_id.as_deref(),
        organization_id.as_deref(),
        &generated_id,
        &index.accounts,
    )?;
    let has_reauth_target = reauth_target.is_some();

    // A repeated sign-in started from an account card must update that very account.
    let existing_id = reauth_target
        .or_else(|| {
            find_existing_account_id(
                &index,
                &email,
                account_id.as_deref(),
                organization_id.as_deref(),
            )
        })
        .unwrap_or_else(|| generated_id.clone());

    let mut account = if let Some(mut acc) = load_account(&existing_id) {
        tokens = retain_existing_refresh_token_if_missing(tokens, Some(&acc));
        acc.tokens = tokens;
        mark_token_chain_updated(&mut acc);
        acc.auth_mode = CodexAuthMode::OAuth;
        acc.agent_identity = None;
        acc.authorization_status = None;
        acc.openai_api_key = None;
        acc.api_base_url = None;
        acc.api_provider_mode = CodexApiProviderMode::OpenaiBuiltin;
        acc.api_provider_id = None;
        acc.api_provider_name = None;
        acc.bound_oauth_account_id = None;
        acc.bound_oauth_use_local_gateway = false;
        if has_reauth_target {
            acc.email.clone_from(&email);
        }
        acc.user_id = user_id;
        acc.plan_type = plan_type.clone();
        acc.subscription_active_until = subscription_active_until.clone();
        acc.account_id = account_id.clone();
        acc.organization_id = organization_id.clone();
        acc.update_last_used();
        acc
    } else {
        tokens = retain_existing_refresh_token_if_missing(tokens, None);
        let mut acc = CodexAccount::new(existing_id.clone(), email.clone(), tokens);
        mark_token_chain_updated(&mut acc);
        acc.auth_mode = CodexAuthMode::OAuth;
        acc.agent_identity = None;
        acc.authorization_status = None;
        acc.openai_api_key = None;
        acc.api_base_url = None;
        acc.api_provider_mode = CodexApiProviderMode::OpenaiBuiltin;
        acc.api_provider_id = None;
        acc.api_provider_name = None;
        acc.bound_oauth_account_id = None;
        acc.bound_oauth_use_local_gateway = false;
        acc.user_id = user_id;
        acc.plan_type = plan_type.clone();
        acc.subscription_active_until = subscription_active_until.clone();
        acc.account_id = account_id.clone();
        acc.organization_id = organization_id.clone();

        index.accounts.retain(|item| item.id != existing_id);
        index.accounts.push(CodexAccountSummary {
            id: existing_id.clone(),
            email: email.clone(),
            plan_type: plan_type.clone(),
            subscription_active_until: subscription_active_until.clone(),
            created_at: acc.created_at,
            last_used: acc.last_used,
        });
        acc
    };

    // OAuth has replaced the credential chain, so an earlier login_required from an old client page no longer applies.
    // Do not rely on reauth_target alone: a sign-in started from the OAuth entry has no card id but still reuses the record.

    // The remote refusal described the old access_token. Keeping it would make the sidecar reject the new credentials.
    // Quota, rate limit and network errors are kept and refreshed separately.
    if account_has_remote_api_auth_rejection(&account) {
        account.quota_error = None;
    }

    if let Some(proxy) = selected_proxy {
        account.egress_proxy_url = Some(proxy);
        account.egress_proxy_disabled = false;
        account.egress_proxy_client_defaults = false;
    }

    // Save the replacement before removing an existing duplicate.
    save_account_from_user_action_unlocked(&mut account)?;

    if has_reauth_target && generated_id != account.id {
        let removed_duplicate = index.accounts.iter().any(|item| item.id == generated_id);
        if removed_duplicate {
            index.accounts.retain(|item| item.id != generated_id);
            if index.current_account_id.as_deref() == Some(generated_id.as_str()) {
                index.current_account_id = Some(account.id.clone());
            }
            if let Err(err) = delete_account_file_unlocked(&generated_id) {
                logger::log_warn(&format!(
                    "Không dọn được tệp tài khoản trùng sau khi đăng nhập lại Codex: duplicate_id={}, target_id={}, error={}",
                    generated_id, account.id, err
                ));
            } else {
                logger::log_info(&format!(
                    "Đã dọn tài khoản trùng sau khi đăng nhập lại Codex: duplicate_id={}, target_id={}",
                    generated_id, account.id
                ));
            }
        }
    }

    if let Some(summary) = index.accounts.iter_mut().find(|a| a.id == account.id) {
        summary.email = account.email.clone();
        summary.plan_type = account.plan_type.clone();
        summary.subscription_active_until = account.subscription_active_until.clone();
        summary.last_used = account.last_used;
    } else {
        index.accounts.push(CodexAccountSummary {
            id: account.id.clone(),
            email: account.email.clone(),
            plan_type: account.plan_type.clone(),
            subscription_active_until: account.subscription_active_until.clone(),
            created_at: account.created_at,
            last_used: account.last_used,
        });
    }

    save_account_index(&index)?;

    logger::log_info(&format!(
        "Đã lưu tài khoản Codex: email={}, account_id={:?}, organization_id={:?}",
        email, account_id, organization_id
    ));

    crate::modules::codex_auth_diagnostic::log_event(
        if has_reauth_target {
            "reauth_upsert_saved"
        } else {
            "oauth_account_upsert_saved"
        },
        serde_json::json!({
            "account_id": account.id,
            "email": account.email,
            "account_id_claim": account.account_id,
            "organization_id": account.organization_id,
            "token_generation": account.token_generation,
            "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&account.tokens),
            "requires_reauth": account.requires_reauth,
        }),
    );

    Ok(account)
}

/// Update plan_type in the index so a quota refresh also updates the plan label
pub fn update_account_plan_type_in_index(
    account_id: &str,
    plan_type: &Option<String>,
    subscription_active_until: &Option<String>,
) -> Result<(), String> {
    let mut index = load_account_index();
    if let Some(summary) = index.accounts.iter_mut().find(|a| a.id == account_id) {
        summary.plan_type = plan_type.clone();
        summary.subscription_active_until = subscription_active_until.clone();
        save_account_index(&index)?;
    }
    Ok(())
}

pub fn remove_account(account_id: &str) -> Result<(), String> {
    remove_accounts(&[account_id.to_string()])
}

pub fn remove_accounts(account_ids: &[String]) -> Result<(), String> {
    let remove_ids: HashSet<String> = account_ids
        .iter()
        .map(|id| id.trim())
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect();
    if remove_ids.is_empty() {
        return Ok(());
    }

    let _guard = CODEX_ACCOUNT_MUTATION_LOCK
        .lock()
        .map_err(|_| "Khoá ghi tài khoản Codex bị hỏng".to_string())?;

    let mut index = load_account_index_checked()?;
    let accounts_dir = get_accounts_dir();
    // Stage every recoverable snapshot before deleting any account. A failed
    // read/encryption/write leaves the original account available.
    let mut generations = HashMap::new();
    for account_id in &remove_ids {
        validate_recycle_account_id(account_id)?;
        if let Some(account) = load_account_with_summary(account_id, None)? {
            archive_codex_account(&account)?;
            generations.insert(account_id.clone(), account.token_generation);
        }
    }
    for account_id in &remove_ids {
        let account_generation = generations.get(account_id).copied().unwrap_or(0);
        let previous_generation = read_account_tombstone(account_id)
            .map(|tombstone| tombstone.generation)
            .unwrap_or(0);
        write_account_tombstone(
            account_id,
            true,
            account_generation.max(previous_generation),
            String::new(),
        )?;
    }
    let mut missing_detail_ids = HashSet::new();
    index.accounts.retain(|account| {
        if remove_ids.contains(&account.id) {
            return false;
        }
        if !accounts_dir.join(format!("{}.json", account.id)).exists() {
            missing_detail_ids.insert(account.id.clone());
            return false;
        }
        true
    });
    if !missing_detail_ids.is_empty() {
        logger::log_warn(&format!(
            "[Codex Account] Dọn mục không có tệp khi xoá tài khoản: {}",
            missing_detail_ids
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if index
        .current_account_id
        .as_ref()
        .map(|current_id| {
            remove_ids.contains(current_id) || missing_detail_ids.contains(current_id)
        })
        .unwrap_or(false)
    {
        index.current_account_id = None;
    }
    save_account_index(&index)?;

    let deleted_account_ids = remove_ids.iter().cloned().collect::<Vec<_>>();
    for account_id in remove_ids {
        delete_account_file_unlocked(&account_id)?;
    }
    drop(_guard);
    for id in &deleted_account_ids {
        crate::modules::codex_device_restrictions::retire_account(id);
    }
    // Mixed routing that uses a deleted account must turn itself off (channel settings stay). Otherwise the monitor keeps
    // retrying the gateway and shows errors unrelated to the deletion.
    match crate::modules::codex_instance::disable_model_routing_for_deleted_accounts(
        &deleted_account_ids,
    ) {
        Ok(affected) if !affected.is_empty() => {
            logger::log_info(&format!(
                "[Codex Account] Đã tự tắt định tuyến kết hợp có dùng tài khoản vừa xoá: instances={}",
                affected.join(", ")
            ));
            tauri::async_runtime::spawn(async move {
                for instance_id in affected {
                    let Ok(profile_dir) =
                        crate::modules::codex_instance::profile_dir_for_instance(&instance_id)
                    else {
                        continue;
                    };
                    if let Err(error) =
                        crate::modules::codex_local_access::release_instance_gateway_for_profile(
                            &profile_dir,
                        )
                        .await
                    {
                        logger::log_warn(&format!(
                            "[Codex Account] Không giải phóng được gateway của phiên bản sau khi tắt định tuyến kết hợp: instance={}, error={}",
                            instance_id, error
                        ));
                    }
                }
            });
        }
        Ok(_) => {}
        Err(error) => logger::log_warn(&format!(
            "[Codex Account] Không tắt được định tuyến kết hợp có dùng tài khoản vừa xoá: error={}",
            error
        )),
    }
    Ok(())
}
