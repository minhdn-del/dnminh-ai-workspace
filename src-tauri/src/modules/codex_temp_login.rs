//! Temporary sign-in through the official desktop client.
//!
//! Opens the client on a one-time empty profile, lets the user sign in there and reads the credentials after it closes.
//! The folder lies in the app's data folder and is not registered as an instance. A failed import keeps the credentials
//! for a retry, an explicit cancel drops them, and a failed cleanup is retried in the background.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::models::codex::CodexAccount;
use crate::modules::{account, app_lifecycle, codex_account, codex_instance, logger, process};

/// Fixed parent folder of the temporary profiles, so leftovers can be found.
const TEMP_LOGIN_ROOT_DIR_NAME: &str = "codex-temp-login";
/// Mark file that tells our temporary profiles from other folders.
const SESSION_MARKER_FILE_NAME: &str = ".cockpit-temp-login.json";
/// Sessions not fully cleaned yet, with their resolved runtime folder, for a retry.
const PENDING_CLEANUP_FILE_NAME: &str = ".pending-cleanup.json";
const PROGRESS_EVENT: &str = "codex:temp-login-progress";
/// How often to look for credentials; only checks that auth.json or the keychain entry exists.
const CREDENTIAL_POLL_INTERVAL: Duration = Duration::from_secs(1);
/// Longest wait for the user to finish the sign-in.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(600);
/// Longest wait for the official client to close.
const CLOSE_TIMEOUT_SECS: u64 = 20;
/// Interval and start delay of the cleanup, so it does not compete with the app start.
const CLEANUP_SWEEP_INTERVAL: Duration = Duration::from_secs(600);
const CLEANUP_STARTUP_DELAY: Duration = Duration::from_secs(8);

/// Temporary sign-in sessions of this process.
struct SessionRuntime {
    profile_dir: PathBuf,
    cancel: Arc<AtomicBool>,
    finished: bool,
}

static SESSIONS: LazyLock<Mutex<HashMap<String, SessionRuntime>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static CLEANUP_LOOP_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexTempLoginSession {
    pub session_id: String,
    pub profile_dir: String,
}

/// One failed cleanup with its reason.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexTempLoginCleanupFailure {
    pub path: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexTempLoginCleanupReport {
    pub removed: Vec<String>,
    pub failed: Vec<CodexTempLoginCleanupFailure>,
}

enum SessionOutcome {
    CredentialsReady,
    Imported(CodexAccount),
    Cancelled,
    Failed(String),
}

fn lock_sessions() -> std::sync::MutexGuard<'static, HashMap<String, SessionRuntime>> {
    SESSIONS.lock().unwrap_or_else(|error| error.into_inner())
}

pub fn temp_login_root_dir() -> Result<PathBuf, String> {
    Ok(account::get_data_dir()?.join(TEMP_LOGIN_ROOT_DIR_NAME))
}

/// Whether a session is still open; one account at a time.
fn has_unfinished_session() -> bool {
    lock_sessions().values().any(|session| !session.finished)
}

fn session_profile_dir(session_id: &str) -> Option<PathBuf> {
    lock_sessions()
        .get(session_id)
        .map(|session| session.profile_dir.clone())
}

fn session_cancel_flag(session_id: &str) -> Option<Arc<AtomicBool>> {
    lock_sessions()
        .get(session_id)
        .map(|session| Arc::clone(&session.cancel))
}

fn mark_session_finished(session_id: &str) {
    if let Some(session) = lock_sessions().get_mut(session_id) {
        session.finished = true;
    }
}

fn forget_session(session_id: &str) {
    lock_sessions().remove(session_id);
}

fn is_active_session_dir(dir: &Path) -> bool {
    lock_sessions()
        .values()
        .any(|session| !session.finished && session.profile_dir == dir)
}

/// Lets the runtime folder and keychain entry be cleaned even after the profile folder is gone.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PendingCleanupEntry {
    session_id: String,
    profile_dir: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app_user_data_dir: Option<String>,
}

fn pending_cleanup_path() -> Result<PathBuf, String> {
    Ok(temp_login_root_dir()?.join(PENDING_CLEANUP_FILE_NAME))
}

fn read_pending_cleanup_entries() -> Vec<PendingCleanupEntry> {
    let Ok(path) = pending_cleanup_path() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<PendingCleanupEntry>>(&raw).unwrap_or_default()
}

fn write_pending_cleanup_entries(entries: &[PendingCleanupEntry]) {
    let Ok(path) = pending_cleanup_path() else {
        return;
    };
    if entries.is_empty() {
        let _ = fs::remove_file(path);
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(entries) {
        Ok(serialized) => {
            if let Err(error) = fs::write(&path, serialized) {
                logger::log_warn(&format!(
                    "[Codex đăng nhập tạm] Không ghi được danh sách cần dọn: path={}, error={}",
                    path.display(),
                    error
                ));
            }
        }
        Err(error) => logger::log_warn(&format!("[Codex đăng nhập tạm] Không chuyển được danh sách cần dọn sang JSON: {}", error)),
    }
}

fn register_pending_cleanup(entry: PendingCleanupEntry) {
    let mut entries = read_pending_cleanup_entries();
    entries.retain(|item| item.session_id != entry.session_id);
    entries.push(entry);
    write_pending_cleanup_entries(&entries);
}

fn unregister_pending_cleanup(session_id: &str) {
    let mut entries = read_pending_cleanup_entries();
    let before = entries.len();
    entries.retain(|item| item.session_id != session_id);
    if entries.len() != before {
        write_pending_cleanup_entries(&entries);
    }
}

fn emit_progress(
    app: &AppHandle,
    session_id: &str,
    phase: &str,
    progress: u8,
    account: Option<&CodexAccount>,
    error: Option<&str>,
) {
    let payload = serde_json::json!({
        "sessionId": session_id,
        "phase": phase,
        "progress": progress,
        "accountId": account.map(|item| item.id.clone()),
        "email": account.map(|item| item.email.clone()),
        // Return the account itself so the frontend need not wait for the list to refresh.
        "account": account,
        "error": error,
    });
    if let Err(err) = app.emit(PROGRESS_EVENT, payload) {
        logger::log_warn(&format!(
            "[Codex đăng nhập tạm] Không gửi được sự kiện tiến độ: session_id={}, phase={}, error={}",
            session_id, phase, err
        ));
    }
}

/// Starts the sign-in: create an empty temporary profile and open the official client.
pub fn start(app: AppHandle) -> Result<CodexTempLoginSession, String> {
    if has_unfinished_session() {
        return Err("Đang có một lượt đăng nhập chính thức, hãy hoàn tất hoặc huỷ lượt đó trước.".to_string());
    }

    let root = temp_login_root_dir()?;
    let session_id = uuid::Uuid::new_v4().to_string();
    let profile_dir = root.join(&session_id);
    prepare_blank_profile_dir(&profile_dir)?;
    write_session_marker(&profile_dir, &session_id)?;

    let mut sessions = lock_sessions();
    if sessions.values().any(|session| !session.finished) {
        return Err("CODEX_TEMP_LOGIN_BUSY".to_string());
    }
    sessions.insert(
        session_id.clone(),
        SessionRuntime {
            profile_dir: profile_dir.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            finished: false,
        },
    );
    drop(sessions);
    // Record the session first, so it can be cleaned even if the process is killed.
    register_pending_cleanup(PendingCleanupEntry {
        session_id: session_id.clone(),
        profile_dir: profile_dir.to_string_lossy().to_string(),
        app_user_data_dir: app_user_data_dir_for_profile(&profile_dir)
            .ok()
            .map(|dir| dir.to_string_lossy().to_string()),
    });

    // Also clean what the last run left, in parallel and without blocking.
    tauri::async_runtime::spawn_blocking(|| {
        log_cleanup_report(cleanup_stale_sessions());
    });

    let app_for_task = app.clone();
    let session_id_for_task = session_id.clone();
    tauri::async_runtime::spawn(async move {
        run_session(app_for_task, session_id_for_task, false).await;
    });

    logger::log_info(&format!(
        "[Codex đăng nhập tạm] Đã bắt đầu: session_id={}, profile_dir={}",
        session_id,
        profile_dir.display()
    ));
    Ok(CodexTempLoginSession {
        session_id,
        profile_dir: profile_dir.to_string_lossy().to_string(),
    })
}

/// Cancels the sign-in: close the client and remove the temporary profile.
pub fn cancel(session_id: &str) -> Result<(), String> {
    let sessions = lock_sessions();
    let session = sessions
        .get(session_id)
        .ok_or_else(|| "Lượt đăng nhập chính thức không tồn tại hoặc đã kết thúc".to_string())?;
    if session.finished {
        return Ok(());
    }
    session.cancel.store(true, Ordering::SeqCst);
    logger::log_info(&format!(
        "[Codex đăng nhập tạm] Nhận yêu cầu huỷ: session_id={}",
        session_id
    ));
    Ok(())
}

/// Explicitly retry the final import of an owned, retained login session.
/// The frontend supplies an ID, never an arbitrary filesystem path.
pub fn retry_import(app: AppHandle, session_id: &str) -> Result<CodexTempLoginSession, String> {
    let id = uuid::Uuid::parse_str(session_id)
        .map_err(|_| "CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND")?
        .to_string();
    let profile_dir = temp_login_root_dir()?.join(&id);
    if !profile_dir
        .canonicalize()
        .map_err(|_| "CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND")?
        .starts_with(
            temp_login_root_dir()?
                .canonicalize()
                .map_err(|_| "CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND")?,
        )
    {
        return Err("CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND".to_string());
    }
    if !profile_dir.join(SESSION_MARKER_FILE_NAME).is_file() {
        return Err("CODEX_TEMP_LOGIN_RECOVERY_NOT_FOUND".to_string());
    }
    let mut sessions = lock_sessions();
    if sessions.values().any(|session| !session.finished) {
        return Err("CODEX_TEMP_LOGIN_BUSY".to_string());
    }
    sessions.insert(
        id.clone(),
        SessionRuntime {
            profile_dir: profile_dir.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            finished: false,
        },
    );
    drop(sessions);
    let task_id = id.clone();
    tauri::async_runtime::spawn(async move {
        run_session(app, task_id, true).await;
    });
    Ok(CodexTempLoginSession {
        session_id: id,
        profile_dir: profile_dir.to_string_lossy().to_string(),
    })
}

async fn run_session(app: AppHandle, session_id: String, recover: bool) {
    let mut outcome = if recover {
        SessionOutcome::CredentialsReady
    } else {
        run_session_flow(&app, &session_id).await
    };
    let Some(profile_dir) = session_profile_dir(&session_id) else {
        return;
    };

    emit_progress(&app, &session_id, "closing", 56, None, None);
    let close_error = close_temp_login_client(&profile_dir).await;
    if session_cancel_flag(&session_id).is_some_and(|flag| flag.load(Ordering::SeqCst)) {
        outcome = SessionOutcome::Cancelled;
    }
    if matches!(outcome, SessionOutcome::CredentialsReady) {
        outcome = if let Some(error) = close_error.as_deref() {
            SessionOutcome::Failed(format!(
                "CODEX_TEMP_LOGIN_RECOVERY:{}|{}",
                profile_dir.display(),
                error
            ))
        } else {
            emit_progress(&app, &session_id, "importing", 76, None, None);
            match import_final_credentials(&profile_dir).await {
                Ok(account) => {
                    crate::commands::codex::reactivate_imported_current_if_needed(
                        std::slice::from_ref(&account),
                    )
                    .await;
                    SessionOutcome::Imported(account)
                }
                Err(error) => SessionOutcome::Failed(format!(
                    "CODEX_TEMP_LOGIN_RECOVERY:{}|{}",
                    profile_dir.display(),
                    error
                )),
            }
        };
    }
    // Never delete credentials while the client may still be writing, or before
    // the final snapshot has been imported successfully. Cancel explicitly discards it.
    let dir = profile_dir.clone();
    let discard = matches!(outcome, SessionOutcome::Cancelled);
    let preservation = tauri::async_runtime::spawn_blocking(move || {
        if discard {
            let marker_path = dir.join(SESSION_MARKER_FILE_NAME);
            let mut marker: serde_json::Value =
                serde_json::from_slice(&fs::read(&marker_path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            marker["discardCredentials"] = serde_json::Value::Bool(true);
            fs::write(
                marker_path,
                serde_json::to_vec(&marker).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        }
        Ok::<_, String>(official_credentials_present(&dir))
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|result| result);
    if discard {
        if let Err(error) = &preservation {
            outcome = SessionOutcome::Failed(error.clone());
        }
    }
    let preserve = !matches!(
        outcome,
        SessionOutcome::Imported(_) | SessionOutcome::Cancelled
    ) && preservation.unwrap_or(true);
    if preserve {
        if let SessionOutcome::Failed(error) = &mut outcome {
            if !error.starts_with("CODEX_TEMP_LOGIN_RECOVERY:") {
                *error = format!(
                    "CODEX_TEMP_LOGIN_RECOVERY:{}|{}",
                    profile_dir.display(),
                    error
                );
            }
        }
    }
    let cleanup_errors = if close_error.is_none() && !preserve {
        emit_progress(&app, &session_id, "cleaning", 88, None, None);
        let dir = profile_dir.clone();
        tauri::async_runtime::spawn_blocking(move || cleanup_profile_artifacts(&dir))
            .await
            .unwrap_or_else(|error| vec![error.to_string()])
    } else {
        Vec::new()
    };
    if close_error.is_none() && !preserve && cleanup_errors.is_empty() {
        unregister_pending_cleanup(&session_id);
    }

    match outcome {
        SessionOutcome::Imported(account) => {
            let cleanup_warning = close_error.or_else(|| cleanup_errors.first().cloned());
            emit_progress(
                &app,
                &session_id,
                "completed",
                100,
                Some(&account),
                cleanup_warning.as_deref(),
            );
            logger::log_info(&format!(
                "[Codex đăng nhập tạm] Đã nhập tài khoản: session_id={}, account_id={}, email={}",
                session_id, account.id, account.email
            ));
            // Refresh quota and profile in the background so the result is not delayed.
            crate::commands::codex::schedule_imported_codex_quota_refresh(
                &app,
                std::slice::from_ref(&account),
            );
        }
        SessionOutcome::CredentialsReady => {
            unreachable!("final credentials must be imported before completion")
        }
        SessionOutcome::Cancelled => {
            let cleanup_warning = close_error.or_else(|| cleanup_errors.first().cloned());
            emit_progress(
                &app,
                &session_id,
                "cancelled",
                100,
                None,
                cleanup_warning.as_deref(),
            );
            logger::log_info(&format!(
                "[Codex đăng nhập tạm] Đã huỷ: session_id={}",
                session_id
            ));
        }
        SessionOutcome::Failed(error) => {
            emit_progress(&app, &session_id, "failed", 100, None, Some(error.as_str()));
            logger::log_warn(&format!(
                "[Codex đăng nhập tạm] Đăng nhập thất bại: session_id={}, error={}",
                session_id, error
            ));
        }
    }

    mark_session_finished(&session_id);
    forget_session(&session_id);
}

/// Final import happens after the official runtime has stopped, off the async worker.
async fn import_final_credentials(profile_dir: &Path) -> Result<CodexAccount, String> {
    let mut last_error = String::new();
    for _ in 0..5 {
        let dir = profile_dir.to_path_buf();
        let result = tauri::async_runtime::spawn_blocking(move || {
            if !official_login_credentials_ready(&dir) {
                return Err("CODEX_TEMP_LOGIN_INCOMPLETE".to_string());
            }
            let account = codex_account::import_from_local_at(&dir)?;
            // Persist success before cleanup so an interrupted cleanup can safely resume.
            let marker_path = dir.join(SESSION_MARKER_FILE_NAME);
            let mut marker: serde_json::Value =
                serde_json::from_slice(&fs::read(&marker_path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            marker["credentialsImported"] = serde_json::Value::Bool(true);
            fs::write(
                marker_path,
                serde_json::to_vec(&marker).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            Ok(account)
        })
        .await
        .map_err(|e| e.to_string())?;
        match result {
            Ok(account) => return Ok(account),
            Err(error) => last_error = error,
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    Err(last_error)
}

async fn launch_temp_login_client(profile_dir: &Path) -> Result<u32, String> {
    let dir = profile_dir.to_string_lossy().to_string();
    tauri::async_runtime::spawn_blocking(move || process::start_codex_with_args(&dir, &[]))
        .await
        .map_err(|e| e.to_string())?
}

async fn run_session_flow(app: &AppHandle, session_id: &str) -> SessionOutcome {
    let Some(profile_dir) = session_profile_dir(session_id) else {
        return SessionOutcome::Failed("Lượt đăng nhập chính thức không tồn tại".to_string());
    };
    let Some(cancel) = session_cancel_flag(session_id) else {
        return SessionOutcome::Failed("Lượt đăng nhập chính thức không tồn tại".to_string());
    };

    emit_progress(app, session_id, "preparing", 6, None, None);
    // start() has already created the blank profile and ownership marker.
    // Resetting it here would delete the marker needed for recovery and cleanup.
    emit_progress(app, session_id, "launching", 14, None, None);
    let client_pid = match launch_temp_login_client(&profile_dir).await {
        Ok(pid) => pid,
        Err(error) => return SessionOutcome::Failed(error),
    };
    logger::log_info(&format!(
        "[Codex đăng nhập tạm] Đã mở ứng dụng chính thức (đăng nhập gốc): session_id={}, pid={}",
        session_id, client_pid
    ));
    emit_progress(app, session_id, "waiting-login", 24, None, None);
    let started_at = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return SessionOutcome::Cancelled;
        }
        if app_lifecycle::is_shutdown_started() {
            return SessionOutcome::Failed("Workspace đang thoát, lượt đăng nhập chính thức này đã bị ngắt".to_string());
        }
        if started_at.elapsed() >= LOGIN_TIMEOUT {
            return SessionOutcome::Failed(
                "Chờ đăng nhập trong ứng dụng chính thức quá 10 phút, đã huỷ lượt này.".to_string(),
            );
        }

        let dir = profile_dir.clone();
        if tauri::async_runtime::spawn_blocking(move || official_login_credentials_ready(&dir))
            .await
            .unwrap_or(false)
        {
            return SessionOutcome::CredentialsReady;
        }
        if !process::is_pid_running(client_pid) {
            return SessionOutcome::Failed("CODEX_TEMP_LOGIN_CLOSED".to_string());
        }

        tokio::time::sleep(CREDENTIAL_POLL_INTERVAL).await;
    }
}

/// The temporary profile must start empty so no other sign-in is carried in.
fn prepare_blank_profile_dir(profile_dir: &Path) -> Result<(), String> {
    if profile_dir.exists() {
        let has_entries = fs::read_dir(profile_dir)
            .map_err(|error| {
                format!(
                    "Không đọc được thư mục cấu hình tạm ({}): {}",
                    profile_dir.display(),
                    error
                )
            })?
            .next()
            .is_some();
        if has_entries {
            fs::remove_dir_all(profile_dir).map_err(|error| {
                format!(
                    "Không đặt lại được thư mục cấu hình tạm ({}): {}",
                    profile_dir.display(),
                    error
                )
            })?;
        }
    }
    fs::create_dir_all(profile_dir).map_err(|error| {
        format!(
            "Không tạo được thư mục cấu hình tạm ({}): {}",
            profile_dir.display(),
            error
        )
    })
}

fn write_session_marker(profile_dir: &Path, session_id: &str) -> Result<(), String> {
    let marker = serde_json::json!({
        "sessionId": session_id,
        "createdAt": chrono::Utc::now().timestamp_millis(),
    });
    fs::write(
        profile_dir.join(SESSION_MARKER_FILE_NAME),
        serde_json::to_string_pretty(&marker).unwrap_or_default(),
    )
    .map_err(|error| format!("Không ghi được dấu đăng nhập tạm: {}", error))
}

/// Script and capture file live in the temporary profile and are deleted with it.
/// Handles one captured record: sends the authorization URL or the injection error to the frontend.
/// Whether the client has saved a sign-in to this profile.
///
/// Cheap signs only: `auth.json` has credential fields, or the keychain has an entry for the folder (nothing is read).
fn official_credentials_present(profile_dir: &Path) -> bool {
    profile_dir.join("secrets/codex_auth.age").is_file()
        || auth_file_has_credentials(profile_dir)
        || codex_account::codex_keychain_entry_exists_for_dir(profile_dir)
}

fn official_login_credentials_ready(profile_dir: &Path) -> bool {
    codex_account::read_official_oauth_tokens(profile_dir).is_some_and(|tokens| {
        !tokens.id_token.trim().is_empty()
            && !tokens.access_token.trim().is_empty()
            && tokens
                .refresh_token
                .as_deref()
                .is_some_and(|token| !token.trim().is_empty())
    })
}

fn credentials_need_recovery(profile_dir: &Path) -> bool {
    let imported = fs::read(profile_dir.join(SESSION_MARKER_FILE_NAME))
        .ok()
        .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
        .is_some_and(|marker| {
            marker["credentialsImported"] == true || marker["discardCredentials"] == true
        });
    !imported && official_credentials_present(profile_dir)
}

fn auth_file_has_credentials(profile_dir: &Path) -> bool {
    let Ok(raw) = fs::read_to_string(profile_dir.join("auth.json")) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        // The client may be writing right now; if parsing fails, keep waiting.
        return false;
    };
    let Some(object) = value.as_object() else {
        return false;
    };
    [
        "tokens",
        "OPENAI_API_KEY",
        "personal_access_token",
        "agent_identity",
        "agentIdentity",
    ]
    .iter()
    .any(|key| object.contains_key(*key))
}

async fn close_temp_login_client(profile_dir: &Path) -> Option<String> {
    let target = profile_dir.to_string_lossy().to_string();
    match tauri::async_runtime::spawn_blocking(move || {
        process::close_codex_instances(std::slice::from_ref(&target), CLOSE_TIMEOUT_SECS)
    })
    .await
    {
        Ok(Ok(())) => None,
        Ok(Err(error)) => Some(error),
        Err(error) => Some(format!("Việc đóng ứng dụng chính thức bị lỗi: {}", error)),
    }
}

/// Removes every trace of the temporary profile: Electron folder, keychain entry and config folder.
///
/// Delete for good, not to the recycle bin, or a copy of the credentials would stay on this machine.
fn cleanup_profile_artifacts(profile_dir: &Path) -> Vec<String> {
    let app_user_data_dir = app_user_data_dir_for_profile(profile_dir).ok();
    cleanup_profile_artifacts_with_runtime_dir(profile_dir, app_user_data_dir.as_deref())
}

/// Like [`cleanup_profile_artifacts`], with the runtime folder given by the caller.
///
/// Once the profile folder is gone, `canonicalize` fails and a new lookup could give another path, so use the recorded one.
fn cleanup_profile_artifacts_with_runtime_dir(
    profile_dir: &Path,
    app_user_data_dir: Option<&Path>,
) -> Vec<String> {
    let mut errors = Vec::new();

    if let Some(app_user_data_dir) = app_user_data_dir {
        if app_user_data_dir.exists() {
            if let Err(error) = fs::remove_dir_all(app_user_data_dir) {
                errors.push(format!(
                    "Không xoá được thư mục chạy của phiên bản tạm ({}): {}",
                    app_user_data_dir.display(),
                    error
                ));
            }
        }
    }

    if let Err(error) = codex_account::delete_codex_keychain_entry_for_dir(profile_dir) {
        errors.push(error);
        // Keep the canonical home path for retrying its keyring entry identifier.
        return errors;
    }

    if profile_dir.exists() {
        if let Err(error) = fs::remove_dir_all(profile_dir) {
            errors.push(format!(
                "Không xoá được thư mục cấu hình tạm ({}): {}",
                profile_dir.display(),
                error
            ));
        }
    }

    errors
}

fn app_user_data_dir_for_profile(profile_dir: &Path) -> Result<PathBuf, String> {
    codex_instance::get_windows_app_user_data_dir(profile_dir)
}

/// Cleans all leftover temporary profiles, also those of earlier processes.
///
/// First close clients still using the profile, then delete the folder and keychain entry. If closing fails,
/// keep the folder and try again later.
pub fn cleanup_stale_sessions() -> CodexTempLoginCleanupReport {
    let mut report = CodexTempLoginCleanupReport::default();
    let root = match temp_login_root_dir() {
        Ok(root) => root,
        Err(error) => {
            report.failed.push(CodexTempLoginCleanupFailure {
                path: TEMP_LOGIN_ROOT_DIR_NAME.to_string(),
                error,
            });
            return report;
        }
    };
    let Ok(entries) = fs::read_dir(&root) else {
        return report;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .file_name()
            .is_some_and(|name| name == PENDING_CLEANUP_FILE_NAME)
        {
            // The pending list belongs to the cleanup itself and is not a leftover.
            continue;
        }
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        if !is_dir {
            if fs::remove_file(&path).is_ok() {
                report.removed.push(path.to_string_lossy().to_string());
            }
            continue;
        }
        if is_active_session_dir(&path) || credentials_need_recovery(&path) {
            continue;
        }

        let target = path.to_string_lossy().to_string();
        if let Err(error) =
            process::close_codex_instances(std::slice::from_ref(&target), CLOSE_TIMEOUT_SECS)
        {
            report.failed.push(CodexTempLoginCleanupFailure {
                path: target,
                error: format!("Không đóng được ứng dụng chính thức: {}", error),
            });
            continue;
        }

        let errors = cleanup_profile_artifacts(&path);
        if errors.is_empty() {
            report.removed.push(target);
        } else {
            for error in errors {
                report.failed.push(CodexTempLoginCleanupFailure {
                    path: target.clone(),
                    error,
                });
            }
        }
    }

    retry_pending_cleanup(&mut report);
    report
}

/// Retry by record: the profile folder is gone but the runtime folder or keychain entry is not.
fn retry_pending_cleanup(report: &mut CodexTempLoginCleanupReport) {
    let mut pending = read_pending_cleanup_entries();
    if pending.is_empty() {
        return;
    }

    let mut survivors = Vec::new();
    for entry in pending.drain(..) {
        if is_active_session_id(&entry.session_id) {
            survivors.push(entry);
            continue;
        }

        let profile_dir = PathBuf::from(&entry.profile_dir);
        if credentials_need_recovery(&profile_dir) {
            survivors.push(entry);
            continue;
        }
        let app_user_data_dir = entry.app_user_data_dir.as_deref().map(PathBuf::from);
        let app_user_data_exists = app_user_data_dir.as_ref().is_some_and(|dir| dir.exists());
        if !profile_dir.exists() && !app_user_data_exists {
            // Nothing is left on disk, so drop the record.
            continue;
        }

        if profile_dir.exists() {
            let target = entry.profile_dir.clone();
            if let Err(error) =
                process::close_codex_instances(std::slice::from_ref(&target), CLOSE_TIMEOUT_SECS)
            {
                report.failed.push(CodexTempLoginCleanupFailure {
                    path: entry.profile_dir.clone(),
                    error: format!("Không đóng được ứng dụng chính thức: {}", error),
                });
                survivors.push(entry);
                continue;
            }
        }

        let mut errors =
            cleanup_profile_artifacts_with_runtime_dir(&profile_dir, app_user_data_dir.as_deref());
        if errors.is_empty() {
            report.removed.push(entry.profile_dir.clone());
        } else {
            for error in errors.drain(..) {
                report.failed.push(CodexTempLoginCleanupFailure {
                    path: entry.profile_dir.clone(),
                    error,
                });
            }
            survivors.push(entry);
        }
    }

    pending = survivors;
    write_pending_cleanup_entries(&pending);
}

fn is_active_session_id(session_id: &str) -> bool {
    lock_sessions()
        .get(session_id)
        .is_some_and(|session| !session.finished)
}

fn log_cleanup_report(report: CodexTempLoginCleanupReport) {
    if report.removed.is_empty() && report.failed.is_empty() {
        return;
    }
    logger::log_info(&format!(
        "[Codex đăng nhập tạm] Đã kiểm tra phần còn sót: removed={}, failed={}",
        report.removed.len(),
        report.failed.len()
    ));
    for failure in report.failed {
        logger::log_warn(&format!(
            "[Codex đăng nhập tạm] Không dọn được phần còn sót: path={}, error={}",
            failure.path, failure.error
        ));
    }
}

/// Starts the periodic cleanup of temporary profiles.
pub fn ensure_cleanup_loop_started() {
    if CLEANUP_LOOP_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    logger::log_info("[Codex đăng nhập tạm] Đã bật việc dọn phần còn sót");
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(CLEANUP_STARTUP_DELAY).await;
        loop {
            if app_lifecycle::is_shutdown_started() {
                return;
            }
            match tauri::async_runtime::spawn_blocking(cleanup_stale_sessions).await {
                Ok(report) => log_cleanup_report(report),
                Err(error) => {
                    logger::log_warn(&format!("[Codex đăng nhập tạm] Việc kiểm tra phần còn sót bị lỗi: {}", error))
                }
            }
            tokio::time::sleep(CLEANUP_SWEEP_INTERVAL).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_import_uses_the_last_persisted_credentials_before_cleanup() {
        use base64::Engine;
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-final-import");
        let dir = env.root.join("profile");
        prepare_blank_profile_dir(&dir).unwrap();
        write_session_marker(&dir, "session").unwrap();
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
            serde_json::json!({"email":"final@example.test","sub":"synthetic-user", "exp":4102444800_i64,
                "https://api.openai.com/auth":{"chatgpt_account_id":"synthetic-account"}}).to_string(),
        );
        let mut payload = serde_json::json!({"auth_mode":"chatgpt", "tokens":{
            "id_token":format!("e30.{claims}.signature"), "access_token":format!("e30.{claims}.signature"),
            "refresh_token":"old-refresh", "account_id":"synthetic-account"}});
        fs::write(dir.join("auth.json"), payload.to_string()).unwrap();
        assert!(official_login_credentials_ready(&dir));
        // Simulate the official runtime rotating the token before it exits.
        payload["tokens"]["refresh_token"] = serde_json::json!("final-refresh");
        fs::write(dir.join("auth.json"), payload.to_string()).unwrap();
        let account = tauri::async_runtime::block_on(import_final_credentials(&dir)).unwrap();
        assert_eq!(
            account.tokens.refresh_token.as_deref(),
            Some("final-refresh")
        );
        assert_eq!(account.email, "final@example.test");
        assert!(!credentials_need_recovery(&dir));
        assert!(dir.join("auth.json").is_file());
        assert!(cleanup_profile_artifacts(&dir).is_empty());
        assert!(!dir.exists());
    }

    #[test]
    fn recovery_keeps_unimported_credentials_and_allows_cleanup_after_import() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-recovery");
        let dir = env.root.join("profile");
        prepare_blank_profile_dir(&dir).unwrap();
        write_session_marker(&dir, "session").unwrap();
        fs::write(
            dir.join("auth.json"),
            r#"{"tokens":{"access_token":"test","id_token":"test"}}"#,
        )
        .unwrap();
        assert!(credentials_need_recovery(&dir));
        assert!(!official_login_credentials_ready(&dir));
        fs::write(
            dir.join(SESSION_MARKER_FILE_NAME),
            r#"{"discardCredentials":true}"#,
        )
        .unwrap();
        assert!(!credentials_need_recovery(&dir));
        fs::write(
            dir.join(SESSION_MARKER_FILE_NAME),
            r#"{"credentialsImported":true}"#,
        )
        .unwrap();
        assert!(!credentials_need_recovery(&dir));
    }

    #[test]
    fn encrypted_credentials_are_preserved_for_recovery_without_decryption() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-encrypted-recovery");
        let dir = env.root.join("profile");
        fs::create_dir_all(dir.join("secrets")).unwrap();
        fs::write(dir.join("secrets/codex_auth.age"), "encrypted").unwrap();
        assert!(official_credentials_present(&dir));
        assert!(credentials_need_recovery(&dir));
    }

    /// Separate data folder and HOME, so tests never touch real data.
    struct TestEnvGuard {
        root: PathBuf,
        previous_data_dir: Option<String>,
        previous_home: Option<String>,
    }

    impl TestEnvGuard {
        fn new(prefix: &str) -> Self {
            let root = std::env::temp_dir().join(format!("{}-{}", prefix, uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).expect("create test root");
            let previous_data_dir = std::env::var("COCKPIT_TOOLS_TEST_DATA_DIR").ok();
            let previous_home = std::env::var("HOME").ok();
            std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", &root);
            std::env::set_var("HOME", &root);
            Self {
                root,
                previous_data_dir,
                previous_home,
            }
        }
    }

    impl Drop for TestEnvGuard {
        fn drop(&mut self) {
            match self.previous_data_dir.as_ref() {
                Some(value) => std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", value),
                None => std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR"),
            }
            match self.previous_home.as_ref() {
                Some(value) => std::env::set_var("HOME", value),
                None => std::env::remove_var("HOME"),
            }
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn lock_env() -> std::sync::MutexGuard<'static, ()> {
        crate::modules::test_support::env_lock()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    #[test]
    fn blank_profile_dir_is_created_and_reset_when_not_empty() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-blank-profile");
        let profile_dir = env.root.join("profile");

        prepare_blank_profile_dir(&profile_dir).expect("create blank profile");
        assert!(profile_dir.is_dir());

        // Like an empty instance: old content must be removed first.
        fs::write(profile_dir.join("auth.json"), "{\"tokens\":{}}").expect("write stale auth");
        prepare_blank_profile_dir(&profile_dir).expect("reset blank profile");
        assert!(!profile_dir.join("auth.json").exists());
    }

    #[test]
    fn credentials_detection_requires_a_complete_credential_payload() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-credentials");
        let profile_dir = env.root.join("profile");
        fs::create_dir_all(&profile_dir).expect("create profile dir");

        assert!(!official_credentials_present(&profile_dir));

        // A half-written file must not count as a finished sign-in.
        fs::write(profile_dir.join("auth.json"), "{\"tokens\":").expect("write partial file");
        assert!(!official_credentials_present(&profile_dir));

        fs::write(profile_dir.join("auth.json"), "{\"auth_mode\":\"chatgpt\"}")
            .expect("write placeholder file");
        assert!(!official_credentials_present(&profile_dir));

        fs::write(
            profile_dir.join("auth.json"),
            serde_json::json!({
                "auth_mode": "chatgpt",
                "tokens": { "access_token": "token", "id_token": "id" },
            })
            .to_string(),
        )
        .expect("write credential file");
        assert!(official_credentials_present(&profile_dir));
    }

    #[test]
    fn cleanup_removes_artifacts_and_reports_no_errors() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-cleanup");
        let profile_dir = env.root.join("codex-temp-login").join("session-a");
        prepare_blank_profile_dir(&profile_dir).expect("create blank profile");
        write_session_marker(&profile_dir, "session-a").expect("write marker");

        let errors = cleanup_profile_artifacts(&profile_dir);
        assert!(errors.is_empty(), "unexpected cleanup errors: {:?}", errors);
        assert!(!profile_dir.exists());
    }

    #[test]
    fn stale_sweep_removes_leftovers_but_keeps_the_active_session() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-sweep");
        let root = temp_login_root_dir().expect("resolve temp login root");
        let active_dir = root.join("active-session");
        let leftover_dir = root.join("leftover-session");
        prepare_blank_profile_dir(&active_dir).expect("create active profile");
        prepare_blank_profile_dir(&leftover_dir).expect("create leftover profile");

        lock_sessions().insert(
            "active-session".to_string(),
            SessionRuntime {
                profile_dir: active_dir.clone(),
                cancel: Arc::new(AtomicBool::new(false)),
                finished: false,
            },
        );

        let report = cleanup_stale_sessions();
        lock_sessions().remove("active-session");

        assert!(!leftover_dir.exists(), "leftover session should be removed");
        assert!(active_dir.exists(), "active session must not be removed");
        assert!(
            report
                .removed
                .iter()
                .any(|path| path.ends_with("leftover-session")),
            "cleanup report should list the removed directory: {:?}",
            report.removed
        );
    }

    #[test]
    fn pending_cleanup_retries_orphaned_runtime_dir_after_profile_was_removed() {
        let _lock = lock_env();
        let env = TestEnvGuard::new("codex-temp-login-pending");
        let root = temp_login_root_dir().expect("resolve temp login root");
        let profile_dir = root.join("partial-session");
        prepare_blank_profile_dir(&profile_dir).expect("create profile");

        // Half-cleaned state: profile folder deleted, runtime folder not.
        let runtime_dir = env
            .root
            .join("instances")
            .join("codex-app-data")
            .join("hash");
        fs::create_dir_all(&runtime_dir).expect("create runtime dir");
        register_pending_cleanup(PendingCleanupEntry {
            session_id: "partial-session".to_string(),
            profile_dir: profile_dir.to_string_lossy().to_string(),
            app_user_data_dir: Some(runtime_dir.to_string_lossy().to_string()),
        });
        fs::remove_dir_all(&profile_dir).expect("remove profile dir");

        cleanup_stale_sessions();

        assert!(
            !runtime_dir.exists(),
            "orphaned runtime dir should be removed by the sweep"
        );
        assert!(
            read_pending_cleanup_entries().is_empty(),
            "pending entry should be cleared once cleanup succeeds"
        );
    }
}
