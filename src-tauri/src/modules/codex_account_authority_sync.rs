#[derive(Debug, Clone)]
struct LocalCodexOAuthSnapshot {
    tokens: CodexTokens,
    email: String,
    user_id: Option<String>,
    subscription_active_until: Option<String>,
    account_id: Option<String>,
    organization_id: Option<String>,
    last_refresh_at: Option<i64>,
}

/// OAuth identity saved in an official profile, without any token.
///
/// Tells which account an instance really has on disk before the CDP state is written to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodexOfficialOAuthIdentity {
    pub(crate) email: String,
    pub(crate) user_id: Option<String>,
    pub(crate) account_id: Option<String>,
    pub(crate) organization_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodexOfficialOAuthIdentityMatch {
    Matched,
    Mismatched,
    Unknown,
}

fn parse_auth_file_last_refresh(value: Option<&serde_json::Value>) -> Option<i64> {
    let value = value?;
    if let Some(raw) = value.as_i64() {
        return Some(if raw > 1_000_000_000_000 {
            raw / 1000
        } else {
            raw
        });
    }
    if let Some(raw) = value.as_u64() {
        let normalized = if raw > 1_000_000_000_000 {
            raw / 1000
        } else {
            raw
        };
        return i64::try_from(normalized).ok();
    }

    let raw = value.as_str()?.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(raw) {
        return Some(parsed.timestamp());
    }
    if let Ok(parsed) = raw.parse::<i64>() {
        return Some(if parsed > 1_000_000_000_000 {
            parsed / 1000
        } else {
            parsed
        });
    }

    None
}

fn build_local_oauth_snapshot(tokens: CodexAuthTokens) -> Option<LocalCodexOAuthSnapshot> {
    let id_token_info = extract_user_info(&tokens.id_token).ok();
    let (
        access_email,
        access_user_id,
        _,
        access_subscription_active_until,
        access_account_id,
        access_organization_id,
    ) = extract_access_token_identity(&tokens.access_token);
    let email = id_token_info
        .as_ref()
        .map(|info| info.0.clone())
        .or(access_email)?;
    let user_id = id_token_info
        .as_ref()
        .and_then(|info| info.1.clone())
        .or(access_user_id);
    let subscription_active_until = id_token_info
        .as_ref()
        .and_then(|info| info.3.clone())
        .or(access_subscription_active_until);
    let id_token_account_id = id_token_info.as_ref().and_then(|info| info.4.clone());
    let id_token_org_id = id_token_info.as_ref().and_then(|info| info.5.clone());
    let account_id = normalize_optional_value(
        tokens
            .account_id
            .clone()
            .or(access_account_id)
            .or(id_token_account_id),
    );
    let organization_id = normalize_optional_value(access_organization_id.or(id_token_org_id));

    Some(LocalCodexOAuthSnapshot {
        tokens: CodexTokens {
            id_token: tokens.id_token,
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
        },
        email,
        user_id,
        subscription_active_until,
        account_id,
        organization_id,
        last_refresh_at: None,
    })
}

/// Reads the identity of a profile from the official credential store.
///
/// A failed read returns None and counts as unknown; it does not mean the account is invalid.
pub(crate) fn read_official_oauth_identity(base_dir: &Path) -> Option<CodexOfficialOAuthIdentity> {
    load_local_oauth_snapshot_from_official_store(base_dir).map(local_oauth_identity)
}

fn local_oauth_identity(snapshot: LocalCodexOAuthSnapshot) -> CodexOfficialOAuthIdentity {
    CodexOfficialOAuthIdentity {
        email: snapshot.email,
        user_id: snapshot.user_id,
        account_id: snapshot.account_id,
        organization_id: snapshot.organization_id,
    }
}

/// Compares the profile identity with a local account.
///
/// Account, organization and user ids must match whenever both sides have them. Only without any of these does the
/// email decide, so a mixed-up profile cannot mark the wrong account.
pub(crate) fn compare_official_oauth_identity(
    identity: &CodexOfficialOAuthIdentity,
    account: &CodexAccount,
) -> CodexOfficialOAuthIdentityMatch {
    let account_id_pair = (
        account.account_id.as_deref(),
        identity.account_id.as_deref(),
    );
    let user_id_pair = (account.user_id.as_deref(), identity.user_id.as_deref());
    let mut primary_identity_matched = false;

    for (expected, observed) in [account_id_pair, user_id_pair] {
        if let (Some(expected), Some(observed)) = (expected, observed) {
            if !expected.trim().eq_ignore_ascii_case(observed.trim()) {
                return CodexOfficialOAuthIdentityMatch::Mismatched;
            }
            primary_identity_matched = true;
        }
    }

    if let (Some(expected), Some(observed)) = (
        account.organization_id.as_deref(),
        identity.organization_id.as_deref(),
    ) {
        if !expected.trim().eq_ignore_ascii_case(observed.trim()) {
            return CodexOfficialOAuthIdentityMatch::Mismatched;
        }
    }

    if primary_identity_matched {
        return CodexOfficialOAuthIdentityMatch::Matched;
    }

    let has_one_sided_primary_identity =
        matches!(account_id_pair, (Some(_), None) | (None, Some(_)))
            || matches!(user_id_pair, (Some(_), None) | (None, Some(_)));
    if has_one_sided_primary_identity {
        return CodexOfficialOAuthIdentityMatch::Unknown;
    }

    if account.email.eq_ignore_ascii_case(&identity.email) {
        CodexOfficialOAuthIdentityMatch::Matched
    } else {
        CodexOfficialOAuthIdentityMatch::Mismatched
    }
}

fn read_codex_auth_file_from_dir(base_dir: &Path) -> Option<CodexAuthFile> {
    let auth_path = base_dir.join("auth.json");
    if !auth_path.exists() {
        return None;
    }

    let content = fs::read_to_string(&auth_path).ok()?;
    serde_json::from_str(&content).ok()
}

fn load_local_oauth_snapshot_from_auth_file(
    auth_file: CodexAuthFile,
) -> Option<LocalCodexOAuthSnapshot> {
    if is_auth_mode_apikey(auth_file.auth_mode.as_deref()) {
        return None;
    }

    let last_refresh_at = parse_auth_file_last_refresh(auth_file.last_refresh.as_ref());
    let mut snapshot = build_local_oauth_snapshot(auth_file.tokens?)?;
    snapshot.last_refresh_at = last_refresh_at;
    Some(snapshot)
}

fn read_codex_keychain_auth_file_from_dir(
    base_dir: &Path,
) -> Result<Option<CodexAuthFile>, String> {
    windows_auth_store::read(base_dir)?
        .map(|value| serde_json::from_value(value).map_err(|e| e.to_string()))
        .transpose()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodexAuthCredentialsStoreMode {
    File,
    Keyring,
    Auto,
    Ephemeral,
}

fn codex_auth_credentials_store_mode(base_dir: &Path) -> CodexAuthCredentialsStoreMode {
    let config_path = get_config_toml_path(base_dir);
    let Ok(content) = fs::read_to_string(config_path) else {
        return CodexAuthCredentialsStoreMode::File;
    };
    let Ok(doc) = crate::modules::codex_config_format::read_codex_config_doc_from_str(&content)
    else {
        return CodexAuthCredentialsStoreMode::File;
    };

    match doc
        .get(CODEX_CONFIG_CLI_AUTH_CREDENTIALS_STORE_KEY)
        .and_then(|item| item.as_str())
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("keyring") => CodexAuthCredentialsStoreMode::Keyring,
        Some("auto") => CodexAuthCredentialsStoreMode::Auto,
        Some("ephemeral") => CodexAuthCredentialsStoreMode::Ephemeral,
        _ => CodexAuthCredentialsStoreMode::File,
    }
}

fn load_local_oauth_snapshot_from_official_store_with_keychain_reader<F>(
    base_dir: &Path,
    read_keychain: F,
) -> Option<LocalCodexOAuthSnapshot>
where
    F: FnOnce(&Path) -> Result<Option<CodexAuthFile>, String>,
{
    match codex_auth_credentials_store_mode(base_dir) {
        CodexAuthCredentialsStoreMode::File => read_codex_auth_file_from_dir(base_dir)
            .and_then(load_local_oauth_snapshot_from_auth_file),
        CodexAuthCredentialsStoreMode::Ephemeral => None,
        CodexAuthCredentialsStoreMode::Keyring => read_keychain(base_dir)
            .ok()
            .flatten()
            .and_then(load_local_oauth_snapshot_from_auth_file),
        CodexAuthCredentialsStoreMode::Auto => match read_keychain(base_dir) {
            Ok(Some(auth)) => load_local_oauth_snapshot_from_auth_file(auth),
            Ok(None) | Err(_) => read_codex_auth_file_from_dir(base_dir)
                .and_then(load_local_oauth_snapshot_from_auth_file),
        },
    }
}

/// One authoritative raw-store selection for OAuth, API keys and identity logins.
pub(crate) fn read_configured_codex_auth_value(base_dir: &Path) -> Result<Option<serde_json::Value>, String> {
    let read_file = || -> Result<Option<serde_json::Value>, String> {
        match fs::read(base_dir.join("auth.json")) {
            Ok(raw) => serde_json::from_slice(&raw)
                .map(Some)
                .map_err(|e| e.to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    };
    let read_keyring = || {
        read_codex_keychain_auth_file_from_dir(base_dir).and_then(|auth| {
            auth.map(|auth| serde_json::to_value(auth).map_err(|e| e.to_string()))
                .transpose()
        })
    };
    match codex_auth_credentials_store_mode(base_dir) {
        CodexAuthCredentialsStoreMode::File => read_file(),
        CodexAuthCredentialsStoreMode::Keyring => read_keyring(),
        CodexAuthCredentialsStoreMode::Auto => match read_keyring() {
            Ok(Some(auth)) => Ok(Some(auth)),
            Ok(None) | Err(_) => read_file(),
        },
        CodexAuthCredentialsStoreMode::Ephemeral => Ok(None),
    }
}

fn load_local_oauth_snapshot_from_official_store(
    base_dir: &Path,
) -> Option<LocalCodexOAuthSnapshot> {
    load_local_oauth_snapshot_from_official_store_with_keychain_reader(
        base_dir,
        read_codex_keychain_auth_file_from_dir,
    )
}

/// Reads the OAuth credentials the official app-server saved after a sign-in.
/// The official store is the authority; the account library only keeps a managed index.
pub(crate) fn read_official_oauth_tokens(base_dir: &Path) -> Option<CodexTokens> {
    load_local_oauth_snapshot_from_official_store(base_dir).map(|snapshot| snapshot.tokens)
}

fn local_oauth_snapshot_matches_account(
    snapshot: &LocalCodexOAuthSnapshot,
    account: &CodexAccount,
) -> bool {
    if !account.email.eq_ignore_ascii_case(&snapshot.email) {
        return false;
    }

    let expected_id = build_account_storage_id(
        &snapshot.email,
        snapshot.account_id.as_deref(),
        snapshot.organization_id.as_deref(),
    );
    if account.id == expected_id {
        return true;
    }

    if let Some(account_id) = snapshot.account_id.as_deref() {
        if normalize_optional_ref(account.account_id.as_deref()).as_deref() != Some(account_id) {
            return false;
        }
    }

    if let Some(organization_id) = snapshot.organization_id.as_deref() {
        if normalize_optional_ref(account.organization_id.as_deref()).as_deref()
            != Some(organization_id)
        {
            return false;
        }
    }

    true
}

fn apply_local_oauth_snapshot(
    account: &mut CodexAccount,
    snapshot: &LocalCodexOAuthSnapshot,
) -> bool {
    let mut changed = false;
    let mut token_changed = false;

    if account.tokens.id_token != snapshot.tokens.id_token {
        account.tokens.id_token = snapshot.tokens.id_token.clone();
        changed = true;
        token_changed = true;
    }

    if account.tokens.access_token != snapshot.tokens.access_token {
        account.tokens.access_token = snapshot.tokens.access_token.clone();
        changed = true;
        token_changed = true;
    }

    if let Some(refresh_token) = normalize_optional_ref(snapshot.tokens.refresh_token.as_deref()) {
        if account.tokens.refresh_token.as_deref() != Some(refresh_token.as_str()) {
            account.tokens.refresh_token = Some(refresh_token);
            changed = true;
            token_changed = true;
        }
    }

    if normalize_optional_ref(account.account_id.as_deref()) != snapshot.account_id {
        account.account_id = snapshot.account_id.clone();
        changed = true;
    }

    if normalize_optional_ref(account.organization_id.as_deref()) != snapshot.organization_id {
        account.organization_id = snapshot.organization_id.clone();
        changed = true;
    }

    if normalize_optional_ref(account.subscription_active_until.as_deref())
        != snapshot.subscription_active_until
    {
        account.subscription_active_until = snapshot.subscription_active_until.clone();
        changed = true;
    }

    if token_changed {
        mark_token_chain_updated(account);
    }

    changed
}

fn local_oauth_snapshot_has_token_delta(
    account: &CodexAccount,
    snapshot: &LocalCodexOAuthSnapshot,
) -> bool {
    account.tokens.id_token != snapshot.tokens.id_token
        || account.tokens.access_token != snapshot.tokens.access_token
        || normalize_optional_ref(account.tokens.refresh_token.as_deref())
            != normalize_optional_ref(snapshot.tokens.refresh_token.as_deref())
}

fn authority_snapshot_has_older_access_token(
    account: &CodexAccount,
    snapshot: &LocalCodexOAuthSnapshot,
) -> bool {
    let Some(account_exp) =
        codex_oauth::jwt_token_expiration_timestamp(&account.tokens.access_token)
    else {
        return false;
    };
    let Some(snapshot_exp) =
        codex_oauth::jwt_token_expiration_timestamp(&snapshot.tokens.access_token)
    else {
        return false;
    };
    snapshot_exp < account_exp
}

fn should_accept_authority_snapshot(
    account: &CodexAccount,
    snapshot: &LocalCodexOAuthSnapshot,
) -> bool {
    if !local_oauth_snapshot_has_token_delta(account, snapshot) {
        return false;
    }

    // `last_refresh` alone does not prove a newer token chain, since some old files update it without a rotation.
    // If the access_token of the snapshot expires earlier than the stored one, do not write it back.
    if authority_snapshot_has_older_access_token(account, snapshot) {
        return false;
    }

    let account_updated_at = account.token_updated_at.unwrap_or(0);
    if snapshot
        .last_refresh_at
        .map(|value| value >= account_updated_at)
        .unwrap_or(false)
    {
        return true;
    }

    managed_account_tokens_need_refresh(account)
        && !codex_oauth::is_token_expired(&snapshot.tokens.access_token)
}

fn should_accept_managed_authority_snapshot(
    account: &CodexAccount,
    snapshot: &LocalCodexOAuthSnapshot,
    base_dir: &Path,
) -> bool {
    if authority_snapshot_has_older_access_token(account, snapshot) {
        return false;
    }
    if should_accept_authority_snapshot(account, snapshot) {
        return true;
    }
    if !local_oauth_snapshot_has_token_delta(account, snapshot) {
        return false;
    }

    let Some(projection) = read_managed_projection_from_dir(base_dir) else {
        return false;
    };
    let projection_is_not_older = projection.written_at >= account.token_updated_at.unwrap_or(0);
    if let Some(credential_account_id) = projection.credential_account_id.as_deref() {
        return credential_account_id == account.id
            && (projection.credential_token_generation == Some(account.token_generation)
                || projection_is_not_older);
    }
    if projection.account_id == account.id {
        return projection.token_generation == account.token_generation || projection_is_not_older;
    }

    // A v1 projection of API key + OAuth records only the API key account. Accept its credentials as newer only when it
    // really is an API key setup, the identity matches and the files are not older than the stored token.
    load_account(&projection.account_id)
        .is_some_and(|runtime_account| runtime_account.is_api_key_auth())
        && projection_is_not_older
}

fn sync_account_from_authority_dir_if_current(
    account: &mut CodexAccount,
    base_dir: &Path,
) -> Result<bool, String> {
    let Some(snapshot) = load_local_oauth_snapshot_from_official_store(base_dir) else {
        crate::modules::codex_auth_diagnostic::log_event(
            "authority_snapshot_missing",
            serde_json::json!({
                "account_id": account.id,
                "source_dir": base_dir.display().to_string(),
            }),
        );
        return Ok(false);
    };

    if !local_oauth_snapshot_matches_account(&snapshot, account) {
        crate::modules::codex_auth_diagnostic::log_event(
            "authority_snapshot_account_mismatch",
            serde_json::json!({
                "account_id": account.id,
                "source_dir": base_dir.display().to_string(),
                "snapshot_account_id": snapshot.account_id,
                "snapshot_email": snapshot.email,
                "snapshot_last_refresh_at": snapshot.last_refresh_at,
                "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&snapshot.tokens),
            }),
        );
        return Ok(false);
    }

    if !should_accept_managed_authority_snapshot(account, &snapshot, base_dir) {
        crate::modules::codex_auth_diagnostic::log_event(
            "authority_snapshot_rejected_as_older",
            serde_json::json!({
                "account_id": account.id,
                "source_dir": base_dir.display().to_string(),
                "account_token_generation": account.token_generation,
                "account_token_updated_at": account.token_updated_at,
                "snapshot_last_refresh_at": snapshot.last_refresh_at,
                "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&snapshot.tokens),
            }),
        );
        persist_managed_projection_credential_owner_best_effort(
            base_dir,
            account,
            "authority-snapshot-current",
        );
        return Ok(false);
    }

    if apply_local_oauth_snapshot(account, &snapshot) {
        *account = save_account_preserving_egress_proxy(account)?;
        persist_managed_projection_credential_owner_best_effort(
            base_dir,
            account,
            "authority-snapshot-updated",
        );
        logger::log_info(&format!(
            "Đã dùng thông tin đăng nhập chính thức mới hơn trước khi làm mới tài khoản Codex: account_id={}, source_dir={}, last_refresh_at={}",
            account.id,
            base_dir.display(),
            snapshot
                .last_refresh_at
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string())
        ));
        crate::modules::codex_auth_diagnostic::log_event(
            "authority_snapshot_applied",
            serde_json::json!({
                "account_id": account.id,
                "source_dir": base_dir.display().to_string(),
                "token_generation": account.token_generation,
                "last_refresh_at": snapshot.last_refresh_at,
                "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&account.tokens),
            }),
        );
        return Ok(true);
    }

    Ok(false)
}

fn local_oauth_snapshot_freshness_key(snapshot: &LocalCodexOAuthSnapshot) -> (i64, i64, i64) {
    (
        codex_oauth::jwt_token_expiration_timestamp(&snapshot.tokens.access_token).unwrap_or(0),
        snapshot.last_refresh_at.unwrap_or(0),
        codex_oauth::jwt_token_expiration_timestamp(&snapshot.tokens.id_token).unwrap_or(0),
    )
}

pub(crate) fn sync_account_from_runtime_authority_dirs(
    account_id: &str,
    runtime_dirs: &[PathBuf],
) -> Result<bool, String> {
    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    let mut candidates = runtime_dirs
        .iter()
        .filter_map(|dir| {
            let snapshot = load_local_oauth_snapshot_from_official_store(dir)?;
            local_oauth_snapshot_matches_account(&snapshot, &account).then_some((dir, snapshot))
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|(_, snapshot)| local_oauth_snapshot_freshness_key(snapshot));
    let Some((source_dir, snapshot)) = candidates.pop() else {
        return Ok(false);
    };

    let stored_access_exp =
        codex_oauth::jwt_token_expiration_timestamp(&account.tokens.access_token).unwrap_or(0);
    let snapshot_access_exp =
        codex_oauth::jwt_token_expiration_timestamp(&snapshot.tokens.access_token).unwrap_or(0);
    if !should_accept_managed_authority_snapshot(&account, &snapshot, source_dir)
        && snapshot_access_exp <= stored_access_exp
    {
        return Ok(false);
    }

    if !apply_local_oauth_snapshot(&mut account, &snapshot) {
        persist_managed_projection_credential_owner_best_effort(
            source_dir,
            &account,
            "runtime-transfer-current",
        );
        return Ok(false);
    }
    account = save_account_preserving_egress_proxy(&account)?;
    persist_managed_projection_credential_owner_best_effort(
        source_dir,
        &account,
        "runtime-transfer-updated",
    );
    crate::modules::codex_local_access::sync_sidecar_auth_file_for_account(&account)?;
    logger::log_info(&format!(
        "Codex đã lấy thông tin đăng nhập mới nhất từ các hồ sơ đang chạy và ghi lại vào kho tài khoản: account_id={}, source_dir={}",
        account.id,
        source_dir.display()
    ));
    Ok(true)
}

fn sync_account_from_authority_sources(account: &mut CodexAccount) -> Result<bool, String> {
    let process_entries = crate::modules::process::collect_codex_process_entries();
    sync_account_from_authority_sources_with_entries(account, &process_entries)
}

/// Retain a selected profile's OAuth rotation before rewriting its credentials.
pub(crate) async fn preserve_profile_oauth_before_replacement(
    profile: &Path,
    previous_binding: Option<&str>,
) -> Result<(), String> {
    // Switch-and-launch can persist the new binding before writing the profile.
    // Prefer the credential owner of the profile actually on disk.
    let account_id = read_managed_projection_from_dir(profile)
        .and_then(|projection| {
            projection.credential_account_id.or_else(|| {
                oauth_account_id_for_runtime_binding(Some(&projection.account_id))
            })
        })
        .or_else(|| oauth_account_id_for_runtime_binding(previous_binding));
    let Some(account_id) = account_id else {
        return Ok(());
    };
    if !load_account(&account_id).is_some_and(|account| {
        !account.is_api_key_auth() && !account.is_agent_identity_auth() && !account.is_web_session_auth()
    }) {
        return Ok(());
    }
    let lock = codex_token_lock_for(&account_id);
    let _guard = lock.lock().await;
    let Some(_file_guard) =
        try_acquire_codex_token_refresh_file_lock(&account_id, "profile-replace").await?
    else {
        return Ok(());
    };
    sync_account_from_runtime_authority_dirs(&account_id, &[profile.to_path_buf()])?;
    Ok(())
}

fn sync_account_from_authority_sources_with_entries(
    account: &mut CodexAccount,
    process_entries: &[(u32, Option<String>)],
) -> Result<bool, String> {
    let mut dirs = vec![get_codex_home()];
    dirs.extend(authority_projection_dirs_for_account_with_entries(
        account,
        process_entries,
    ));

    let mut seen = HashSet::new();
    dirs.retain(|dir| seen.insert(dir.to_string_lossy().to_string()));

    let mut changed = false;
    for dir in dirs {
        if sync_account_from_authority_dir_if_current(account, &dir)? {
            changed = true;
        }
    }
    Ok(changed)
}

fn sync_account_from_live_authority_sources(account: &mut CodexAccount) -> Result<bool, String> {
    let process_entries = crate::modules::process::collect_codex_process_entries();
    sync_account_from_live_authority_sources_with_entries(account, &process_entries)
}

fn sync_account_from_live_authority_sources_with_entries(
    account: &mut CodexAccount,
    process_entries: &[(u32, Option<String>)],
) -> Result<bool, String> {
    if process_entries.is_empty() {
        return Ok(false);
    }
    let default_home = get_codex_home();
    // An Electron --user-data-dir in the process list does not identify the
    // official auth store. Include the default home alongside explicit profiles.
    let mut dirs = vec![default_home];
    dirs.extend(
        process_entries
            .iter()
            .filter_map(|(_, runtime_home)| runtime_home.as_deref().map(PathBuf::from)),
    );
    let mut seen = HashSet::new();
    dirs.retain(|dir| seen.insert(dir.to_string_lossy().to_string()));
    let changed = sync_account_from_runtime_authority_dirs(&account.id, &dirs)?;
    if changed {
        let account_id = account.id.clone();
        *account = load_account(&account_id)
            .ok_or_else(|| format!("Tài khoản không còn sau khi đồng bộ thông tin đăng nhập đang chạy: {}", account_id))?;
        logger::log_info(&format!(
            "Codex đã dùng bearer token mới nhất trong các bản chính thức đang chạy: account_id={}",
            account.id
        ));
    }
    Ok(changed)
}

async fn sync_active_official_account_before_switch() -> Result<bool, String> {
    let Some(current_account_id) = load_account_index().current_account_id else {
        return Ok(false);
    };
    let Some(current_account) = load_account(&current_account_id) else {
        return Ok(false);
    };

    let oauth_account_id = if current_account.is_api_key_auth() {
        let Some(bound_oauth_account_id) =
            normalize_optional_ref(current_account.bound_oauth_account_id.as_deref())
        else {
            return Ok(false);
        };
        bound_oauth_account_id
    } else {
        current_account_id
    };
    let Some(oauth_account) = load_account(&oauth_account_id) else {
        return Ok(false);
    };
    if oauth_account.is_api_key_auth()
        || oauth_account.is_agent_identity_auth()
        || oauth_account.is_web_session_auth()
    {
        return Ok(false);
    }
    let lock = codex_token_lock_for(&oauth_account_id);
    let _guard = lock.lock().await;
    let Some(_file_guard) =
        try_acquire_codex_token_refresh_file_lock(&oauth_account_id, "switch-current").await?
    else {
        return Ok(false);
    };
    // The default profile is about to be overwritten even if its client has
    // stopped or the previous access token is still usable after a rotation.
    let Some(mut oauth_account) = load_account(&oauth_account_id) else {
        return Ok(false);
    };
    let process_entries = if managed_account_tokens_need_refresh(&oauth_account)
        || oauth_account.requires_reauth
    {
        crate::modules::process::collect_codex_process_entries()
    } else {
        Vec::new()
    };
    let changed = if process_entries.is_empty() {
        sync_account_from_runtime_authority_dirs(&oauth_account_id, &[get_codex_home()])?
    } else {
        sync_account_from_live_authority_sources_with_entries(&mut oauth_account, &process_entries)?
    };
    if changed {
        logger::log_info(&format!(
            "[Codex đổi tài khoản] Đã lưu thông tin đăng nhập chính thức mới nhất trước khi ghi đè: account_id={}",
            oauth_account.id
        ));
    }
    Ok(changed)
}

fn sync_account_from_auth_dir_if_current(
    account: &mut CodexAccount,
    base_dir: &Path,
) -> Result<bool, String> {
    let Some(snapshot) = load_local_oauth_snapshot_from_official_store(base_dir) else {
        return Ok(false);
    };

    if !local_oauth_snapshot_matches_account(&snapshot, account) {
        return Ok(false);
    }

    if apply_local_oauth_snapshot(account, &snapshot) {
        *account = save_account_preserving_egress_proxy(account)?;
        logger::log_info(&format!(
            "Đã đồng bộ token mới nhất từ nguồn chính thức vào tài khoản Codex: account_id={}, source_dir={}",
            account.id,
            base_dir.display()
        ));
    }
    persist_managed_projection_credential_owner_best_effort(
        base_dir,
        account,
        "explicit-auth-sync",
    );

    Ok(true)
}

/// Explicit import only, when the user chose a folder to read back from. Never call it automatically.
pub fn sync_account_from_auth_dir(
    account_id: &str,
    base_dir: &Path,
) -> Result<CodexAccount, String> {
    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() || account.is_agent_identity_auth() {
        return Ok(account);
    }

    let _ = sync_account_from_auth_dir_if_current(&mut account, base_dir)?;
    Ok(account)
}

pub fn sync_managed_projection_from_auth_dir(
    account_id: &str,
    base_dir: &Path,
) -> Result<CodexAccount, String> {
    let mut projection = read_managed_projection_from_dir(base_dir)
        .ok_or_else(|| "Thư mục đích không phải bản Codex do Workspace quản lý, từ chối đồng bộ ngược".to_string())?;

    let mut account =
        load_account(account_id).ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() || account.is_agent_identity_auth() {
        return Ok(account);
    }

    let snapshot = load_local_oauth_snapshot_from_official_store(base_dir)
        .ok_or_else(|| "Bản do Workspace quản lý không có token OAuth để đồng bộ".to_string())?;
    if !local_oauth_snapshot_matches_account(&snapshot, &account) {
        return Err("Token của bản do Workspace quản lý không khớp tài khoản, từ chối đồng bộ ngược".to_string());
    }

    if let Some(credential_account_id) = projection.credential_account_id.as_deref() {
        if credential_account_id != account_id {
            return Err(format!(
                "Tài khoản trong bản do Workspace quản lý không khớp: expected={}, actual={}",
                account_id, credential_account_id
            ));
        }
    } else if projection.account_id == account_id {
        // A plain v1 OAuth projection only has account_id and token_generation.
        if account.token_generation != projection.token_generation {
            return Err(format!(
                "Bản do Workspace quản lý đã cũ, bỏ qua đồng bộ ngược: account_id={}, store_generation={}, projection_generation={}",
                account_id, account.token_generation, projection.token_generation
            ));
        }
    }

    if let Some(projection_generation) = projection.credential_token_generation {
        if account.token_generation != projection_generation {
            return Err(format!(
                "Thông tin đăng nhập của bản do Workspace quản lý đã cũ, bỏ qua đồng bộ ngược: account_id={}, store_generation={}, projection_generation={}",
                account_id, account.token_generation, projection_generation
            ));
        }
    }

    let token_changed = apply_local_oauth_snapshot(&mut account, &snapshot);
    if token_changed {
        account = save_account_preserving_egress_proxy(&account)?;
    }

    let projection_owner_changed = projection.version < CODEX_AUTH_PROJECTION_VERSION
        || projection.credential_account_id.as_deref() != Some(account.id.as_str())
        || projection.credential_email.as_deref() != Some(account.email.as_str())
        || projection.credential_token_generation != Some(account.token_generation);
    if projection_owner_changed {
        projection.version = CODEX_AUTH_PROJECTION_VERSION;
        projection.credential_account_id = Some(account.id.clone());
        projection.credential_email = Some(account.email.clone());
        projection.credential_token_generation = Some(account.token_generation);
        projection.written_at = now_timestamp();
        write_managed_projection_value_to_dir(base_dir, &projection)?;
    }

    if token_changed {
        // The newest credentials go back only to the account library and the API service sidecar. Other official
        // profiles keep their state until the next explicit launch or switch.
        sync_managed_account_sidecar(&account);
        logger::log_info(&format!(
            "Đã đồng bộ bản do Workspace quản lý về kho tài khoản: account_id={}, generation={}, source_dir={}",
            account.id,
            account.token_generation,
            base_dir.display()
        ));
    }

    Ok(account)
}

/// Local API Service / loopback client URLs must not overwrite a stored real upstream.
fn is_loopback_or_local_gateway_base_url(raw: Option<&str>) -> bool {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    matches!(
        host.as_str(),
        "localhost" | "127.0.0.1" | "0.0.0.0" | "::1" | "[::1]"
    )
}

fn is_loopback_http_base_url(raw: Option<&str>) -> bool {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    let Ok(parsed) = reqwest::Url::parse(raw) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    match parsed.host() {
        Some(url::Host::Ipv4(addr)) => addr.is_loopback(),
        Some(url::Host::Ipv6(addr)) => addr.is_loopback(),
        Some(url::Host::Domain(host)) => {
            host.eq_ignore_ascii_case("localhost") || host.eq_ignore_ascii_case("localhost.")
        }
        None => false,
    }
}

fn sync_api_key_account_from_local_state(
    account: &mut CodexAccount,
    base_dir: &Path,
) -> Result<(), String> {
    let auth_path = base_dir.join("auth.json");
    if !account.is_api_key_auth() || !auth_path.exists() {
        return Ok(());
    }

    let content = fs::read_to_string(&auth_path)
        .map_err(|error| format!("Không đọc được trạng thái đăng nhập API key trên máy: {error}"))?;
    let auth_file = serde_json::from_str::<CodexAuthFile>(&content)
        .map_err(|_| "Trạng thái đăng nhập API key trên máy bị hỏng".to_string())?;
    let is_apikey_mode = is_auth_mode_apikey(auth_file.auth_mode.as_deref());
    let local_api_key = extract_api_key_from_auth_file(&auth_file);
    if !(is_apikey_mode || (auth_file.tokens.is_none() && local_api_key.is_some())) {
        return Ok(());
    }

    let Some(local_api_key) = normalize_optional_ref(local_api_key.as_deref()) else {
        return Ok(());
    };
    let Some(account_api_key) = normalize_optional_ref(account.openai_api_key.as_deref()) else {
        return Ok(());
    };
    if local_api_key != account_api_key {
        return Ok(());
    }

    let config_provider = read_api_provider_from_config_toml(base_dir);
    // Local access / provider gateway profiles rewrite client base_url to loopback.
    // Never treat that runtime endpoint as the account's real upstream provider URL,
    // or sidecar codex-api-key base-url will form a self-proxy loop after switch.
    let using_runtime_local_provider = config_provider.provider_id.as_deref()
        == Some(CODEX_RUNTIME_MODEL_PROVIDER_ID)
        || is_loopback_http_base_url(config_provider.base_url.as_deref());
    if using_runtime_local_provider {
        return Ok(());
    }

    let resolved_base_url = extract_api_base_url_from_auth_file(&auth_file)
        .or_else(|| config_provider.base_url.clone());
    if is_loopback_http_base_url(resolved_base_url.as_deref()) {
        return Ok(());
    }
    let account_provider = infer_api_provider_config(
        account.api_base_url.as_deref(),
        Some(account.api_provider_mode.clone()),
        account.api_provider_id.as_deref(),
        account.api_provider_name.as_deref(),
    );
    let preserve_account_provider_identity = should_preserve_account_provider_identity(
        &account_provider,
        &config_provider,
        resolved_base_url.as_deref(),
    );
    let provider_mode = if preserve_account_provider_identity {
        account.api_provider_mode.clone()
    } else {
        config_provider.mode.clone()
    };
    let provider_id = if preserve_account_provider_identity {
        account.api_provider_id.as_deref()
    } else {
        config_provider.provider_id.as_deref()
    };
    let provider_name = if preserve_account_provider_identity {
        account.api_provider_name.as_deref()
    } else {
        config_provider.provider_name.as_deref()
    };
    let current_provider = infer_api_provider_config(
        resolved_base_url.as_deref(),
        Some(provider_mode),
        provider_id,
        provider_name,
    );

    if account_provider == current_provider {
        return Ok(());
    }

    // Profile after local API attach uses localhost as the *client* Base URL.
    // Never write that back as the account's real upstream (breaks sidecar).
    if is_loopback_or_local_gateway_base_url(current_provider.base_url.as_deref()) {
        return Ok(());
    }

    account.api_base_url = current_provider.base_url.clone();
    account.api_provider_mode = current_provider.mode.clone();
    account.api_provider_id = current_provider.provider_id.clone();
    account.api_provider_name = current_provider.provider_name.clone();
    *account = save_account_preserving_egress_proxy(account)?;
    Ok(())
}
