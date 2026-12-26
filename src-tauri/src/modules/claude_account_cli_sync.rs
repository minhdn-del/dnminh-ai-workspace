// Credential rotation policy and bounded background synchronization for Claude CLI.

fn read_claude_code_credentials_for_sync(config_dir: &Path) -> Result<Value, String> {
    #[cfg(target_os = "macos")]
    if let Some(value) = read_claude_code_keychain_credentials(config_dir)? {
        return Ok(value);
    }
    // A failed Keychain read must not make an old plaintext fallback authoritative.
    Ok(
        read_config_file(&get_claude_code_credentials_path(config_dir))?
            .unwrap_or_else(|| json!({})),
    )
}

fn write_claude_code_credentials_for_sync(
    config_dir: &Path,
    credentials: &Value,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        // Background maintenance must not delete a Keychain item or replace it
        // with plaintext just because the system Keychain is temporarily unavailable.
        write_claude_code_keychain_credentials(config_dir, credentials)?;
        let _ = remove_path_if_exists(&get_claude_code_credentials_path(config_dir));
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    write_plaintext_claude_code_credentials(config_dir, credentials)
}

fn should_sync_cli_oauth_credentials(account: Option<&Value>, instance: &Value) -> bool {
    let Some(instance_access) = credentials_access_token(instance) else {
        return false;
    };
    let Some(account) = account else {
        return true;
    };
    let account_refresh = credentials_refresh_token(account);
    let instance_refresh = credentials_refresh_token(instance);
    if account_refresh.is_some() && instance_refresh.is_none() {
        return false;
    }
    let Some(account_access) = credentials_access_token(account) else {
        return true;
    };
    let same_tokens = account_access == instance_access && account_refresh == instance_refresh;
    // A changed token is not proof of a rotation: it can also be the revoked
    // credential left in an idle CLI after Cockpit refreshed or reauthorized.
    match (
        credentials_expires_at(account),
        credentials_expires_at(instance),
    ) {
        (Some(saved), Some(local)) => local > saved || (local == saved && same_tokens),
        (None, Some(_)) => true,
        (None, None) => same_tokens,
        _ => false,
    }
}

fn merge_newer_account_oauth_credentials(account: &Value, instance: &Value) -> Option<Value> {
    let account_access = credentials_access_token(account)?;
    let account_refresh = credentials_refresh_token(account)?;
    let instance_access = credentials_access_token(instance)?;
    if account_access == instance_access
        && Some(account_refresh) == credentials_refresh_token(instance)
    {
        return None;
    }
    let account_expiry = credentials_expires_at(account)?;
    if credentials_expires_at(instance).is_some_and(|local| local >= account_expiry) {
        return None;
    }
    let mut merged = instance.clone();
    merged.as_object_mut()?.insert(
        "claudeAiOauth".to_string(),
        account.get("claudeAiOauth")?.clone(),
    );
    Some(merged)
}

fn cli_config_matches_account(account: &ClaudeAccount, config: &Value) -> bool {
    let Ok(instance) =
        derive_account_from_snapshots(json!({"claudeAiOauth": {}}), config.clone(), None)
    else {
        return false;
    };
    cli_accounts_same_identity(account, &instance)
        && match (&account.organization_uuid, &instance.organization_uuid) {
            (Some(expected), Some(actual)) => expected == actual,
            _ => true,
        }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CliCredentialSource<'a> {
    Explicit,
    BoundInstance(Option<&'a Path>),
}

impl CliCredentialSource<'_> {
    fn matches_account(self, account: &ClaudeAccount, config: &Value) -> bool {
        cli_config_matches_account(account, config)
    }
}

fn bound_cli_config_dirs(
    store: &crate::models::InstanceStore,
    account_id: &str,
    default_dir: Option<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut dirs: BTreeSet<_> = store
        .instances
        .iter()
        .filter(|instance| {
            instance.launch_mode == crate::models::InstanceLaunchMode::Cli
                && instance.bind_account_id.as_deref() == Some(account_id)
        })
        .map(|instance| PathBuf::from(&instance.user_data_dir))
        .collect();
    if store.default_settings.launch_mode == crate::models::InstanceLaunchMode::Cli
        && store.default_settings.bind_account_id.as_deref() == Some(account_id)
    {
        dirs.extend(default_dir);
    }
    dirs
}

/// Whether a CLI directory's own files say it is signed in to this very
/// account: the same `accountUuid`, never a mere email match.
fn cli_config_holds_account(account: &ClaudeAccount, config: &Value) -> bool {
    let local = read_string_path(config, &["oauthAccount", "accountUuid"])
        .map(|uuid| uuid.to_ascii_lowercase());
    local.is_some()
        && local == normalized_account_uuid(account)
        && cli_config_matches_account(account, config)
}

fn default_cli_dir_holds_account(account_id: &str, default_dir: &Path) -> bool {
    let Some(account) = load_account(account_id) else {
        return false;
    };
    get_claude_code_global_config_path(default_dir)
        .and_then(|path| read_config_file(&path))
        .ok()
        .flatten()
        .is_some_and(|config| cli_config_holds_account(&account, &config))
}

/// Directories whose login is kept in step with the account, both ways: the
/// bound CLI instances, and the default directory (`~/.claude`) while it holds
/// the same account. The "switch account" and "open CLI" buttons copy a saved
/// login there; from then on both sides hold one refresh token, and whichever
/// refreshes first would otherwise sign the other out.
fn synced_cli_config_dirs(
    store: &crate::models::InstanceStore,
    account_id: &str,
    default_dir: Option<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut dirs = bound_cli_config_dirs(store, account_id, default_dir.clone());
    if let Some(dir) = default_dir {
        if !dirs.contains(&dir) && default_cli_dir_holds_account(account_id, &dir) {
            dirs.insert(dir);
        }
    }
    dirs
}

async fn read_cli_oauth_before_refresh(account_id: &str) -> Result<ClaudeAccount, String> {
    let account_id = account_id.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        read_cli_oauth_before_refresh_blocking(
            &account_id,
            get_default_claude_code_config_dir().ok(),
            read_claude_code_credentials_for_sync,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

fn read_cli_oauth_before_refresh_blocking(
    account_id: &str,
    default_dir: Option<PathBuf>,
    read_credentials: impl Fn(&Path) -> Result<Value, String>,
) -> Result<ClaudeAccount, String> {
    // Keep pre-refresh reads symmetric with `sync_account_oauth_to_bound_cli_instances`:
    // never adopt credentials from an unbound default terminal that is signed in to
    // another account, otherwise the next OAuth rotation would invalidate that
    // terminal's independent session without writing back. A default terminal
    // holding this same account is read here and written back there.
    match crate::modules::claude_instance::load_instance_store() {
        Ok(store) => {
            for config_dir in synced_cli_config_dirs(&store, account_id, default_dir.clone()) {
                if !config_dir.is_dir() {
                    continue;
                }
                if let Err(error) = sync_cli_account_from_config_dir(
                    account_id,
                    &config_dir,
                    CliCredentialSource::BoundInstance(default_dir.as_deref()),
                    &read_credentials,
                ) {
                    logger::log_warn(&format!(
                        "[Claude CLI] 刷新前读取本地凭证失败: account_id={}, error={error}",
                        account_id
                    ));
                }
            }
        }
        Err(error) => logger::log_warn(&format!(
            "[Claude CLI] 刷新前读取实例配置失败: account_id={}, error={error}",
            account_id
        )),
    }
    load_account(account_id).ok_or_else(|| "Claude 账号不存在".to_string())
}

fn sync_account_oauth_to_bound_cli_instances(account_id: &str) -> Result<(), String> {
    sync_account_oauth_to_cli_dirs(account_id, get_default_claude_code_config_dir().ok())
}

fn sync_account_oauth_to_cli_dirs(
    account_id: &str,
    default_dir: Option<PathBuf>,
) -> Result<(), String> {
    let store = crate::modules::claude_instance::load_instance_store()?;
    let bound = bound_cli_config_dirs(&store, account_id, default_dir.clone());
    let dirs = synced_cli_config_dirs(&store, account_id, default_dir.clone());
    for config_dir in dirs {
        // Refresh snapshots per instance, so a queued task cannot propagate a
        // captured token after a newer refresh, reauthorization or account switch.
        let Some(account) = load_account(account_id) else {
            break;
        };
        if account.auth_mode != ClaudeAuthMode::OAuth || !config_dir.is_dir() {
            continue;
        }
        let Some(snapshot) = account.claude_credentials_raw.as_ref() else {
            continue;
        };
        let config_path = get_claude_code_global_config_path(&config_dir)?;
        let Some(config) = read_config_file(&config_path)? else {
            continue;
        };
        if !cli_config_matches_account(&account, &config) {
            continue;
        }
        let instance = match read_claude_code_credentials_for_sync(&config_dir) {
            Ok(value) => value,
            Err(error) => {
                logger::log_warn(&format!(
                    "[Claude CLI] 跳过凭证同步，实例凭证无法安全读取: account_id={}, error={}",
                    account_id, error
                ));
                continue;
            }
        };
        // A directory nobody bound is only followed while its own login can still
        // renew itself: a leftover token there is not a login to bring back.
        if !bound.contains(&config_dir) && credentials_refresh_token(&instance).is_none() {
            continue;
        }
        let Some(merged) = merge_newer_account_oauth_credentials(snapshot, &instance) else {
            continue;
        };
        // A Keychain probe can take seconds. Recheck binding, identity and saved
        // credentials after it to avoid propagating a snapshot superseded meanwhile.
        let current_store = crate::modules::claude_instance::load_instance_store()?;
        if !synced_cli_config_dirs(&current_store, account_id, default_dir.clone())
            .contains(&config_dir)
            || !read_config_file(&config_path)?
                .as_ref()
                .is_some_and(|config| cli_config_matches_account(&account, config))
            || load_account(account_id)
                .as_ref()
                .and_then(|current| current.claude_credentials_raw.as_ref())
                != Some(snapshot)
            || read_claude_code_credentials_for_sync(&config_dir)? != instance
        {
            continue;
        }
        match write_claude_code_credentials_for_sync(&config_dir, &merged) {
            Ok(()) => logger::log_info(&format!(
                "[Claude CLI] 已同步账号凭证到绑定实例: account_id={}, config_dir={}",
                account_id,
                config_dir.display()
            )),
            Err(error) => logger::log_warn(&format!(
                "[Claude CLI] 绑定实例凭证同步失败，下次刷新时重试: account_id={}, error={}",
                account_id, error
            )),
        }
    }
    Ok(())
}

#[derive(Default)]
struct CliCredentialSyncQueue {
    // true means another request arrived while this account's worker was running.
    accounts: HashMap<String, bool>,
}

impl CliCredentialSyncQueue {
    fn enqueue(&mut self, account_id: &str) -> bool {
        match self.accounts.entry(account_id.to_string()) {
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                entry.insert(true);
                false
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(false);
                true
            }
        }
    }

    fn finish_pass(&mut self, account_id: &str) -> bool {
        if self.accounts.get(account_id) == Some(&true) {
            self.accounts.insert(account_id.to_string(), false);
            true
        } else {
            self.accounts.remove(account_id);
            false
        }
    }
}

static CLAUDE_CLI_CREDENTIAL_SYNC: std::sync::LazyLock<Mutex<CliCredentialSyncQueue>> =
    std::sync::LazyLock::new(|| Mutex::new(CliCredentialSyncQueue::default()));

fn schedule_cli_oauth_credential_sync(account_id: &str) {
    let should_start = CLAUDE_CLI_CREDENTIAL_SYNC
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .enqueue(account_id);
    if !should_start {
        return;
    }
    let account_id = account_id.to_string();
    tauri::async_runtime::spawn(async move {
        loop {
            let worker_id = account_id.clone();
            let result = tauri::async_runtime::spawn_blocking(move || {
                sync_account_oauth_to_bound_cli_instances(&worker_id)
            })
            .await;
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => logger::log_warn(&format!(
                    "[Claude CLI] 后台凭证同步失败，下次刷新时重试: account_id={}, error={}",
                    account_id, error
                )),
                Err(error) => logger::log_warn(&format!(
                    "[Claude CLI] 后台凭证同步任务失败: account_id={}, error={}",
                    account_id, error
                )),
            }
            if !CLAUDE_CLI_CREDENTIAL_SYNC
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .finish_pass(&account_id)
            {
                break;
            }
            tokio::task::yield_now().await;
        }
    });
}

// Agent Hub: Claude Code runs there with an account of this store. One login
// in the app serves both places; the Hub never keeps a login of its own.

/// What the Agent Hub may show of one stored account. Never a token or a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AgentHubClaudeAccount {
    pub(crate) id: String,
    pub(crate) email: String,
    pub(crate) plan: Option<String>,
    pub(crate) current: bool,
}

/// Only these logins can be handed to Claude Code as `CLAUDE_CODE_OAUTH_TOKEN`.
/// An API key or a Claude Desktop login cannot.
fn agent_hub_can_use(mode: &ClaudeAuthMode) -> bool {
    matches!(mode, ClaudeAuthMode::OAuth | ClaudeAuthMode::SetupToken)
}

/// The accounts the Agent Hub offers, the default first: the account the app
/// marks as current, then OAuth logins, then setup tokens. A login whose last
/// refresh was refused goes behind the ones that still work.
fn agent_hub_account_rows(
    accounts: &[ClaudeAccount],
    current_id: Option<&str>,
) -> Vec<AgentHubClaudeAccount> {
    let mut rows: Vec<(u8, AgentHubClaudeAccount)> = accounts
        .iter()
        .filter(|account| agent_hub_can_use(&account.auth_mode))
        .map(|account| {
            let current = current_id == Some(account.id.as_str());
            let refused = account
                .quota_error
                .as_ref()
                .and_then(|error| error.code.as_deref())
                == Some("refresh_failed");
            let rank = if current {
                0
            } else if refused {
                3
            } else if account.auth_mode == ClaudeAuthMode::OAuth {
                1
            } else {
                2
            };
            let row = AgentHubClaudeAccount {
                id: account.id.clone(),
                email: account.email.clone(),
                plan: account.plan_type.clone(),
                current,
            };
            (rank, row)
        })
        .collect();
    // A stable sort keeps the store's own order inside each group.
    rows.sort_by_key(|(rank, _)| *rank);
    rows.into_iter().map(|(_, row)| row).collect()
}

/// Reads the store without repairing or saving anything.
pub(crate) fn agent_hub_accounts() -> Vec<AgentHubClaudeAccount> {
    let Ok(index) = load_index() else {
        return Vec::new();
    };
    let accounts: Vec<ClaudeAccount> = index
        .accounts
        .iter()
        .filter_map(|row| load_account_file(&row.id))
        .collect();
    let current = crate::modules::provider_current_state::resolve_existing_current_account_id(
        "claude_code_account",
        accounts.iter().map(|account| account.id.as_str()),
    );
    agent_hub_account_rows(&accounts, current.as_deref())
}

/// Why the Agent Hub got no token for an account. The words are for the user
/// and never carry a token or a server reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentHubLoginError {
    /// The account left the store or is not a login Claude Code accepts.
    Gone,
    /// The saved login has run out or was revoked.
    NeedsLogin,
    /// The refresh did not get through this time.
    Retry,
}

impl AgentHubLoginError {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Gone => "Tài khoản Claude này không còn dùng được trong app; hãy mở trang tài khoản Claude để chọn hoặc thêm lại.",
            Self::NeedsLogin => "Đăng nhập Claude của tài khoản này đã hết hạn hoặc bị thu hồi; hãy mở trang tài khoản Claude để đăng nhập lại.",
            Self::Retry => "Chưa làm mới được đăng nhập Claude do lỗi mạng hoặc máy chủ; hãy thử lại, nếu vẫn lỗi thì mở trang tài khoản Claude để đăng nhập lại.",
        }
    }
}

/// What a failed refresh means for the user: a refused refresh token needs a
/// new login, anything else may pass by itself.
fn agent_hub_refresh_failure(error: &str) -> AgentHubLoginError {
    if ["invalid_grant", "HTTP 401", "HTTP 403"]
        .iter()
        .any(|sign| error.contains(*sign))
    {
        AgentHubLoginError::NeedsLogin
    } else {
        AgentHubLoginError::Retry
    }
}

/// The token to hand to Claude Code, unless the credentials hold none or it
/// has already run out (a setup token cannot be renewed).
fn agent_hub_usable_token(credentials: &Value, now_ms: i64) -> Result<String, AgentHubLoginError> {
    if credentials_expires_at(credentials).is_some_and(|expires_at| expires_at <= now_ms) {
        return Err(AgentHubLoginError::NeedsLogin);
    }
    credentials_access_token(credentials).ok_or(AgentHubLoginError::NeedsLogin)
}

/// A token Claude Code can start a turn with. It is refreshed first when it
/// has run out or has under five minutes left, by the same steps as the quota
/// refresh. The token goes to the caller only: it is never written to a log or
/// put into an error.
pub(crate) async fn agent_hub_access_token(account_id: &str) -> Result<String, AgentHubLoginError> {
    let account = load_account(account_id)
        .filter(|account| agent_hub_can_use(&account.auth_mode))
        .ok_or(AgentHubLoginError::Gone)?;
    let credentials = match fresh_oauth_credentials(account_id, account).await {
        Ok(FreshOAuthCredentials::Ready(_, credentials)) => credentials,
        // Saved again by another refresh meanwhile: the store now holds the newest.
        Ok(FreshOAuthCredentials::Superseded(account)) => {
            if !agent_hub_can_use(&account.auth_mode) {
                return Err(AgentHubLoginError::Gone);
            }
            account
                .claude_credentials_raw
                .ok_or(AgentHubLoginError::NeedsLogin)?
        }
        Ok(FreshOAuthCredentials::Failed(_, error)) => {
            let failure = agent_hub_refresh_failure(&error);
            logger::log_warn(&format!(
                "[Agent Hub] Không làm mới được đăng nhập Claude: account_id={}, lý do={}",
                account_id,
                if failure == AgentHubLoginError::NeedsLogin {
                    "máy chủ từ chối mã làm mới"
                } else {
                    "lỗi mạng hoặc máy chủ"
                }
            ));
            return Err(failure);
        }
        Err(_) => {
            let still_there = load_account(account_id)
                .is_some_and(|account| account.claude_credentials_raw.is_some());
            return Err(if still_there {
                AgentHubLoginError::Retry
            } else {
                AgentHubLoginError::Gone
            });
        }
    };
    agent_hub_usable_token(&credentials, now_ts_ms())
}
