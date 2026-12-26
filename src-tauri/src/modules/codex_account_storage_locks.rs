pub(crate) fn client_instance_id_for_profile_dir(base_dir: &Path) -> String {
    base_dir
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

fn get_old_codex_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| dirs::home_dir().expect("Không lấy được thư mục người dùng"))
        .join("com.antigravity.cockpit-tools")
}

/// Move the old codex data to the new folder once and delete the old files afterwards
fn migrate_codex_data_if_needed(new_data_dir: &PathBuf) {
    use crate::modules::data_paths;
    if data_paths::environment_data_dir().is_none()
        && !matches!(data_paths::active_custom_data_dir(), Ok(None))
    {
        return;
    }
    #[cfg(test)]
    if std::env::var_os("COCKPIT_TOOLS_TEST_DATA_DIR").is_some()
        || std::env::var_os("COCKPIT_TEST_DATA_DIR").is_some()
        || std::env::var_os("COCKPIT_TOOLS_DATA_DIR").is_some()
    {
        return;
    }
    let old_dir = get_old_codex_data_dir();
    if !old_dir.exists() {
        return;
    }

    let old_accounts_dir = old_dir.join("codex_accounts");
    let new_accounts_dir = new_data_dir.join("codex_accounts");
    if old_accounts_dir.exists() && old_accounts_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&old_accounts_dir) {
            for entry in entries.flatten() {
                let old_path = entry.path();
                if !old_path.is_file() {
                    continue;
                }
                if let Some(fname) = old_path.file_name() {
                    let new_path = new_accounts_dir.join(fname);
                    if new_path.exists() {
                        // Never overwrite a file that already exists in the new folder
                        continue;
                    }
                    match fs::copy(&old_path, &new_path) {
                        Ok(_) => {
                            logger::log_info(&format!(
                                "[Codex Migration] Đã chuyển tệp tài khoản: {:?}",
                                fname
                            ));
                            let _ = fs::remove_file(&old_path);
                        }
                        Err(e) => {
                            logger::log_warn(&format!(
                                "[Codex Migration] Không chuyển được tệp tài khoản: {:?}, error={}",
                                fname, e
                            ));
                        }
                    }
                }
            }
            if fs::read_dir(&old_accounts_dir)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
            {
                let _ = fs::remove_dir(&old_accounts_dir);
            }
        }
    }
}

/// Path of our account index in the shared data folder ~/.cockpit_tools/ (the old folder still works)
fn get_accounts_storage_path() -> PathBuf {
    let data_dir = account::get_data_dir().unwrap_or_else(|_| {
        crate::modules::data_paths::fallback_data_dir()
    });
    fs::create_dir_all(&data_dir).ok();
    migrate_codex_data_if_needed(&data_dir);
    data_dir.join("codex_accounts.json")
}

fn resolve_codex_account_data_dir() -> PathBuf {
    account::get_data_dir().unwrap_or_else(|_| crate::modules::data_paths::fallback_data_dir())
}

fn codex_accounts_dir_in(data_dir: &Path) -> PathBuf {
    let accounts_dir = data_dir.join("codex_accounts");
    fs::create_dir_all(&accounts_dir).ok();
    accounts_dir
}

/// Folder of the account files, codex_accounts/ in the shared data folder ~/.cockpit_tools/
fn get_accounts_dir() -> PathBuf {
    codex_accounts_dir_in(&resolve_codex_account_data_dir())
}

fn account_tombstone_path(account_id: &str) -> PathBuf {
    resolve_codex_account_data_dir()
        .join(CODEX_ACCOUNT_TOMBSTONES_DIR)
        .join(format!("{}.json", account_id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodexAccountStorageStatus {
    Present,
    Missing,
    Deleted,
}

/// Inspect revocation and file presence without loading credentials or migrating accounts.
/// Unknown storage errors must remain errors; they cannot authorize reuse of stale auth.
pub(crate) fn account_storage_status(
    account_id: &str,
) -> Result<CodexAccountStorageStatus, String> {
    validate_recycle_account_id(account_id)?;
    // Match the account store's override order without creating storage directories.
    let override_dir = [
        "COCKPIT_TOOLS_TEST_DATA_DIR",
        "COCKPIT_TEST_DATA_DIR",
        "COCKPIT_TOOLS_DATA_DIR",
    ]
    .into_iter()
    .filter_map(|key| std::env::var(key).ok())
    .map(|value| value.trim().to_string())
    .find(|value| !value.is_empty());
    let data_dir = match override_dir {
        Some(path) => PathBuf::from(path),
        None => {
            #[cfg(test)]
            let path = crate::modules::test_support::fallback_data_dir();
            #[cfg(not(test))]
            let path = account::resolve_data_dir()?;
            path
        }
    };
    account_storage_status_in_dir(&data_dir, account_id)
}

fn account_storage_status_in_dir(
    data_dir: &Path,
    account_id: &str,
) -> Result<CodexAccountStorageStatus, String> {
    validate_recycle_account_id(account_id)?;
    let tombstone_path = data_dir
        .join(CODEX_ACCOUNT_TOMBSTONES_DIR)
        .join(format!("{account_id}.json"));
    match fs::read_to_string(&tombstone_path) {
        Ok(content) => {
            let tombstone: CodexAccountTombstone = serde_json::from_str(&content)
                .map_err(|error| format!("Trạng thái xoá tài khoản Codex bị hỏng: {error}"))?;
            if tombstone.deleted {
                return Ok(CodexAccountStorageStatus::Deleted);
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Không đọc được trạng thái xoá tài khoản Codex: {error}")),
    }
    let account_path = data_dir
        .join("codex_accounts")
        .join(format!("{account_id}.json"));
    match fs::metadata(account_path) {
        Ok(metadata) if metadata.is_file() => Ok(CodexAccountStorageStatus::Present),
        Ok(_) => Err("Đường dẫn tệp tài khoản Codex không phải tệp".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(CodexAccountStorageStatus::Missing)
        }
        Err(error) => Err(format!("Không đọc được trạng thái tệp tài khoản Codex: {error}")),
    }
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct CodexAccountTombstone {
    deleted: bool,
    generation: u64,
    #[serde(default)]
    credential_hash: String,
}

fn account_credential_hash(account: &CodexAccount) -> String {
    let value = serde_json::json!({
        "auth_mode": &account.auth_mode,
        "tokens": &account.tokens,
        "openai_api_key": &account.openai_api_key,
        "agent_identity": &account.agent_identity,
    });
    URL_SAFE_NO_PAD.encode(Sha256::digest(value.to_string().as_bytes()))
}

fn read_account_tombstone(account_id: &str) -> Option<CodexAccountTombstone> {
    read_account_tombstone_file(&account_tombstone_path(account_id))
}

fn read_account_tombstone_file(path: &Path) -> Option<CodexAccountTombstone> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

fn account_is_tombstoned(account_id: &str) -> bool {
    read_account_tombstone(account_id).is_some_and(|tombstone| tombstone.deleted)
}

fn validate_loaded_account_tombstone(
    account: &CodexAccount,
    tombstones_dir: &Path,
) -> Result<bool, String> {
    let Some(tombstone) =
        read_account_tombstone_file(&tombstones_dir.join(format!("{}.json", account.id)))
    else {
        return Ok(true);
    };
    if tombstone.deleted {
        return Ok(false);
    }

    let credential_hash = account_credential_hash(account);
    if account.token_generation < tombstone.generation
        || (account.token_generation == tombstone.generation
            && !tombstone.credential_hash.is_empty()
            && credential_hash != tombstone.credential_hash)
    {
        return Err(format!(
            "Bản chụp đăng nhập trong tệp tài khoản đã cũ, từ chối dùng: account_id={}",
            account.id
        ));
    }

    Ok(true)
}

fn write_account_tombstone(
    account_id: &str,
    deleted: bool,
    generation: u64,
    credential_hash: String,
) -> Result<(), String> {
    let path = account_tombstone_path(account_id);
    let content = CodexAccountTombstone {
        deleted,
        generation,
        credential_hash,
    };
    let serialized = serde_json::to_string(&content)
        .map_err(|error| format!("Không chuyển được dấu xoá tài khoản sang JSON: {}", error))?;
    crate::modules::atomic_write::write_string_atomic(&path, &serialized)
        .map_err(|error| format!("Không ghi được dấu xoá tài khoản: {}", error))
}

pub fn decode_jwt_payload(token: &str) -> Result<CodexJwtPayload, String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() < 2 {
        return Err("JWT Token sai định dạng".to_string());
    }

    let payload_b64 = parts[1];
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|e| format!("Không giải mã được Base64: {}", e))?;

    let payload: CodexJwtPayload =
        serde_json::from_slice(&payload_bytes).map_err(|e| format!("JSON không hợp lệ: {}", e))?;

    Ok(payload)
}

fn decode_jwt_payload_value(token: &str) -> Option<serde_json::Value> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }

    let payload_bytes = URL_SAFE_NO_PAD.decode(parts[1]).ok()?;
    let payload_str = String::from_utf8(payload_bytes).ok()?;
    serde_json::from_str(&payload_str).ok()
}

fn normalize_optional_value(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn normalize_optional_ref(value: Option<&str>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn first_json_string(value: &serde_json::Value, paths: &[&[&str]]) -> Option<String> {
    paths.iter().find_map(|path| {
        let mut current = value;
        for key in *path {
            current = current.get(*key)?;
        }
        current
            .as_str()
            .and_then(|raw| normalize_optional_ref(Some(raw)))
    })
}

fn now_timestamp() -> i64 {
    chrono::Utc::now().timestamp()
}

pub(crate) fn codex_token_lock_for(account_id: &str) -> Arc<tokio::sync::Mutex<()>> {
    let mut locks = CODEX_TOKEN_REFRESH_LOCKS
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    locks
        .entry(account_id.to_string())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

fn loaded_account_token_generation(account_id: &str) -> Option<u64> {
    load_account(account_id).map(|account| account.token_generation)
}

struct CodexTokenRefreshFileLock {
    path: PathBuf,
}

impl Drop for CodexTokenRefreshFileLock {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                logger::log_warn(&format!(
                    "Không nhả được khoá làm mới token Codex giữa các tiến trình: lock_path={}, error={}",
                    self.path.display(),
                    err
                ));
            }
        }
    }
}

/// Write lease of an official Codex profile across the dev and release apps.
///
/// Both share `~/.codex` but cannot see each other's library or locks. Every change of the default profile must
/// hold this lease, or the other process could overwrite it between check and launch.
pub(crate) struct CodexProfileMutationLease {
    path: PathBuf,
}

impl Drop for CodexProfileMutationLease {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                logger::log_warn(&format!(
                    "Không nhả được khoá ghi hồ sơ Codex giữa các tiến trình: lock_path={}, error={}",
                    self.path.display(),
                    err
                ));
            }
        }
    }
}

fn codex_account_lock_name(account_id: &str) -> String {
    let lock_identity = load_account(account_id)
        .and_then(|account| {
            normalize_optional_ref(account.account_id.as_deref())
                .map(|value| format!("chatgpt:{}", value))
                .or_else(|| {
                    normalize_optional_ref(Some(account.email.as_str()))
                        .map(|value| format!("email:{}", value.to_ascii_lowercase()))
                })
        })
        .unwrap_or_else(|| format!("local:{}", account_id));
    sha256_hex_bytes(lock_identity.as_bytes())
}

fn codex_token_refresh_file_lock_path(account_id: &str) -> PathBuf {
    // Dev and release have separate libraries and therefore separate refresh_token locks.
    // The server-side ChatGPT account_id maps different local ids to one lock; old accounts without it
    // use the email or the local id.
    let lock_name = codex_account_lock_name(account_id);
    let data_root = account::resolve_data_dir().unwrap_or_else(|_| {
        crate::modules::data_paths::fallback_data_dir()
    });
    data_root
        .join(".cockpit-token-locks")
        .join(format!("token-refresh-{}.lock", lock_name))
}

fn codex_profile_mutation_lock_path(profile_dir: &Path) -> PathBuf {
    let normalized = profile_dir
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    let lock_name = sha256_hex_bytes(normalized.as_bytes());
    let shared_root = codex_profile_mutation_lock_root().join(CODEX_PROFILE_MUTATION_LOCK_DIR);
    shared_root.join(format!("profile-{}.lock", lock_name))
}

fn codex_profile_mutation_lock_root() -> PathBuf {
    // Unit tests intentionally change HOME to isolate account stores and run in parallel.
    // Keep the cross-process profile lease on one stable test root; production continues to
    // share ~/.codex between dev and installed Cockpit environments.
    #[cfg(test)]
    {
        return std::env::temp_dir().join("cockpit-profile-mutation-lock-root");
    }

    #[cfg(not(test))]
    {
        dirs::home_dir()
            .map(|home| home.join(".codex"))
            .unwrap_or_else(get_codex_home)
    }
}

fn direct_codex_profile_lock_path(
    path: &Path,
    configured_home: &Path,
    error: &std::io::Error,
) -> Option<PathBuf> {
    const ERROR_UNTRUSTED_MOUNT_POINT: i32 = 448;
    if error.raw_os_error() != Some(ERROR_UNTRUSTED_MOUNT_POINT) || !configured_home.is_absolute() {
        return None;
    }
    let default_home = path.parent()?.parent()?;
    // Read the link itself. Traversing it can fail under RedirectionGuard.
    // Only use the independently configured Home when it names the exact target.
    if fs::read_link(default_home).ok()?.as_path() != configured_home {
        return None;
    }
    Some(configured_home.join(path.strip_prefix(default_home).ok()?))
}

fn prepare_codex_profile_lock_directory(path: PathBuf) -> Result<PathBuf, String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Đường dẫn khoá ghi hồ sơ Codex không hợp lệ: {}", path.display()))?;
    match fs::create_dir_all(parent) {
        Ok(()) => Ok(path),
        Err(error) => {
            {
                let configured_home = get_codex_home();
                if let Some(direct_path) =
                    direct_codex_profile_lock_path(&path, &configured_home, &error)
                {
                    let direct_parent = configured_home.join(CODEX_PROFILE_MUTATION_LOCK_DIR);
                    fs::create_dir_all(&direct_parent).map_err(|error| {
                        format_io_error("Tạo thư mục khoá ghi hồ sơ Codex", &direct_parent, &error)
                    })?;
                    return Ok(direct_path);
                }
            }
            Err(format_io_error("Tạo thư mục khoá ghi hồ sơ Codex", parent, &error))
        }
    }
}

/// A change started by the user must not wait for the other app to finish.
/// It would then close the client the other app has just opened.
pub(crate) fn try_acquire_profile_mutation_lease(
    profile_dir: &Path,
    reason: &str,
) -> Result<CodexProfileMutationLease, String> {
    let path = prepare_codex_profile_lock_directory(codex_profile_mutation_lock_path(profile_dir))?;

    for _ in 0..2 {
        match fs::create_dir(&path) {
            Ok(()) => {
                let owner = format!(
                    "pid={}\nprofile_dir={}\nprofile={}\nreason={}\ncreated_at={}\n",
                    std::process::id(),
                    profile_dir.display(),
                    std::env::var("COCKPIT_TOOLS_PROFILE").unwrap_or_else(|_| "prod".to_string()),
                    reason,
                    now_timestamp()
                );
                if let Err(error) = fs::write(path.join("owner"), owner) {
                    logger::log_warn(&format!(
                        "Không ghi được thông tin khoá ghi hồ sơ Codex: lock_path={}, error={}",
                        path.display(),
                        error
                    ));
                }
                return Ok(CodexProfileMutationLease { path });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if codex_profile_mutation_lock_is_stale(&path) {
                    logger::log_warn(&format!(
                        "Dọn khoá ghi hồ sơ Codex không còn hiệu lực: profile_dir={}, lock_path={}, reason={}",
                        profile_dir.display(),
                        path.display(),
                        reason
                    ));
                    let _ = fs::remove_dir_all(&path);
                    continue;
                }
                return Err(format!(
                    "Một Workspace khác đang thao tác trên cùng hồ sơ Codex, hãy đợi xong rồi thử lại: profile_dir={}",
                    profile_dir.display()
                ));
            }
            Err(error) => {
                return Err(format_io_error("Tạo khoá ghi hồ sơ Codex", &path, &error));
            }
        }
    }

    Err(format!(
        "Một Workspace khác đang thao tác trên cùng hồ sơ Codex, hãy thử lại sau: profile_dir={}",
        profile_dir.display()
    ))
}

fn lock_owner_pid(path: &Path) -> Option<u32> {
    fs::read_to_string(path.join("owner"))
        .ok()
        .and_then(|content| {
            content.lines().find_map(|line| {
                line.strip_prefix("pid=")
                    .and_then(|value| value.trim().parse::<u32>().ok())
            })
        })
}

fn codex_profile_mutation_lock_owner_pid(path: &Path) -> Option<u32> {
    lock_owner_pid(path)
}

fn codex_profile_mutation_lock_is_stale(path: &Path) -> bool {
    match codex_profile_mutation_lock_owner_pid(path) {
        Some(pid) => !crate::modules::process::is_pid_running(pid),
        None => codex_token_refresh_file_lock_is_stale(path),
    }
}

fn codex_token_refresh_file_lock_age(path: &Path) -> Option<Duration> {
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?;
    SystemTime::now().duration_since(modified).ok()
}

fn codex_token_refresh_file_lock_is_stale(path: &Path) -> bool {
    if let Some(pid) = lock_owner_pid(path) {
        if !crate::modules::process::is_pid_running(pid) {
            return true;
        }
    }
    codex_token_refresh_file_lock_age(path)
        .map(|age| age >= Duration::from_secs(CODEX_TOKEN_REFRESH_FILE_LOCK_STALE_SECONDS))
        .unwrap_or(false)
}

async fn acquire_codex_token_refresh_file_lock_with_timeout(
    account_id: &str,
    reason: &str,
    timeout: Duration,
) -> Result<CodexTokenRefreshFileLock, String> {
    let path = codex_token_refresh_file_lock_path(account_id);
    let parent = path
        .parent()
        .ok_or_else(|| format!("Đường dẫn khoá làm mới token Codex không hợp lệ: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|err| format_io_error("Tạo thư mục khoá làm mới token Codex", parent, &err))?;

    let started = Instant::now();
    loop {
        match fs::create_dir(&path) {
            Ok(()) => {
                let owner_path = path.join("owner");
                let owner = format!(
                    "pid={}\naccount_id={}\nreason={}\ncreated_at={}\n",
                    std::process::id(),
                    account_id,
                    reason,
                    now_timestamp()
                );
                if let Err(err) = fs::write(&owner_path, owner) {
                    logger::log_warn(&format!(
                        "Không ghi được thông tin khoá làm mới token Codex: account_id={}, lock_path={}, error={}",
                        account_id,
                        owner_path.display(),
                        err
                    ));
                }
                return Ok(CodexTokenRefreshFileLock { path });
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                if codex_token_refresh_file_lock_is_stale(&path) {
                    logger::log_warn(&format!(
                        "Dọn khoá làm mới token Codex đã quá hạn: account_id={}, lock_path={}",
                        account_id,
                        path.display()
                    ));
                    if let Err(remove_err) = fs::remove_dir_all(&path) {
                        logger::log_warn(&format!(
                            "Không dọn được khoá làm mới token Codex đã quá hạn: account_id={}, lock_path={}, error={}",
                            account_id,
                            path.display(),
                            remove_err
                        ));
                    }
                    continue;
                }

                if started.elapsed() >= timeout {
                    return Err(format!(
                        "Chờ khoá làm mới token Codex quá lâu: account_id={}, lock_path={}, reason={}",
                        account_id,
                        path.display(),
                        reason
                    ));
                }

                tokio::time::sleep(Duration::from_millis(CODEX_TOKEN_REFRESH_FILE_LOCK_POLL_MS))
                    .await;
            }
            Err(err) => {
                return Err(format_io_error("Tạo khoá làm mới token Codex", &path, &err));
            }
        }
    }
}

async fn acquire_codex_token_refresh_file_lock(
    account_id: &str,
    reason: &str,
) -> Result<CodexTokenRefreshFileLock, String> {
    acquire_codex_token_refresh_file_lock_with_timeout(
        account_id,
        reason,
        Duration::from_secs(CODEX_TOKEN_REFRESH_FILE_LOCK_TIMEOUT_SECONDS),
    )
    .await
}

async fn try_acquire_codex_token_refresh_file_lock(
    account_id: &str,
    reason: &str,
) -> Result<Option<CodexTokenRefreshFileLock>, String> {
    match acquire_codex_token_refresh_file_lock_with_timeout(
        account_id,
        reason,
        Duration::from_secs(CODEX_TOKEN_REFRESH_FILE_LOCK_FAST_TIMEOUT_SECONDS),
    )
    .await
    {
        Ok(lock) => Ok(Some(lock)),
        Err(error) if error.starts_with("Chờ khoá làm mới token Codex quá lâu") => {
            logger::log_warn(&format!(
                "Khoá làm mới token Codex đang bận, bỏ qua lần đồng bộ này: account_id={}, reason={}",
                account_id, reason
            ));
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn mark_token_chain_updated(account: &mut CodexAccount) {
    account.token_generation = account.token_generation.saturating_add(1);
    account.token_updated_at = Some(now_timestamp());
    account.token_source_mode = CODEX_TOKEN_SOURCE_MANAGED.to_string();
    // A new token chain supersedes revocation of the previous access token.
    if account_has_known_access_token_revocation(account) {
        account.quota_error = None;
    }
    account.requires_reauth = false;
    account.reauth_reason = None;
}

fn sync_identity_from_tokens(account: &mut CodexAccount) {
    if let Ok((
        email,
        user_id,
        plan_type,
        subscription_active_until,
        id_token_account_id,
        id_token_org_id,
    )) = extract_user_info(&account.tokens.id_token)
    {
        if !email.trim().is_empty() {
            account.email = email;
        }
        account.user_id = user_id;
        account.plan_type = plan_type;
        account.subscription_active_until = subscription_active_until;
        account.account_id = normalize_optional_value(
            extract_chatgpt_account_id_from_access_token(&account.tokens.access_token)
                .or(id_token_account_id)
                .or_else(|| account.account_id.clone()),
        );
        account.organization_id = normalize_optional_value(
            extract_chatgpt_organization_id_from_access_token(&account.tokens.access_token)
                .or(id_token_org_id)
                .or_else(|| account.organization_id.clone()),
        );
    }
}
