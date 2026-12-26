const POST_REFRESH_RUNNING: u8 = 1;
const POST_REFRESH_PENDING: u8 = 2;
static CODEX_POST_REFRESH_STATE: AtomicU8 = AtomicU8::new(0);
static CODEX_AUTO_SWITCH_RECHECK_SCHEDULED: AtomicBool = AtomicBool::new(false);
const CODEX_AUTO_SWITCH_RECHECK_INTERVAL: Duration = Duration::from_secs(10);
const CODEX_AUTO_SWITCH_WAITING_FOR_IDLE: &str = "CODEX_AUTO_SWITCH_WAITING_FOR_IDLE";
const CODEX_AUTO_SWITCH_SELECTION_CHANGED: &str = "CODEX_AUTO_SWITCH_SELECTION_CHANGED";
static CODEX_SWITCH_REQUEST_RUNNING: AtomicBool = AtomicBool::new(false);

// A waiting request owns only this small admission flag, never the profile,
// token authority or global account-switch lock used by active runtimes.
struct CodexSwitchRequestGuard {
    account_id: String,
}

impl CodexSwitchRequestGuard {
    fn acquire(account_id: &str) -> Result<Self, String> {
        CODEX_SWITCH_REQUEST_RUNNING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "CODEX_SWITCH_ALREADY_RUNNING".to_string())?;
        clear_codex_switch_cancel(account_id);
        Ok(Self { account_id: account_id.to_string() })
    }
}

impl Drop for CodexSwitchRequestGuard {
    fn drop(&mut self) {
        clear_codex_switch_cancel(&self.account_id);
        CODEX_SWITCH_REQUEST_RUNNING.store(false, Ordering::Release);
    }
}

struct CodexPostRefreshRun<'a> {
    state: &'a AtomicU8,
    owns_worker: bool,
}

impl<'a> CodexPostRefreshRun<'a> {
    fn request(state: &'a AtomicU8) -> Option<Self> {
        let previous = state.fetch_or(
            POST_REFRESH_RUNNING | POST_REFRESH_PENDING,
            Ordering::AcqRel,
        );
        (previous & POST_REFRESH_RUNNING == 0).then(|| Self {
            state,
            owns_worker: true,
        })
    }

    async fn drain<F, Fut>(mut self, mut check: F)
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = ()>,
    {
        loop {
            // Requests before this point are covered by the snapshot about to be read.
            self.state.fetch_and(!POST_REFRESH_PENDING, Ordering::AcqRel);
            check().await;
            // Release ownership only if no refresh completed during the check.
            if self.state.compare_exchange(
                POST_REFRESH_RUNNING,
                0,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
                .is_ok()
            {
                self.owns_worker = false;
                return;
            }
        }
    }
}

impl Drop for CodexPostRefreshRun<'_> {
    fn drop(&mut self) {
        if self.owns_worker {
            self.state.store(0, Ordering::Release);
        }
    }
}

const CODEX_BATCH_DELETE_JOBS_DIR: &str = "codex_batch_delete_jobs";
const ANTIGRAVITY_BATCH_DELETE_JOBS_DIR: &str = "antigravity_batch_delete_jobs";
const ANTIGRAVITY_BATCH_DELETE_PREFIX: &str = "antigravity-delete-";
const CODEX_MAIL_PREVIEW_MAX_BYTES: usize = 512 * 1024;
static CODEX_BATCH_DELETE_JOBS: LazyLock<Mutex<HashMap<String, CodexBatchDeleteJob>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static BATCH_DELETE_SNAPSHOT_LOCK: Mutex<()> = Mutex::new(());
static CODEX_SWITCH_CANCEL_REQUESTS: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
static CODEX_AUTO_SWITCH_LAST_DEFER_KEY: LazyLock<Mutex<Option<String>>> =
    LazyLock::new(|| Mutex::new(None));

fn log_codex_auto_switch_deferred(target_id: &str, reason: &str) {
    let key = format!("{target_id}:{reason}");
    let mut last = CODEX_AUTO_SWITCH_LAST_DEFER_KEY
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if last.as_deref() == Some(key.as_str()) {
        return;
    }
    *last = Some(key);
    logger::log_info(&format!(
        "[AutoSwitch][Codex] Tạm hoãn tự đổi tài khoản: target_id={}, reason={}, kiểm tra lại sau {} giây",
        target_id,
        reason,
        CODEX_AUTO_SWITCH_RECHECK_INTERVAL.as_secs()
    ));
}

fn clear_codex_auto_switch_defer_log() {
    let mut last = CODEX_AUTO_SWITCH_LAST_DEFER_KEY
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    *last = None;
}

fn request_codex_switch_cancel(account_id: &str) {
    CODEX_SWITCH_CANCEL_REQUESTS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(account_id.to_string());
}

fn clear_codex_switch_cancel(account_id: &str) {
    CODEX_SWITCH_CANCEL_REQUESTS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(account_id);
}

fn ensure_codex_switch_not_cancelled(account_id: &str) -> Result<(), String> {
    if CODEX_SWITCH_CANCEL_REQUESTS
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .contains(account_id)
    {
        Err("CODEX_START_CANCELLED".to_string())
    } else {
        Ok(())
    }
}

struct CodexSwitchProgressGuard {
    app: AppHandle,
    account_id: String,
    completed: bool,
}

impl Drop for CodexSwitchProgressGuard {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let _ = self.app.emit(
            "codex:switch-progress",
            serde_json::json!({
                "accountId": self.account_id,
                "type": "error",
            }),
        );
    }
}

fn emit_codex_switch_step(
    app: &AppHandle,
    account_id: &str,
    step: &str,
    status: &str,
    progress: u8,
    details: serde_json::Value,
) {
    let _ = app.emit(
        "codex:switch-progress",
        serde_json::json!({
            "accountId": account_id,
            "step": step,
            "stepStatus": status,
            "progress": progress,
            "details": details,
        }),
    );
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexBatchDeleteJobStatus {
    job_id: String,
    status: String,
    total: usize,
    completed: usize,
    failed: usize,
    errors: Vec<CodexBatchDeleteError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexBatchDeleteError {
    account_id: String,
    error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodexBatchDeleteJob {
    status: String,
    total: usize,
    completed: usize,
    failed: usize,
    errors: Vec<CodexBatchDeleteError>,
    account_ids: Vec<String>,
    next_index: usize,
    #[serde(default)]
    api_service_cleaned: bool,
    created_at: i64,
    updated_at: i64,
    #[serde(skip)]
    worker_running: bool,
}

fn now_unix_seconds() -> i64 {
    chrono::Utc::now().timestamp()
}

fn get_batch_delete_jobs_dir(job_id: &str) -> PathBuf {
    let data_dir = account::get_data_dir()
        .or_else(|_| account::resolve_data_dir())
        .unwrap_or_else(|_| crate::modules::data_paths::fallback_data_dir());
    data_dir.join(if job_id.starts_with(ANTIGRAVITY_BATCH_DELETE_PREFIX) {
        ANTIGRAVITY_BATCH_DELETE_JOBS_DIR
    } else {
        CODEX_BATCH_DELETE_JOBS_DIR
    })
}

fn sanitize_codex_batch_delete_job_id(job_id: &str) -> Result<String, String> {
    let trimmed = job_id.trim();
    if trimmed.is_empty() {
        return Err("Mã việc xoá hàng loạt đang trống".to_string());
    }
    if !trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err("Mã việc xoá hàng loạt không hợp lệ".to_string());
    }
    Ok(trimmed.to_string())
}

fn codex_batch_delete_job_snapshot_path(job_id: &str) -> Result<PathBuf, String> {
    let safe_id = sanitize_codex_batch_delete_job_id(job_id)?;
    Ok(get_batch_delete_jobs_dir(&safe_id).join(format!("{}.json", safe_id)))
}

fn ensure_codex_batch_delete_jobs_dir(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        return Ok(());
    }
    if path.exists() {
        return Err(format!(
            "Không tạo được thư mục cho việc xoá hàng loạt Codex: path={} không phải thư mục",
            path.display()
        ));
    }
    fs::create_dir(path).map_err(|error| {
        format!(
            "Không tạo được thư mục cho việc xoá hàng loạt Codex: path={}, error={}",
            path.display(),
            error
        )
    })
}

fn save_codex_batch_delete_job_snapshot(
    job_id: &str,
    job: &CodexBatchDeleteJob,
) -> Result<(), String> {
    let path = codex_batch_delete_job_snapshot_path(job_id)?;
    if let Some(parent) = path.parent() {
        ensure_codex_batch_delete_jobs_dir(parent)?;
    }
    let content = serde_json::to_string_pretty(job)
        .map_err(|error| format!("Không chuyển được việc xoá hàng loạt Codex sang JSON: {}", error))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, content).map_err(|error| {
        format!(
            "Không ghi được trạng thái việc xoá hàng loạt Codex: path={}, error={}",
            tmp_path.display(),
            error
        )
    })?;
    fs::rename(&tmp_path, &path).map_err(|error| {
        let _ = fs::remove_file(&tmp_path);
        format!(
            "Không cập nhật được trạng thái việc xoá hàng loạt Codex: path={}, error={}",
            path.display(),
            error
        )
    })
}

fn save_codex_batch_delete_job_snapshot_best_effort(job_id: &str, job: &CodexBatchDeleteJob) {
    if let Err(error) = save_codex_batch_delete_job_snapshot(job_id, job) {
        logger::log_warn(&format!(
            "[Codex Batch Delete] Không lưu được trạng thái công việc: job_id={}, error={}",
            job_id, error
        ));
    }
}

fn load_codex_batch_delete_job_snapshot(
    job_id: &str,
) -> Result<Option<CodexBatchDeleteJob>, String> {
    let path = codex_batch_delete_job_snapshot_path(job_id)?;
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(&path).map_err(|error| {
        format!(
            "Không đọc được trạng thái việc xoá hàng loạt Codex: path={}, error={}",
            path.display(),
            error
        )
    })?;
    let mut job: CodexBatchDeleteJob = serde_json::from_str(&content).map_err(|error| {
        format!(
            "Trạng thái việc xoá hàng loạt Codex bị hỏng: path={}, error={}",
            path.display(),
            error
        )
    })?;
    if job.status == "running" {
        job.status = "paused".to_string();
    }
    Ok(Some(job))
}

fn remove_codex_batch_delete_job_snapshot(job_id: &str) {
    if let Ok(path) = codex_batch_delete_job_snapshot_path(job_id) {
        let _ = fs::remove_file(path);
    }
}

fn ensure_codex_batch_delete_job_loaded(job_id: &str) -> Result<(), String> {
    {
        let jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        if jobs.contains_key(job_id) {
            return Ok(());
        }
    }
    let _snapshot_lock = BATCH_DELETE_SNAPSHOT_LOCK.lock().unwrap();
    if CODEX_BATCH_DELETE_JOBS.lock().unwrap().contains_key(job_id) {
        return Ok(());
    }
    let Some(job) = load_codex_batch_delete_job_snapshot(job_id)? else {
        return Err("Không có việc xoá hàng loạt này".to_string());
    };
    let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
    jobs.entry(job_id.to_string()).or_insert(job);
    Ok(())
}

fn codex_batch_delete_status(job_id: &str, job: &CodexBatchDeleteJob) -> CodexBatchDeleteJobStatus {
    CodexBatchDeleteJobStatus {
        job_id: job_id.to_string(),
        status: job.status.clone(),
        total: job.total,
        completed: job.completed,
        failed: job.failed,
        errors: job.errors.clone(),
    }
}

fn get_codex_batch_delete_job_status(job_id: &str) -> Result<CodexBatchDeleteJobStatus, String> {
    ensure_codex_batch_delete_job_loaded(job_id)?;
    let jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
    let job = jobs
        .get(job_id)
        .ok_or_else(|| "Không có việc xoá hàng loạt này".to_string())?;
    Ok(codex_batch_delete_status(job_id, job))
}

async fn run_account_pool_cleanup_best_effort<F>(
    scope: &str,
    account_count: usize,
    timeout: Duration,
    cleanup: F,
) where
    F: std::future::Future<Output = Result<(), String>>,
{
    if account_count == 0 {
        return;
    }
    match tokio::time::timeout(timeout, cleanup).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            logger::log_warn(&format!(
                "[Codex Delete] Không gỡ được tài khoản khỏi nhóm dùng cho Dịch vụ API trước khi xoá, vẫn xoá tài khoản trên máy: scope={}, account_count={}, error={}",
                scope,
                account_count,
                error
            ));
        }
        Err(_) => {
            logger::log_warn(&format!(
                "[Codex Delete] Gỡ tài khoản khỏi nhóm dùng cho Dịch vụ API quá lâu, vẫn xoá tài khoản trên máy: scope={}, account_count={}",
                scope,
                account_count
            ));
        }
    }
}

async fn cleanup_accounts_from_api_service_best_effort(scope: &str, account_ids: &[String]) {
    run_account_pool_cleanup_best_effort(
        scope,
        account_ids.len(),
        Duration::from_secs(5),
        codex_local_access::remove_deleted_accounts_from_local_access_pool(account_ids),
    )
    .await;
}

fn spawn_accounts_cleanup_from_api_service(scope: String, account_ids: Vec<String>) {
    if account_ids.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        cleanup_accounts_from_api_service_best_effort(&scope, &account_ids).await;
    });
}

async fn run_codex_batch_delete_job(job_id: String) {
    let antigravity = job_id.starts_with(ANTIGRAVITY_BATCH_DELETE_PREFIX);
    loop {
        let (next_account_id, cleanup_ids, notify) = {
            let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
            let Some(job) = jobs.get_mut(&job_id) else {
                return;
            };
            let notify = antigravity && job.completed > job.failed;
            if job.status == "paused" {
                job.updated_at = now_unix_seconds();
                job.worker_running = false;
                (None, None, notify)
            } else if job.next_index >= job.account_ids.len() {
                job.status = if job.failed > 0 {
                    "failed".to_string()
                } else {
                    "completed".to_string()
                };
                job.updated_at = now_unix_seconds();
                job.worker_running = false;
                let cleanup_ids = if antigravity || job.api_service_cleaned {
                    None
                } else {
                    job.api_service_cleaned = true;
                    let failed_ids = job
                        .errors
                        .iter()
                        .map(|error| error.account_id.as_str())
                        .collect::<HashSet<_>>();
                    Some(
                        job.account_ids
                            .iter()
                            .filter(|account_id| !failed_ids.contains(account_id.as_str()))
                            .cloned()
                            .collect(),
                    )
                };
                (None, cleanup_ids, notify)
            } else {
                (Some(job.account_ids[job.next_index].clone()), None, false)
            }
        };

        let Some(next_account_id) = next_account_id else {
            persist_batch_delete_progress(&job_id).await;
            if notify {
                crate::modules::websocket::broadcast_data_changed("accounts_deleted");
            }
            if let Some(account_ids) = cleanup_ids {
                spawn_accounts_cleanup_from_api_service(format!("batch_job:{job_id}"), account_ids);
            }
            return;
        };
        let remove_account_id = next_account_id.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            if antigravity {
                account::delete_accounts(&[remove_account_id])
            } else {
                codex_account::remove_account(&remove_account_id)
            }
        })
        .await
        .map_err(|error| format!("Việc xoá hàng loạt chạy nền thất bại: {}", error))
        .and_then(|result| result);

        {
            let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
            let Some(job) = jobs.get_mut(&job_id) else {
                return;
            };
            job.completed += 1;
            job.next_index += 1;
            if let Err(error) = result {
                job.failed += 1;
                job.errors.push(CodexBatchDeleteError {
                    account_id: next_account_id,
                    error,
                });
            }
            job.updated_at = now_unix_seconds();
        }
        persist_batch_delete_progress(&job_id).await;
        tokio::task::yield_now().await;
    }
}

fn persist_current_batch_delete_job(job_id: &str) {
    // Serialize snapshot writes with removal and read the latest state after
    // acquiring the disk lock, so a queued writer cannot undo pause or clear.
    let _snapshot_lock = BATCH_DELETE_SNAPSHOT_LOCK.lock().unwrap();
    let snapshot = CODEX_BATCH_DELETE_JOBS.lock().unwrap().get(job_id).cloned();
    if let Some(snapshot) = snapshot {
        save_codex_batch_delete_job_snapshot_best_effort(job_id, &snapshot);
    }
}

async fn persist_batch_delete_progress(job_id: &str) {
    let job_id = job_id.to_owned();
    let _ = tauri::async_runtime::spawn_blocking(move || persist_current_batch_delete_job(&job_id)).await;
}

pub(super) fn start_account_batch_delete_job(
    account_ids: Vec<String>,
    antigravity: bool,
) -> Result<CodexBatchDeleteJobStatus, String> {
    let mut seen = HashSet::new();
    let normalized_ids: Vec<String> = account_ids
        .into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty() && (!antigravity || seen.insert(id.clone())))
        .collect();
    if normalized_ids.is_empty() {
        return Ok(CodexBatchDeleteJobStatus {
            job_id: String::new(),
            status: "completed".to_string(),
            total: 0,
            completed: 0,
            failed: 0,
            errors: Vec::new(),
        });
    }

    let platform = if antigravity { "antigravity" } else { "codex" };
    let job_id = format!("{platform}-delete-{}", uuid::Uuid::new_v4());
    let now = now_unix_seconds();
    let job = CodexBatchDeleteJob {
        status: "running".to_string(),
        total: normalized_ids.len(),
        completed: 0,
        failed: 0,
        errors: Vec::new(),
        account_ids: normalized_ids,
        next_index: 0,
        api_service_cleaned: false,
        created_at: now,
        updated_at: now,
        worker_running: true,
    };
    // The task snapshot helps crash recovery but must not block the deletion. Under a junction or reparse
    // point, creating a folder may fail with ERROR_UNTRUSTED_MOUNT_POINT.
    {
        let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        jobs.insert(job_id.clone(), job);
    }
    persist_current_batch_delete_job(&job_id);
    let task_job_id = job_id.clone();
    tauri::async_runtime::spawn(async move {
        run_codex_batch_delete_job(task_job_id).await;
    });

    get_codex_batch_delete_job_status(&job_id)
}

fn resume_codex_batch_delete_job(job_id: &str) -> Result<CodexBatchDeleteJobStatus, String> {
    ensure_codex_batch_delete_job_loaded(job_id)?;
    let should_spawn = {
        let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        let job = jobs
            .get_mut(job_id)
            .ok_or_else(|| "Không có việc xoá hàng loạt này".to_string())?;
        if matches!(job.status.as_str(), "completed" | "failed" | "running") {
            return Ok(codex_batch_delete_status(job_id, job));
        }
        job.status = "running".to_string();
        job.updated_at = now_unix_seconds();
        let should_spawn = !job.worker_running;
        job.worker_running = true;
        should_spawn
    };
    persist_current_batch_delete_job(job_id);
    if should_spawn {
        let task_job_id = job_id.to_string();
        tauri::async_runtime::spawn(async move {
            run_codex_batch_delete_job(task_job_id).await;
        });
    }
    get_codex_batch_delete_job_status(job_id)
}

fn pause_codex_batch_delete_job(job_id: &str) -> Result<CodexBatchDeleteJobStatus, String> {
    ensure_codex_batch_delete_job_loaded(job_id)?;
    let snapshot = {
        let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        let job = jobs
            .get_mut(job_id)
            .ok_or_else(|| "Không có việc xoá hàng loạt này".to_string())?;
        if job.status == "running" {
            job.status = "paused".to_string();
            job.updated_at = now_unix_seconds();
        }
        job.clone()
    };
    persist_current_batch_delete_job(job_id);
    Ok(codex_batch_delete_status(job_id, &snapshot))
}

fn retry_failed_codex_batch_delete_job(job_id: &str) -> Result<CodexBatchDeleteJobStatus, String> {
    ensure_codex_batch_delete_job_loaded(job_id)?;
    let should_spawn = {
        let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        let job = jobs
            .get_mut(job_id)
            .ok_or_else(|| "Không có việc xoá hàng loạt này".to_string())?;
        if job.worker_running || job.status == "running" || job.errors.is_empty() {
            return Ok(codex_batch_delete_status(job_id, job));
        }
        let mut retry_ids = Vec::new();
        for error in &job.errors {
            if !retry_ids.contains(&error.account_id) {
                retry_ids.push(error.account_id.clone());
            }
        }
        job.account_ids = retry_ids;
        job.total = job.account_ids.len();
        job.completed = 0;
        job.failed = 0;
        job.errors = Vec::new();
        job.next_index = 0;
        job.api_service_cleaned = false;
        job.status = "running".to_string();
        job.worker_running = true;
        job.updated_at = now_unix_seconds();
        !job.account_ids.is_empty()
    };
    persist_current_batch_delete_job(job_id);
    if should_spawn {
        let task_job_id = job_id.to_string();
        tauri::async_runtime::spawn(async move {
            run_codex_batch_delete_job(task_job_id).await;
        });
    }
    get_codex_batch_delete_job_status(job_id)
}

fn clear_codex_batch_delete_job(job_id: &str) {
    let _snapshot_lock = BATCH_DELETE_SNAPSHOT_LOCK.lock().unwrap();
    {
        let mut jobs = CODEX_BATCH_DELETE_JOBS.lock().unwrap();
        jobs.remove(job_id);
    }
    remove_codex_batch_delete_job_snapshot(job_id);
}

#[derive(Clone)]
struct CodexLaunchCredentialSnapshot {
    kind: String,
    source: String,
}

fn codex_launch_credential_kind_for_account(account: &CodexAccount) -> &'static str {
    if account.is_api_key_auth() {
        "api"
    } else {
        "account"
    }
}

fn codex_launch_credential_snapshot_for_account(
    account: &CodexAccount,
    source_prefix: &str,
) -> CodexLaunchCredentialSnapshot {
    CodexLaunchCredentialSnapshot {
        kind: codex_launch_credential_kind_for_account(account).to_string(),
        source: format!("{}{}", source_prefix, account.id),
    }
}

fn codex_launch_credential_snapshot_for_account_id(
    account_id: &str,
    source_prefix: &str,
) -> Option<CodexLaunchCredentialSnapshot> {
    let account_id = account_id.trim();
    if account_id.is_empty() {
        return None;
    }

    if crate::modules::codex_instance::is_api_service_bind_account_id(account_id)
        || crate::modules::codex_instance::parse_provider_gateway_bind_account_id(account_id)
            .is_some()
        || codex_local_access::is_local_access_runtime_account_id(account_id)
    {
        return Some(CodexLaunchCredentialSnapshot {
            kind: "api".to_string(),
            source: format!("{}{}", source_prefix, account_id),
        });
    }

    codex_account::load_account(account_id)
        .map(|account| codex_launch_credential_snapshot_for_account(&account, source_prefix))
}

fn read_codex_launch_credential_snapshot_for_dir(
    base_dir: &Path,
    bind_account_id: Option<&str>,
    include_current_index: bool,
) -> Option<CodexLaunchCredentialSnapshot> {
    if let Some(account_id) = codex_account::read_managed_projection_account_id_from_dir(base_dir) {
        if let Some(snapshot) =
            codex_launch_credential_snapshot_for_account_id(&account_id, "profile:")
        {
            return Some(snapshot);
        }
    }

    // The official client may keep the current OAuth snapshot in Keychain or its
    // profile auth store even when the managed projection marker is missing.
    // Prefer that runtime evidence before falling back to the instance binding.
    if let Some(account_id) = codex_account::oauth_account_id_for_runtime_dir(base_dir) {
        if let Some(snapshot) =
            codex_launch_credential_snapshot_for_account_id(&account_id, "runtime-oauth:")
        {
            return Some(snapshot);
        }
    }

    if let Some(bind_account_id) = bind_account_id {
        if let Some(snapshot) =
            codex_launch_credential_snapshot_for_account_id(bind_account_id, "bind:")
        {
            return Some(snapshot);
        }
    }

    include_current_index
        .then(codex_account::get_current_account)
        .flatten()
        .map(|account| codex_launch_credential_snapshot_for_account(&account, "current-index:"))
}

fn read_current_codex_launch_credential_snapshot() -> Option<CodexLaunchCredentialSnapshot> {
    let codex_home = codex_account::get_codex_home();
    let bind_account_id = crate::modules::codex_instance::load_default_settings()
        .ok()
        .and_then(|settings| settings.bind_account_id);
    read_codex_launch_credential_snapshot_for_dir(&codex_home, bind_account_id.as_deref(), true)
}

fn repair_codex_session_visibility_after_credential_kind_change(
    context: &str,
    before: Option<CodexLaunchCredentialSnapshot>,
    after: Option<CodexLaunchCredentialSnapshot>,
    auto_repair_mode: Option<codex_session_visibility::CodexSessionVisibilityAutoRepairMode>,
) {
    let (Some(before), Some(after)) = (before, after) else {
        return;
    };
    if before.kind == after.kind {
        return;
    }

    let auto_repair_mode = auto_repair_mode.unwrap_or_default();
    logger::log_info(&format!(
        "[Codex Session Visibility] {}: credential kind changed, defer quick repair to frontend notice, mode={}, from_kind={}, to_kind={}, from_source={}, to_source={}",
        context,
        auto_repair_mode.label(),
        before.kind,
        after.kind,
        before.source,
        after.source
    ));
}

fn restart_codex_specified_app_if_enabled(user_config: &config::UserConfig) {
    if !user_config.codex_restart_specified_app_on_switch {
        logger::log_info("Đang tắt tự mở lại ứng dụng đã chọn khi đổi Codex");
        return;
    }

    let path = user_config.codex_specified_app_path.trim();
    if path.is_empty() {
        logger::log_warn("Đang bật tự mở lại ứng dụng đã chọn khi đổi Codex nhưng chưa có đường dẫn ứng dụng, đã bỏ qua");
        return;
    }

    match process::restart_specified_app_by_path(path, 20) {
        Ok(()) => {
            logger::log_info(&format!("Đã mở lại ứng dụng đã chọn: {}", path));
        }
        Err(error) => {
            logger::log_warn(&format!("Không mở lại được ứng dụng đã chọn (path={}): {}", path, error));
        }
    }
}

async fn stop_default_codex_runtime_before_auth_commit(
    selected: Option<Option<uuid::Uuid>>,
) -> Result<(), String> {
    let codex_home = codex_account::get_codex_home();
    let launch_mode = crate::modules::codex_instance::load_default_settings()?.launch_mode;
    let instance = crate::commands::codex_instance::DEFAULT_INSTANCE_ID;
    crate::modules::codex_app_injection::stop_for_profile(&codex_home);

    if launch_mode == crate::models::InstanceLaunchMode::App {
        tauri::async_runtime::spawn_blocking(|| process::close_codex_default(20))
            .await
            .map_err(|error| format!("Không dừng được Codex đang chạy với tài khoản cũ: {}", error))??;
    } else {
        logger::log_info("[Codex Switch][Backend] Chế độ CLI không cần đóng bản desktop, tiếp tục ghi tài khoản mới");
    }

    crate::modules::codex_app_injection::record_after_desktop_stop(instance, selected).await;
    codex_local_access::stop_provider_gateways_for_profile(&codex_home).await;
    if let Err(error) = crate::modules::codex_instance::update_default_pid(None) {
        logger::log_warn(&format!(
            "[Codex Switch][Backend] Không xoá được PID của phiên bản mặc định, tiếp tục ghi tài khoản mới: {}",
            error
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn list_codex_accounts() -> Result<Vec<CodexAccount>, String> {
    tauri::async_runtime::spawn_blocking(codex_account::list_accounts_checked)
        .await
        .map_err(|error| format!("Không đọc được tài khoản Codex: {}", error))?
}

#[tauri::command]
pub fn get_current_codex_account() -> Result<Option<CodexAccount>, String> {
    Ok(codex_account::get_current_account())
}

#[tauri::command]
pub async fn get_codex_profile_lifetime_tokens(account_id: String) -> Result<Option<u64>, String> {
    let account = tauri::async_runtime::spawn_blocking(move || {
        if codex_account::account_storage_status(&account_id)?
            != codex_account::CodexAccountStorageStatus::Present
        {
            return Ok(None);
        }
        codex_account::load_account_checked(&account_id)
    })
    .await
    .map_err(|_| "CODEX_PROFILE_USAGE_ACCOUNT_READ_FAILED".to_string())??
    .ok_or_else(|| "CODEX_PROFILE_USAGE_ACCOUNT_NOT_FOUND".to_string())?;
    codex_quota::fetch_profile_lifetime_tokens(&account).await
}

#[tauri::command]
pub fn get_codex_config_toml_path() -> Result<String, String> {
    let path = codex_account::get_codex_home().join("config.toml");
    Ok(path.to_string_lossy().to_string())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexStoragePaths {
    provider_store_path: String,
    config_path: String,
    auth_path: String,
}

#[tauri::command]
pub async fn get_codex_storage_paths() -> Result<CodexStoragePaths, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let data_dir = account::get_data_dir()?;
        let codex_home = codex_account::get_codex_home();
        Ok(CodexStoragePaths {
            provider_store_path: data_dir
                .join("codex_model_providers.json")
                .to_string_lossy()
                .to_string(),
            config_path: codex_home.join("config.toml").to_string_lossy().to_string(),
            auth_path: codex_home.join("auth.json").to_string_lossy().to_string(),
        })
    })
    .await
    .map_err(|error| format!("Không đọc được nơi lưu dữ liệu Codex: {}", error))?
}

#[tauri::command]
pub fn open_codex_config_toml(app: AppHandle) -> Result<(), String> {
    let path = codex_account::get_codex_home().join("config.toml");
    if !path.exists() {
        return Err(format!("Không tìm thấy tệp config.toml của Codex: {}", path.display()));
    }

    app.opener()
        .open_path(path.to_string_lossy().to_string(), None::<String>)
        .map_err(|e| format!("Không mở được config.toml của Codex: {}", e))
}

#[tauri::command]
pub async fn get_codex_quick_config() -> Result<CodexQuickConfig, String> {
    tauri::async_runtime::spawn_blocking(codex_account::load_current_quick_config)
        .await
        .map_err(|error| format!("Không đọc được cấu hình nhanh của Codex: {}", error))?
}

#[tauri::command]
pub async fn get_codex_model_instructions() -> Result<codex_account::CodexModelInstructionsSetting, String> {
    tauri::async_runtime::spawn_blocking(|| {
        codex_account::read_model_instructions_setting(&codex_account::get_codex_home())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_codex_model_instructions(
    path: Option<String>,
) -> Result<codex_account::CodexModelInstructionsSetting, String> {
    tauri::async_runtime::spawn_blocking(move || {
        codex_account::save_model_instructions_setting(&codex_account::get_codex_home(), path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_codex_subagent_defaults() -> Result<codex_account::CodexSubagentDefaults, String> {
    tauri::async_runtime::spawn_blocking(|| {
        codex_account::read_subagent_defaults(&codex_account::get_codex_home())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_codex_subagent_defaults(
    defaults: codex_account::CodexSubagentDefaults,
) -> Result<codex_account::CodexSubagentDefaults, String> {
    tauri::async_runtime::spawn_blocking(move || {
        codex_account::save_subagent_defaults(&codex_account::get_codex_home(), defaults)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_codex_context_management(
    experimental_mode: bool,
) -> Result<CodexQuickConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        codex_account::save_context_management_for_base_dir(
            &codex_account::get_codex_home(),
            experimental_mode,
        )
    })
    .await
    .map_err(|error| format!("Không lưu được công tắc quản lý ngữ cảnh Codex: {}", error))?
}

#[tauri::command]
pub async fn save_codex_quick_config(
    model_context_window: Option<i64>,
    auto_compact_token_limit: Option<i64>,
    experimental_model_catalog_enabled: Option<bool>,
    experimental_model_catalog_models: Option<
        Vec<crate::models::codex::CodexExperimentalModelDefinition>,
    >,
    experimental_model_catalog_default_model_id: Option<String>,
) -> Result<CodexQuickConfig, String> {
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let saved = codex_account::save_current_quick_config(
            model_context_window,
            auto_compact_token_limit,
            experimental_model_catalog_enabled,
            experimental_model_catalog_models,
            experimental_model_catalog_default_model_id,
        )?;
        crate::modules::codex_local_access::refresh_api_service_experimental_model_ids();
        Ok::<CodexQuickConfig, String>(saved)
    })
    .await
    .map_err(|error| format!("Không lưu được cấu hình nhanh của Codex: {}", error))??;
    crate::modules::codex_local_access::trigger_gateway_reload_in_background("Đã cập nhật danh mục mô hình thử nghiệm");
    Ok(saved)
}

#[tauri::command]
pub async fn save_codex_model_catalog(
    experimental_model_catalog_enabled: bool,
    experimental_model_catalog_models: Vec<crate::models::codex::CodexExperimentalModelDefinition>,
    experimental_model_catalog_default_model_id: Option<String>,
) -> Result<CodexQuickConfig, String> {
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let saved = codex_account::save_current_model_catalog_preserving_context(
            experimental_model_catalog_enabled,
            experimental_model_catalog_models,
            experimental_model_catalog_default_model_id,
        )?;
        crate::modules::codex_local_access::refresh_api_service_experimental_model_ids();
        Ok::<CodexQuickConfig, String>(saved)
    })
    .await
    .map_err(|error| format!("Không lưu được danh sách mô hình hiển thị trong Codex: {}", error))??;
    crate::modules::codex_local_access::trigger_gateway_reload_in_background("Đã cập nhật danh mục mô hình thử nghiệm");
    Ok(saved)
}

#[tauri::command]
pub(crate) async fn get_codex_base_catalog_source() -> crate::modules::codex_model_catalog::CatalogSource {
    crate::modules::codex_model_catalog::initialize().await;
    crate::modules::codex_model_catalog::source()
}

#[tauri::command]
pub async fn get_codex_model_reasoning_efforts(
    models: Vec<crate::models::codex::CodexExperimentalModelDefinition>,
    instance_id: Option<String>,
) -> Result<HashMap<String, Vec<String>>, String> {
    if models.len() > 1000 { return Err("MODEL_CONFIG_TOO_MANY_ITEMS".to_string()); }
    crate::modules::codex_model_catalog::initialize().await;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = codex_account::model_config_profile_dir(instance_id.as_deref().unwrap_or("__default__"))?;
        Ok(codex_account::model_reasoning_efforts_for_profile(&dir, &models))
    }).await.map_err(|_| "MODEL_CONFIG_READ_FAILED".to_string())?
}

#[tauri::command]
pub async fn preview_codex_model_config_import(instance_id: String, json_content: String,
    conflict_strategy: Option<String>) -> Result<crate::models::codex::CodexModelConfigImportPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = codex_account::model_config_profile_dir(&instance_id)?;
        codex_account::preview_model_config_import(&dir, &json_content,
            conflict_strategy.as_deref().unwrap_or("keep_existing"))
    }).await.map_err(|_| "MODEL_CONFIG_READ_FAILED".to_string())?
}

#[tauri::command]
pub async fn import_codex_model_config(app: AppHandle, instance_id: String, json_content: String,
    conflict_strategy: Option<String>, expected_revision: String)
    -> Result<crate::models::codex::CodexModelConfigImportPreview, String> {
    let event_instance_id = instance_id.clone();
    let event_revision = expected_revision.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let dir = codex_account::model_config_profile_dir(&instance_id)?;
        let result = codex_account::import_model_config(&dir, &json_content,
            conflict_strategy.as_deref().unwrap_or("keep_existing"), &expected_revision)?;
        crate::modules::codex_local_access::refresh_api_service_experimental_model_ids();
        Ok::<_, String>(result)
    }).await.map_err(|_| "MODEL_CONFIG_WRITE_FAILED".to_string())?;
    let (preview, before, after) = match result {
        Ok(value) => value,
        Err(error) => {
            let _ = app.emit("codex:model-config-imported", serde_json::json!({
                "instanceId": event_instance_id, "status": "error", "errorCode": "MODEL_CONFIG_WRITE_FAILED"
            }));
            return Err(error);
        }
    };
    crate::modules::codex_local_access::publish_model_config_service_import(&app, before, after).await;
    if preview.committed > 0 {
        crate::modules::codex_local_access::reload_active_gateway_after_model_config_import(event_instance_id.clone(), event_revision);
        let _ = app.emit("codex:model-config-imported", serde_json::json!({
            "instanceId": event_instance_id, "status": "saved", "committed": preview.committed,
            "models": preview.models, "defaultModelId": preview.default_model_id,
        }));
    }
    Ok(preview)
}

#[tauri::command]
pub async fn export_codex_model_config(instance_id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = codex_account::model_config_profile_dir(&instance_id)?;
        codex_account::export_model_config(&dir)
    }).await.map_err(|_| "MODEL_CONFIG_READ_FAILED".to_string())?
}

#[tauri::command]
pub async fn get_codex_app_speed_config() -> Result<CodexAppSpeedConfig, String> {
    tauri::async_runtime::spawn_blocking(codex_speed::get_app_speed_config)
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_codex_app_speed(speed: CodexAppSpeed) -> Result<CodexAppSpeedConfig, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let saved = codex_speed::write_official_app_speed(speed.clone())?;
        crate::modules::codex_instance::update_default_app_speed(speed)?;
        Ok(saved)
    }).await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_codex_api_service_app_speed_config() -> Result<CodexAppSpeedConfig, String> {
    tauri::async_runtime::spawn_blocking(codex_speed::get_api_service_app_speed_config)
        .await.map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_codex_api_service_app_speed(
    speed: CodexAppSpeed,
) -> Result<CodexAppSpeedConfig, String> {
    // Serialize preference writes and runtime acknowledgements so an older save
    // cannot overwrite a newer choice in the running API service.
    let _speed_guard = codex_local_access::api_service_speed_save_lock().lock().await;
    let runtime_speed = speed.clone();
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let saved = codex_speed::save_api_service_app_speed(speed.clone())?;
        let bind_id = crate::modules::codex_instance::CODEX_API_SERVICE_BIND_ACCOUNT_ID;
        let settings = crate::modules::codex_instance::load_default_settings()?;
        if settings.bind_account_id.as_deref() == Some(bind_id) {
            codex_speed::write_official_app_speed(speed.clone())?;
            crate::modules::codex_instance::update_default_app_speed(speed.clone())?;
        }
        for instance in crate::modules::codex_instance::update_bound_instances_app_speed(bind_id, speed.clone())? {
            codex_speed::write_app_speed_for_dir(std::path::Path::new(&instance.user_data_dir), speed.clone())?;
        }
        Ok::<_, String>(saved)
    }).await.map_err(|error| error.to_string())??;
    codex_local_access::sync_running_api_service_speed(runtime_speed).await?;
    Ok(saved)
}

#[tauri::command]
pub async fn update_codex_account_app_speed(
    account_id: String,
    speed: CodexAppSpeed,
) -> Result<CodexAccount, String> {
    tauri::async_runtime::spawn_blocking(move || update_codex_account_app_speed_blocking(account_id, speed))
        .await.map_err(|error| error.to_string())?
}

fn update_codex_account_app_speed_blocking(account_id: String, speed: CodexAppSpeed) -> Result<CodexAccount, String> {
    let account = codex_account::update_account_app_speed(&account_id, speed)?;
    let account_speed = account.app_speed.clone();
    let current_account_id = codex_account::load_account_index().current_account_id;
    let provider_gateway_bind_account_id =
        crate::modules::codex_instance::provider_gateway_bind_account_id(&account_id);
    let default_bind_account_id = crate::modules::codex_instance::load_default_settings()
        .ok()
        .and_then(|settings| settings.bind_account_id);
    let default_bind_matches_provider_gateway = provider_gateway_bind_account_id
        .as_deref()
        .map(|bind_account_id| default_bind_account_id.as_deref() == Some(bind_account_id))
        .unwrap_or(false);
    if current_account_id.as_deref() == Some(account_id.as_str())
        || default_bind_account_id.as_deref() == Some(account_id.as_str())
        || default_bind_matches_provider_gateway
    {
        codex_speed::write_official_app_speed(account_speed.clone())?;
        let _ = crate::modules::codex_instance::update_default_app_speed(account_speed.clone());
        if default_bind_matches_provider_gateway {
            if let Ok(default_dir) = crate::modules::codex_instance::get_default_codex_home() {
                codex_local_access::reload_provider_gateway_for_profile_in_background(
                    default_dir,
                    account_id.clone(),
                    "Cập nhật tốc độ của tài khoản dùng gateway nhà cung cấp mặc định",
                );
            }
        }
    }

    let bound_instances = crate::modules::codex_instance::update_bound_instances_app_speed(
        &account_id,
        account_speed.clone(),
    )?;
    for instance in bound_instances {
        codex_speed::write_app_speed_for_dir(
            std::path::Path::new(&instance.user_data_dir),
            account_speed.clone(),
        )?;
    }

    if let Some(provider_gateway_bind_account_id) = provider_gateway_bind_account_id.as_deref() {
        let provider_gateway_bound_instances =
            crate::modules::codex_instance::update_bound_instances_app_speed(
                provider_gateway_bind_account_id,
                account_speed.clone(),
            )?;
        for instance in provider_gateway_bound_instances {
            codex_speed::write_app_speed_for_dir(
                std::path::Path::new(&instance.user_data_dir),
                account_speed.clone(),
            )?;
            codex_local_access::reload_provider_gateway_for_profile_in_background(
                std::path::PathBuf::from(instance.user_data_dir),
                account_id.clone(),
                "Cập nhật tốc độ của tài khoản dùng gateway nhà cung cấp",
            );
        }
    }
    Ok(account)
}

#[tauri::command]
pub async fn refresh_codex_account_profile(account_id: String) -> Result<CodexAccount, String> {
    codex_account::refresh_account_profile(&account_id).await
}

/// Forced OAuth token rotation asked for by the user.
///
/// Uses refresh_token even while access_token is still valid. On failure the account stays as it is
/// and the frontend asks the user to retry or sign in again.
#[tauri::command]
pub async fn force_refresh_codex_tokens(account_id: String) -> Result<CodexAccount, String> {
    let account = codex_account::load_account(&account_id)
        .ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    if account.is_api_key_auth() {
        return Err("Tài khoản API Key không có token OAuth để làm mới".to_string());
    }
    if account.is_agent_identity_auth() {
        return Err("Tài khoản Agent Identity không có token OAuth để làm mới".to_string());
    }
    if account.is_web_session_auth() {
        return Err("Tài khoản Web Session không có token OAuth để làm mới".to_string());
    }
    if !codex_account::account_has_refresh_token(&account) {
        return Err("Tài khoản OAuth hiện tại thiếu refresh_token, hãy đăng nhập lại".to_string());
    }

    codex_account::force_refresh_managed_account(&account_id, "Người dùng yêu cầu làm mới token ngay").await
}

/// Clears the "client jumped to the sign-in page" mark recorded through CDP.
///
/// Only the state shown on the account card changes, not the token, the remote sign-in or the API service.

/// Switches the Codex account, checking the token first.
/// Moving the default instance to a non-OAuth account turns its mixed model routing off and frees the gateway.
///
/// Mixed routing only makes sense with an OAuth subscription account that can sign in directly, so it must not block the switch.
async fn disable_default_model_routing_for_non_oauth_switch() {
    let routing_enabled = crate::modules::codex_instance::load_default_settings()
        .ok()
        .and_then(|settings| settings.model_routing)
        .is_some_and(|routing| routing.enabled);
    if !routing_enabled {
        return;
    }
    if let Err(error) = crate::modules::codex_instance::disable_model_routing(
        crate::modules::codex_instance::CODEX_DEFAULT_INSTANCE_ID,
    ) {
        logger::log_warn(&format!(
            "[Codex đổi tài khoản] Không tắt được định tuyến mô hình kết hợp của phiên bản mặc định: {}",
            error
        ));
        return;
    }
    if let Ok(default_dir) = crate::modules::codex_instance::get_default_codex_home() {
        if let Err(error) =
            crate::modules::codex_local_access::release_instance_gateway_for_profile(&default_dir)
                .await
        {
            logger::log_warn(&format!(
                "[Codex đổi tài khoản] Không dừng được gateway định tuyến kết hợp của phiên bản mặc định: {}",
                error
            ));
        }
    }
}

async fn switch_codex_account_internal(
    app: AppHandle,
    account_id: String,
    auto_repair_mode: Option<codex_session_visibility::CodexSessionVisibilityAutoRepairMode>,
    reauth_token_generation: Option<u64>,
    launch_after_switch: Option<bool>,
    automatic: Option<codex_account::CodexAutoSwitchSelection>,
) -> Result<CodexAccount, String> {
    let codex_home = codex_account::get_codex_home();
    let _request_guard = CodexSwitchRequestGuard::acquire(&account_id)?;
    if let Some(selection) = automatic.as_ref() {
        require_current_auto_switch_selection(selection)?;
    }
    let mut progress_guard = CodexSwitchProgressGuard {
        app: app.clone(),
        account_id: account_id.clone(),
        completed: false,
    };
    emit_codex_switch_step(
        &app,
        &account_id,
        "credentials",
        "running",
        4,
        serde_json::json!({}),
    );
    let flow_started = Instant::now();
    logger::log_info(&format!(
        "[Codex Switch][Backend] switch_codex_account started: account_id={}",
        account_id
    ));
    let initial_account = codex_account::load_account(&account_id)
        .ok_or_else(|| format!("Tài khoản không tồn tại: {}", account_id))?;
    ensure_codex_switch_not_cancelled(&account_id)?;
    let is_oauth_account = !initial_account.is_api_key_auth()
        && !initial_account.is_agent_identity_auth()
        && !initial_account.is_web_session_auth();
    let access_token_present = !initial_account.tokens.access_token.trim().is_empty();
    let refresh_token_present = codex_account::account_has_refresh_token(&initial_account);
    let access_token_expires_at =
        codex_oauth::jwt_token_expiration_timestamp(&initial_account.tokens.access_token);
    let access_token_refresh_due =
        is_oauth_account && codex_oauth::is_token_expired(&initial_account.tokens.access_token);
    let is_reauth_handoff = reauth_token_generation.is_some();
    let credentials_need_refresh =
        !is_reauth_handoff && is_oauth_account && access_token_refresh_due;
    let initial_token_generation = initial_account.token_generation;
    let user_config = config::get_user_config();
    let launch_after_switch = launch_after_switch.unwrap_or(user_config.codex_launch_on_switch);
    // Country policy gates the desktop switch itself, including switches that
    // do not auto-launch. Do not mutate routing or refresh credentials first.
    let default_settings = crate::modules::codex_instance::load_default_settings()?;
    if default_settings.launch_mode != crate::models::InstanceLaunchMode::Cli {
        if let Err(error) = async {
            let target = crate::commands::codex_instance::resolve_codex_instance_start_target(
                crate::commands::codex_instance::DEFAULT_INSTANCE_ID,
            )?;
            crate::modules::codex_proxy_launch_guard::check_launch(
                &app, Some(&account_id), &target.user_data_dir, None,
            ).await?;
            ensure_codex_switch_not_cancelled(&account_id)?;
            if launch_after_switch {
                crate::modules::codex_instance::preflight_egress_proxy_for_bind_account(
                    Some(&account_id),
                ).await?;
                process::ensure_codex_launch_path_configured()?;
            }
            Ok::<(), String>(())
        }.await {
            let _ = app.emit("codex:switch-progress", serde_json::json!({
                "accountId": account_id, "type": "error", "error": error, "canRetry": true,
            }));
            progress_guard.completed = true;
            return Err(error);
        }
        ensure_codex_switch_not_cancelled(&account_id)?;
    }

    emit_codex_switch_step(
        &app,
        &account_id,
        "credentials",
        "completed",
        10,
        serde_json::json!({
            "accountKind": if is_oauth_account { "oauth" } else { "other" },
            "hasAccessToken": access_token_present,
            "hasRefreshToken": refresh_token_present,
        }),
    );
    // Quota-driven switches may defer while the runtime is in use. A user
    // requesting a switch proceeds directly to credential preparation.
    if automatic.is_some() && !default_runtime_allows_auto_switch().await {
        let _ = app.emit("codex:switch-progress", serde_json::json!({
            "accountId": account_id,
            "type": "cancelled",
            "error": CODEX_AUTO_SWITCH_WAITING_FOR_IDLE,
            "cancelled": true,
            "canRetry": false,
        }));
        progress_guard.completed = true;
        return Err(CODEX_AUTO_SWITCH_WAITING_FOR_IDLE.to_string());
    }
    ensure_codex_switch_not_cancelled(&account_id)?;
    let _profile_lease = codex_account::try_acquire_profile_mutation_lease(&codex_home, "oauth-account-switch")?;
    let previous_provider = codex_session_visibility::read_target_provider(&codex_home).ok();
    emit_codex_switch_step(
        &app,
        &account_id,
        "accessToken",
        if !is_oauth_account {
            "skipped"
        } else if access_token_refresh_due {
            "warning"
        } else {
            "running"
        },
        16,
        serde_json::json!({
            "present": access_token_present,
            "expiresAt": access_token_expires_at,
            "refreshDue": access_token_refresh_due,
            "opaque": access_token_present && access_token_expires_at.is_none(),
        }),
    );

    let previous_credential = read_current_codex_launch_credential_snapshot();
    logger::log_info(&format!(
        "[Codex Switch][Backend] previous credential resolved: account_id={}, elapsed_ms={}",
        account_id,
        flow_started.elapsed().as_millis()
    ));
    // Prepare and verify the target credentials first, then stop the old runtime and commit.
    // Desktop mode closes the official client; CLI mode keeps the terminal and only stops managed profile services.
    let switch_started = Instant::now();
    let step_app = app.clone();
    let step_account_id = account_id.clone();
    if credentials_need_refresh {
        emit_codex_switch_step(
            &app,
            &account_id,
            "refreshTokens",
            "running",
            26,
            serde_json::json!({
                "required": true,
                "hasRefreshToken": refresh_token_present,
            }),
        );
    } else {
        emit_codex_switch_step(
            &app,
            &account_id,
            "refreshTokens",
            "skipped",
            30,
            serde_json::json!({ "required": false }),
        );
    }
    let mut selected_desktop_thread = None;
    let selected_desktop_thread_out = &mut selected_desktop_thread;
    let before_commit = move || {
        let step_app = step_app.clone();
        let step_account_id = step_account_id.clone();
        async move {
            ensure_codex_switch_not_cancelled(&step_account_id)?;
            let resume_selection = crate::modules::codex_app_injection::capture_before_desktop_stop(
                crate::commands::codex_instance::DEFAULT_INSTANCE_ID,
            ).await;
            if let Some(selection) = automatic.as_ref() {
                if launch_after_switch {
                    let thread = match resume_selection {
                        Some(thread) => thread,
                        None => crate::modules::codex_app_injection::capture_default_desktop_thread().await,
                    };
                    let resume_enabled = tauri::async_runtime::spawn_blocking(|| {
                        crate::modules::codex_session_resume::get(crate::commands::codex_instance::DEFAULT_INSTANCE_ID)
                            .is_ok_and(|settings| settings.enabled)
                    }).await.unwrap_or(false);
                    let anchor = if let Some(thread) = thread.filter(|_| resume_enabled) {
                        crate::modules::codex_app_injection::capture_desktop_resume_anchor(thread).await
                    } else {
                        None
                    };
                    *selected_desktop_thread_out = Some((thread, anchor));
                }
                if !default_runtime_allows_auto_switch().await {
                    return Err(CODEX_AUTO_SWITCH_WAITING_FOR_IDLE.to_string());
                }
                require_current_auto_switch_selection(selection)?;
            }
            ensure_codex_switch_not_cancelled(&step_account_id)?;
            if !is_oauth_account {
                // Change routing only after the last cancellation check.
                disable_default_model_routing_for_non_oauth_switch().await;
            }
            if credentials_need_refresh {
                let prepared_account = codex_account::load_account(&step_account_id);
                emit_codex_switch_step(
                    &step_app,
                    &step_account_id,
                    "refreshTokens",
                    "completed",
                    40,
                    serde_json::json!({
                        "required": true,
                        "tokenGenerationChanged": prepared_account.as_ref().is_some_and(|account| {
                            account.token_generation > initial_token_generation
                        }),
                    }),
                );
            }
            emit_codex_switch_step(
                &step_app,
                &step_account_id,
                "accessToken",
                if is_oauth_account {
                    "completed"
                } else {
                    "skipped"
                },
                42,
                serde_json::json!({
                    "present": access_token_present,
                    "expiresAt": codex_account::load_account(&step_account_id).as_ref().and_then(|account| {
                        codex_oauth::jwt_token_expiration_timestamp(&account.tokens.access_token)
                    }),
                    "refreshDue": false,
                    "opaque": access_token_present && access_token_expires_at.is_none(),
                }),
            );
            emit_codex_switch_step(
                &step_app,
                &step_account_id,
                "stopRuntime",
                "running",
                44,
                serde_json::json!({}),
            );
            let stopped_selection = if automatic.is_some() { Some(None) } else { resume_selection };
            stop_default_codex_runtime_before_auth_commit(stopped_selection).await?;
            emit_codex_switch_step(
                &step_app,
                &step_account_id,
                "stopRuntime",
                "completed",
                54,
                serde_json::json!({}),
            );
            emit_codex_switch_step(
                &step_app,
                &step_account_id,
                "writeCredentials",
                "running",
                58,
                serde_json::json!({}),
            );
            Ok(())
        }
    };
    let switch_result = if let Some(expected_generation) = reauth_token_generation {
        codex_account::switch_account_managed_after_reauth_with_before_commit(
            &account_id,
            expected_generation,
            before_commit,
        )
        .await
    } else {
        codex_account::switch_account_managed_with_before_commit_and_revalidation_options(
            &account_id,
            before_commit,
        )
        .await
    };
    ensure_codex_switch_not_cancelled(&account_id)?;
    let account = match switch_result {
        Ok(account) => account,
        Err(error) if is_deferred_auto_switch(&error) => {
            let _ = app.emit(
                "codex:switch-progress",
                serde_json::json!({ "accountId": account_id, "type": "cancelled", "cancelled": true }),
            );
            progress_guard.completed = true;
            return Err(error);
        }
        Err(error) => {
            let formatted_error = codex_account::format_account_switch_error(&account_id, error);
            let auth_failure = formatted_error.starts_with("CODEX_SWITCH_AUTH_REQUIRED:");
            let _ = app.emit(
                "codex:switch-progress",
                serde_json::json!({
                    "accountId": account_id,
                    "type": "error",
                    "error": formatted_error,
                    "canRetry": !auth_failure,
                }),
            );
            progress_guard.completed = true;
            return Err(formatted_error);
        }
    };
    logger::log_info(&format!(
        "[Codex Switch][Backend] switch_account_managed finished: account_id={}, elapsed_ms={}, total_ms={}",
        account_id,
        switch_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));
    emit_codex_switch_step(
        &app,
        &account_id,
        "writeCredentials",
        "completed",
        68,
        serde_json::json!({}),
    );
    emit_codex_switch_step(
        &app,
        &account_id,
        "syncSettings",
        "running",
        72,
        serde_json::json!({}),
    );
    let project_state_deferred = !launch_after_switch
        && crate::commands::codex_instance::profile_switch::prepare_desktop_state_after_switch(
            crate::commands::codex_instance::DEFAULT_INSTANCE_ID.to_string(),
            codex_home,
            previous_provider.filter(|_| crate::modules::codex_instance::load_default_settings()
                .is_ok_and(|settings| settings.launch_mode == crate::models::InstanceLaunchMode::App)),
        )
        .await;
    if is_reauth_handoff {
        let quota_account_id = account.id.clone();
        tokio::spawn(async move {
            if let Err(error) = Box::pin(codex_quota::refresh_account_quota_background(
                &quota_account_id,
            ))
            .await
            {
                logger::log_warn(&format!(
                    "Không làm mới được hạn mức sau khi đăng nhập lại và đổi tài khoản: account_id={}, error={}",
                    quota_account_id, error
                ));
            }
        });
    }
    let account_speed = account.app_speed.clone();
    let speed_started = Instant::now();
    codex_speed::write_official_app_speed(account_speed.clone())?;
    logger::log_info(&format!(
        "[Codex Switch][Backend] write official app speed finished: account_id={}, elapsed_ms={}, total_ms={}",
        account_id,
        speed_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));
    let repair_started = Instant::now();
    repair_codex_session_visibility_after_credential_kind_change(
        "after-account-switch",
        previous_credential,
        Some(codex_launch_credential_snapshot_for_account(
            &account,
            "target-account:",
        )),
        auto_repair_mode,
    );
    logger::log_info(&format!(
        "[Codex Switch][Backend] session visibility repair stage finished: account_id={}, elapsed_ms={}, total_ms={}",
        account_id,
        repair_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));

    // Also update the account bound to the default Codex instance (Antigravity uses other accounts)
    let default_settings_started = Instant::now();
    let default_bind_account_id =
        if crate::modules::codex_local_access::account_requires_provider_gateway(&account) {
            crate::modules::codex_instance::provider_gateway_bind_account_id(&account.id)
                .unwrap_or_else(|| account.id.clone())
        } else {
            account.id.clone()
        };
    if let Err(error) = crate::modules::codex_instance::bind_default_account_for_switch(
        &default_bind_account_id,
    ) {
        let _ = app.emit("codex:switch-progress", serde_json::json!({
            "accountId": account_id, "type": "error", "error": error,
            "canRetry": true,
        }));
        progress_guard.completed = true;
        return Err(error);
    }
    logger::log_info(&format!(
        "Đã cập nhật tài khoản gắn với phiên bản mặc định của Codex: {}", default_bind_account_id
    ));
    if let Err(e) = crate::modules::codex_instance::update_default_app_speed(account_speed) {
        logger::log_warn(&format!("Không cập nhật được tốc độ của phiên bản mặc định Codex: {}", e));
    }
    logger::log_info(&format!(
        "[Codex Switch][Backend] default settings update finished: account_id={}, elapsed_ms={}, total_ms={}",
        account_id,
        default_settings_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));

    // SSH projection is a follow-up. Do not delay local launch by several SSH
    // round trips or by an offline server's timeout. The worker serializes
    // remote writes and drops queued accounts superseded by a newer switch.
    let ssh_sync_app = app.clone();
    let ssh_sync_account = account.clone();
    tauri::async_runtime::spawn(async move {
        let started = Instant::now();
        crate::modules::ssh_server::sync_selected_servers_after_codex_switch(&ssh_sync_account, launch_after_switch, |ssh_sync| {
            if ssh_sync.succeeded() {
                logger::log_info(&format!(
                    "[Codex SSH] Đã đồng bộ sau khi đổi tài khoản: server_id={}, verified={}, elapsed_ms={}",
                    ssh_sync.server_id, ssh_sync.verified, started.elapsed().as_millis()
                ));
            } else {
                logger::log_warn(&format!(
                    "[Codex SSH] Đồng bộ sau khi đổi tài khoản thất bại: server_id={}, error={}",
                    ssh_sync.server_id,
                    ssh_sync.error.clone().unwrap_or_default()
                ));
            }
            let _ = ssh_sync_app.emit("codex:ssh-sync-result", &ssh_sync);
        }).await;
    });

    emit_codex_switch_step(
        &app,
        &account_id,
        "syncSettings",
        "completed",
        82,
        serde_json::json!({}),
    );

    if launch_after_switch {
        ensure_codex_switch_not_cancelled(&account_id)?;
        emit_codex_switch_step(
            &app,
            &account_id,
            "startClient",
            "running",
            86,
            serde_json::json!({}),
        );
        let launch_started = Instant::now();
        // `codex_start_default_with_prepared_profile` goes on to `codex_start_instance_internal`, so it shares the
        // token check, profile preparation and launch of the other instances.
        let launch_error =
            match crate::commands::codex_instance::codex_start_default_with_prepared_profile(
                app.clone(),
                true,
                Some("switch-and-start"),
                None,
                Some(&default_bind_account_id),
                selected_desktop_thread,
            )
            .await
            {
                Ok(_) => None,
                Err(e) => {
                    let formatted_error =
                        codex_account::format_account_switch_error(&account_id, e);
                    logger::log_warn(&format!("Không mở được Codex: {}", formatted_error));
                    Some(formatted_error)
                }
            };
        emit_codex_switch_step(
            &app,
            &account_id,
            "startClient",
            if launch_error.is_some() {
                "error"
            } else {
                "completed"
            },
            96,
            serde_json::json!({
                "error": launch_error.as_deref(),
                "canRetry": launch_error.is_some(),
            }),
        );
        logger::log_info(&format!(
            "[Codex Switch][Backend] codex_start_default_with_prepared_profile finished: account_id={}, elapsed_ms={}, total_ms={}",
            account_id,
            launch_started.elapsed().as_millis(),
            flow_started.elapsed().as_millis()
        ));
        if let Some(error) = launch_error {
            let auth_failure = error.starts_with("CODEX_SWITCH_AUTH_REQUIRED:");
            let _ = app.emit(
                "codex:switch-progress",
                serde_json::json!({
                    "accountId": account_id,
                    "type": "error",
                    "error": error.clone(),
                    "canRetry": !auth_failure,
                }),
            );
            progress_guard.completed = true;
            return Err(error);
        }
    } else {
        logger::log_info("Đang tắt tự mở Codex khi đổi tài khoản");
        emit_codex_switch_step(
            &app,
            &account_id,
            "startClient",
            "skipped",
            96,
            serde_json::json!({ "launchDisabled": true }),
        );
    }

    let restart_specified_started = Instant::now();
    restart_codex_specified_app_if_enabled(&user_config);
    logger::log_info(&format!(
        "[Codex Switch][Backend] restart specified app stage finished: account_id={}, elapsed_ms={}, total_ms={}",
        account_id,
        restart_specified_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));

    let tray_started = Instant::now();
    let _ = crate::modules::tray::update_tray_menu(&app);
    logger::log_info(&format!(
        "[Codex Switch][Backend] switch_codex_account finished: account_id={}, tray_elapsed_ms={}, total_ms={}",
        account_id,
        tray_started.elapsed().as_millis(),
        flow_started.elapsed().as_millis()
    ));
    let _ = app.emit(
        "codex:switch-progress",
        serde_json::json!({
            "accountId": account_id,
            "type": "complete",
            "stage": "completed",
            "progress": 100,
            "details": { "projectStateDeferred": project_state_deferred },
        }),
    );
    progress_guard.completed = true;
    clear_codex_switch_cancel(&account_id);
    Ok(account)
}

/// Asks a running switch and its launch to stop; credentials and sign-in state are not changed.
#[tauri::command]
pub async fn codex_cancel_account_switch(app: AppHandle, account_id: String) -> Result<(), String> {
    request_codex_switch_cancel(&account_id);
    let _ = app.emit(
        "codex:switch-progress",
        serde_json::json!({
            "accountId": account_id,
            "type": "cancelled",
            "error": "CODEX_START_CANCELLED",
            "cancelled": true,
        }),
    );
    Ok(())
}

fn require_current_auto_switch_selection(
    expected: &codex_account::CodexAutoSwitchSelection,
) -> Result<(), String> {
    if codex_account::pick_auto_switch_target_if_needed()?.as_ref() == Some(expected) {
        Ok(())
    } else {
        Err(CODEX_AUTO_SWITCH_SELECTION_CHANGED.to_string())
    }
}

fn is_deferred_auto_switch(error: &str) -> bool {
    matches!(error, CODEX_AUTO_SWITCH_WAITING_FOR_IDLE | CODEX_AUTO_SWITCH_SELECTION_CHANGED | "CODEX_SWITCH_ALREADY_RUNNING")
}

async fn runtime_switch_block_reason(instance_id: &str) -> Option<&'static str> {
    use crate::modules::codex_app_injection::{desktop_activity_for_instance, DesktopActivity};

    let instance = instance_id.to_owned();
    let target = tauri::async_runtime::spawn_blocking(move || {
        crate::commands::codex_instance::resolve_codex_instance_start_target(&instance)
    }).await;
    let Ok(Ok(target)) = target else {
        return Some("launch_mode_unavailable");
    };
    match desktop_activity_for_instance(instance_id).await {
        DesktopActivity::Busy => return Some("desktop_busy"),
        DesktopActivity::Unknown => return Some("desktop_activity_unknown"),
        DesktopActivity::Idle => {}
    }
    // Both clients can hold this profile even when only one is the preferred
    // launch mode. Replacing auth or stopping its gateway affects both.
    use crate::commands::codex_instance::cli_resume::{cli_switch_activity, CliSwitchActivity};
    match cli_switch_activity(target.user_data_dir).await {
        CliSwitchActivity::Idle => None,
        CliSwitchActivity::Busy => Some("cli_busy"),
        CliSwitchActivity::Unknown => Some("cli_activity_unknown"),
    }
}

async fn default_runtime_auto_switch_block_reason() -> Option<&'static str> {
    runtime_switch_block_reason(crate::commands::codex_instance::DEFAULT_INSTANCE_ID).await
}

/// Shared by switch-only and switch-and-launch paths. A failed activity probe
/// is a safe stop, never authorization to terminate an unobserved runtime.
pub(crate) async fn ensure_codex_runtime_idle_for_switch(instance_id: &str) -> Result<(), String> {
    let reason = tokio::time::timeout(Duration::from_secs(8), runtime_switch_block_reason(instance_id))
        .await.unwrap_or(Some("desktop_activity_unknown"));
    match reason {
        None => Ok(()),
        Some("desktop_busy" | "cli_busy") => Err("CODEX_SWITCH_RUNTIME_BUSY".to_string()),
        Some(_) => Err("CODEX_SWITCH_ACTIVITY_UNKNOWN".to_string()),
    }
}

async fn default_runtime_allows_auto_switch() -> bool {
    default_runtime_auto_switch_block_reason().await.is_none()
}

fn schedule_codex_auto_switch_recheck(app: &AppHandle) {
    if CODEX_AUTO_SWITCH_RECHECK_SCHEDULED.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(CODEX_AUTO_SWITCH_RECHECK_INTERVAL).await;
        CODEX_AUTO_SWITCH_RECHECK_SCHEDULED.store(false, Ordering::Release);
        run_codex_post_refresh_checks(&app).await;
    });
}

pub(crate) fn run_codex_post_refresh_checks(
    app: &AppHandle,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
    Box::pin(async move {
        let Some(run) = CodexPostRefreshRun::request(&CODEX_POST_REFRESH_STATE) else {
            return;
        };
        let app = app.clone();
        // The refresh caller may stop waiting. The worker can still drain its queue.
        let worker = tauri::async_runtime::spawn(async move {
            run.drain(|| run_codex_post_refresh_check_once(&app)).await;
        });
        if let Err(error) = worker.await {
            logger::log_warn(&format!("[AutoSwitch][Codex] Bước kiểm tra sau cùng thất bại: {error}"));
        }
    })
}

async fn run_codex_post_refresh_check_once(app: &AppHandle) {
    let mut switched = false;
    match codex_account::pick_auto_switch_target_if_needed() {
        Ok(Some(selection)) => {
            if let Some(reason) = default_runtime_auto_switch_block_reason().await {
                log_codex_auto_switch_deferred(&selection.target_id, reason);
                schedule_codex_auto_switch_recheck(app);
            } else {
                let target_id = selection.target_id.clone();
                // Keep the large switch state machine out of the post-refresh Future.
                match Box::pin(switch_codex_account_with_path_recovery(
                    app.clone(),
                    target_id.clone(),
                    None,
                    None,
                    None,
                    None,
                    Some(selection),
                ))
                .await
                {
                    Ok(switched_account) => {
                        clear_codex_auto_switch_defer_log();
                        logger::log_info(&format!(
                            "[AutoSwitch][Codex] Đã tự đổi tài khoản: target_id={}, email={}",
                            switched_account.id, switched_account.email
                        ));
                        switched = true;
                    }
                    Err(error) if is_deferred_auto_switch(&error) => {
                        log_codex_auto_switch_deferred(&target_id, &error);
                        schedule_codex_auto_switch_recheck(app);
                    }
                    Err(error) => {
                        clear_codex_auto_switch_defer_log();
                        logger::log_warn(&format!(
                            "[AutoSwitch][Codex] Không tự đổi được tài khoản: target_id={}, error={}",
                            target_id, error
                        ));
                    }
                }
            }
        }
        Ok(None) => {
            clear_codex_auto_switch_defer_log();
        }
        Err(error) => {
            clear_codex_auto_switch_defer_log();
            logger::log_warn(&format!("[AutoSwitch][Codex] Không kiểm tra được việc tự đổi tài khoản: {error}"));
        }
    }

    if !switched {
        if let Err(error) = codex_account::run_quota_alert_if_needed() {
            logger::log_warn(&format!("[QuotaAlert][Codex] Kiểm tra cảnh báo hạn mức thất bại: {error}"));
        }
    }
}

#[tauri::command]
pub async fn delete_codex_account(account_id: String) -> Result<(), String> {
    let delete_id = account_id.clone();
    tauri::async_runtime::spawn_blocking(move || codex_account::remove_account(&delete_id))
        .await.map_err(|error| error.to_string())??;
    // Return as soon as the local delete succeeds. Saving the API service pool and reloading the gateway
    // happen in the background, so a slow external process does not look like a failed delete.
    spawn_accounts_cleanup_from_api_service("single_delete".to_string(), vec![account_id]);
    Ok(())
}

#[tauri::command]
pub async fn delete_codex_accounts(account_ids: Vec<String>) -> Result<(), String> {
    let mut deleted_ids = Vec::new();
    let mut result = Ok(());
    // Keep encryption and disk I/O off the runtime, releasing the account
    // mutation lock between records so large batches cannot monopolize it.
    for account_id in account_ids {
        let delete_id = account_id.clone();
        let deleted = tauri::async_runtime::spawn_blocking(move || {
            codex_account::remove_account(&delete_id)
        })
        .await
        .map_err(|error| error.to_string())
        .and_then(|result| result);
        if let Err(error) = deleted {
            result = Err(error);
            break;
        }
        deleted_ids.push(account_id);
        tokio::task::yield_now().await;
    }
    if !deleted_ids.is_empty() {
        // Also clean up successful records when a later record failed.
        spawn_accounts_cleanup_from_api_service("multi_delete".to_string(), deleted_ids);
    }
    result
}

#[tauri::command]
pub async fn start_codex_batch_delete(
    account_ids: Vec<String>,
) -> Result<CodexBatchDeleteJobStatus, String> {
    tauri::async_runtime::spawn_blocking(move || start_account_batch_delete_job(account_ids, false))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_codex_batch_delete(job_id: String) -> Result<CodexBatchDeleteJobStatus, String> {
    tauri::async_runtime::spawn_blocking(move || get_codex_batch_delete_job_status(&job_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn resume_codex_batch_delete(
    job_id: String,
) -> Result<CodexBatchDeleteJobStatus, String> {
    tauri::async_runtime::spawn_blocking(move || resume_codex_batch_delete_job(&job_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn pause_codex_batch_delete(job_id: String) -> Result<CodexBatchDeleteJobStatus, String> {
    tauri::async_runtime::spawn_blocking(move || pause_codex_batch_delete_job(&job_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn retry_failed_codex_batch_delete(
    job_id: String,
) -> Result<CodexBatchDeleteJobStatus, String> {
    tauri::async_runtime::spawn_blocking(move || retry_failed_codex_batch_delete_job(&job_id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_codex_batch_delete(job_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clear_codex_batch_delete_job(&job_id))
        .await
        .map_err(|error| error.to_string())
}

/// Re-activate current account after import when needed.
pub(crate) async fn reactivate_imported_current_if_needed(imported: &[CodexAccount]) {
    if let Some(account) = codex_account::reactivate_if_imported_matches_current(imported).await {
        if let Err(e) = codex_speed::write_official_app_speed(account.app_speed.clone()) {
            logger::log_warn(&format!("[Codex nhập tài khoản] Không ghi được tốc độ ứng dụng sau khi kích hoạt lại: {}", e));
        }
    }
}

pub(crate) fn schedule_imported_codex_quota_refresh(app: &AppHandle, accounts: &[CodexAccount]) {
    if accounts.is_empty() {
        return;
    }
    let mut seen = std::collections::HashSet::new();
    let account_ids = accounts
        .iter()
        .filter(|account| !account.is_api_key_auth() && seen.insert(&account.id))
        .map(|account| account.id.clone())
        .collect();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        refresh_imported_codex_accounts(&app, account_ids).await;
    });
}

async fn refresh_imported_codex_accounts(app: &AppHandle, account_ids: Vec<String>) {
    let attempted = !account_ids.is_empty();
    let mut refreshed = false;
    for account_id in account_ids {
        match Box::pin(codex_quota::refresh_account_quota_background(&account_id)).await {
            Ok(_) => refreshed = true,
            Err(error) => {
                logger::log_warn(&format!(
                    "Không làm mới được hạn mức sau khi nhập tài khoản Codex: account_id={account_id}, error={error}"
                ));
            }
        }
    }

    if refreshed {
        Box::pin(run_codex_post_refresh_checks(app)).await;
    }
    if attempted {
        let _ = app.emit("accounts:changed", serde_json::json!({
            "platformId": "codex",
            "reason": "import-quota-refresh",
        }));
    }
    let _ = crate::modules::tray::update_tray_menu(app);
}

/// Import a named Codex access token account (`at-*` / personal access token).
#[tauri::command]
pub async fn import_codex_access_token_account(
    app: AppHandle,
    name: String,
    access_token: String,
) -> Result<CodexAccount, String> {
    let account = codex_account::import_access_token_account(name, access_token)?;
    let account_id = account.id.clone();
    if let Err(error) = codex_account::refresh_account_profile(&account_id).await {
        logger::log_warn(&format!(
            "Codex access token account profile refresh failed after import: account_id={}, error={}",
            account_id, error
        ));
    }
    let refreshed = codex_account::load_account(&account_id).unwrap_or(account);
    reactivate_imported_current_if_needed(std::slice::from_ref(&refreshed)).await;
    schedule_imported_codex_quota_refresh(&app, std::slice::from_ref(&refreshed));
    Ok(refreshed)
}

/// Profile folder that "import the local account" reads from.
///
/// The default instance uses the default `CODEX_HOME`; any other instance uses its own folder.
fn resolve_codex_local_import_dir(instance_id: Option<&str>) -> Result<PathBuf, String> {
    match instance_id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(instance_id) => {
            crate::modules::codex_instance::profile_dir_for_instance(instance_id)
        }
        None => Ok(crate::modules::codex_account::get_codex_home()),
    }
}

/// Import from the official Codex credential store.
///
/// An empty `instance_id` means the default instance; otherwise the credentials in that instance's profile are read.
#[tauri::command]
pub async fn import_codex_from_local(
    app: AppHandle,
    instance_id: Option<String>,
) -> Result<CodexAccount, String> {
    let base_dir = resolve_codex_local_import_dir(instance_id.as_deref())?;
    logger::log_info(&format!(
        "Đọc tài khoản Codex trên máy: instance_id={}, profile_dir={}",
        instance_id.as_deref().unwrap_or("<default>"),
        base_dir.display()
    ));
    let account = codex_account::import_from_local_at(&base_dir)?;
    reactivate_imported_current_if_needed(std::slice::from_ref(&account)).await;
    schedule_imported_codex_quota_refresh(&app, std::slice::from_ref(&account));
    Ok(account)
}

#[tauri::command]
pub async fn import_codex_from_json(
    app: AppHandle,
    json_content: String,
) -> Result<Vec<CodexAccount>, String> {
    let accounts = codex_account::import_from_json(&json_content).await?;
    reactivate_imported_current_if_needed(&accounts).await;
    schedule_imported_codex_quota_refresh(&app, &accounts);
    Ok(accounts)
}

#[tauri::command]
pub fn export_codex_accounts(account_ids: Vec<String>) -> Result<String, String> {
    codex_account::export_accounts(&account_ids)
}

/// Import Codex accounts from local files.
///
/// Only saves the accounts. Quotas are not checked, so a single import does not wait for the network.
#[tauri::command]
pub async fn import_codex_from_files(
    app: AppHandle,
    file_paths: Vec<String>,
) -> Result<codex_account::CodexFileImportResult, String> {
    let result = codex_account::import_from_files(file_paths).await?;
    reactivate_imported_current_if_needed(&result.imported).await;
    if !result.imported.is_empty() {
        let _ = crate::modules::tray::update_tray_menu(&app);
    }
    Ok(result)
}

#[tauri::command]
pub fn start_codex_batch_import_from_files(
    app: AppHandle,
    file_paths: Vec<String>,
    check_quota: bool,
) -> Result<codex_account::CodexBatchImportStartResult, String> {
    codex_account::start_codex_batch_import_from_files(app, file_paths, check_quota)
}

#[tauri::command]
pub fn cancel_codex_batch_import(session_id: String) -> Result<(), String> {
    codex_account::cancel_codex_batch_import(&session_id)
}

#[tauri::command]
pub fn resume_codex_batch_import(app: AppHandle, session_id: String) -> Result<(), String> {
    codex_account::resume_codex_batch_import(app, &session_id)
}

#[tauri::command]
pub fn get_codex_batch_import_preview(
    session_id: String,
) -> Result<codex_account::CodexBatchImportPreview, String> {
    codex_account::get_codex_batch_import_preview(&session_id)
}

#[tauri::command]
pub async fn confirm_codex_batch_import(
    app: AppHandle,
    session_id: String,
    item_ids: Vec<String>,
) -> Result<codex_account::CodexBatchImportConfirmResult, String> {
    let result = codex_account::confirm_codex_batch_import(&app, &session_id, &item_ids)?;
    reactivate_imported_current_if_needed(&result.imported).await;
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(result)
}

#[tauri::command]
pub async fn refresh_codex_quota(app: AppHandle, account_id: String) -> Result<CodexQuota, String> {
    // Box child Futures before awaiting them: boxing only the outer spawned IPC
    // task still constructs/moves its large inline state machine on the stack.
    // Keep the async command signature so Tauri uses its existing async wrapper.
    let result = Box::pin(codex_quota::refresh_account_quota(&account_id)).await;
    if result.is_ok() {
        Box::pin(run_codex_post_refresh_checks(&app)).await;
        let _ = crate::modules::tray::update_tray_menu(&app);
    }
    result
}

#[tauri::command]
pub async fn get_codex_reset_credits(
    account_id: String,
) -> Result<codex_quota::CodexResetCreditsSnapshot, String> {
    codex_quota::fetch_account_reset_credits(&account_id).await
}

#[tauri::command]
pub async fn consume_codex_reset_credit(account_id: String) -> Result<(), String> {
    codex_quota::consume_reset_credit(&account_id).await
}

#[tauri::command]
pub async fn refresh_codex_subscription_info(
    app: AppHandle,
    account_id: String,
) -> Result<CodexAccount, String> {
    let result = Box::pin(codex_quota::refresh_account_subscription_info(&account_id)).await;
    if result.is_ok() {
        let _ = crate::modules::tray::update_tray_menu(&app);
    }
    result
}

#[tauri::command]
pub async fn refresh_current_codex_quota(
    app: AppHandle,
    background: Option<bool>,
) -> Result<(), String> {
    let Some(account) = codex_account::get_current_account() else {
        return Err("Không tìm thấy tài khoản Codex hiện tại".to_string());
    };
    if account.is_api_key_auth() {
        return Ok(());
    }
    // The group turned refresh off: skip the automatic refresh of the current account silently
    let account_id = account.id.clone();
    let allowed = tauri::async_runtime::spawn_blocking(move || {
        codex_account::is_quota_refresh_enabled_for_account(&account_id)
    })
    .await
    .map_err(|error| error.to_string())?;
    if !allowed {
        logger::log_info(&format!(
            "[Codex Quota] Nhóm của tài khoản hiện tại đã tắt làm mới hạn mức, bỏ qua: account_id={}",
            account.id
        ));
        return Ok(());
    }

    let result = if background.unwrap_or(false) {
        Box::pin(codex_quota::refresh_account_quota_background(&account.id)).await
    } else {
        Box::pin(codex_quota::refresh_account_quota(&account.id)).await
    };
    if result.is_ok() {
        Box::pin(run_codex_post_refresh_checks(&app)).await;
        let _ = crate::modules::tray::update_tray_menu(&app);
        Ok(())
    } else {
        Err(result
            .err()
            .unwrap_or_else(|| "Không làm mới được hạn mức Codex".to_string()))
    }
}

#[tauri::command]
pub async fn refresh_all_codex_quotas(app: AppHandle) -> Result<i32, String> {
    let results = Box::pin(codex_quota::refresh_all_quotas()).await?;
    let success_count = results.iter().filter(|(_, r)| r.is_ok()).count();
    if success_count > 0 {
        Box::pin(run_codex_post_refresh_checks(&app)).await;
    }
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(success_count as i32)
}

/// Refresh quotas for a list of accounts with limited concurrency.
/// The tray update and post-check run once at the end so parallel refreshes do not disturb each other.
///
/// `respect_group_quota_refresh` defaults to true and skips accounts whose group turned refresh off;
/// an explicit group refresh passes false.
#[tauri::command]
pub async fn refresh_codex_quotas_batch(
    app: AppHandle,
    account_ids: Vec<String>,
    respect_group_quota_refresh: Option<bool>,
    background: Option<bool>,
) -> Result<i32, String> {
    let respect = respect_group_quota_refresh.unwrap_or(true);
    let results = if background.unwrap_or(false) {
        Box::pin(codex_quota::refresh_quotas_for_account_ids_in_background(
            &account_ids,
            respect,
        ))
        .await?
    } else {
        Box::pin(codex_quota::refresh_quotas_for_account_ids_with_options(
            &account_ids,
            respect,
        ))
        .await?
    };
    let success_count = results.iter().filter(|(_, r)| r.is_ok()).count();
    if success_count > 0 {
        Box::pin(run_codex_post_refresh_checks(&app)).await;
    }
    let _ = crate::modules::tray::update_tray_menu(&app);
    Ok(success_count as i32)
}

async fn save_codex_oauth_tokens(
    tokens: CodexTokens,
    reauth_account_id: Option<&str>,
    proxy_url: Option<String>,
) -> Result<CodexAccount, String> {
    let reauth_target = reauth_account_id.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });
    // The account already exists on a repeated sign-in. The proxy used here may be its own or the unified one;
    // both stay as configured, a sign-in never rewrites the binding.
    let persisted_proxy = if reauth_target.is_some() {
        None
    } else {
        proxy_url
    };
    let selected_proxy = persisted_proxy.is_some();
    let account = if let Some(account_id) = reauth_target {
        codex_account::upsert_account_for_reauth(tokens, account_id)?
    } else if let Some(proxy_url) = persisted_proxy {
        codex_account::upsert_account_with_proxy(tokens, proxy_url)?
    } else {
        codex_account::upsert_account(tokens)?
    };

    // An old official client may still hold an old auth.json of this account. A new sign-in queries the quota with
    // the credentials just saved so the live authority cannot restore the old token; a repeated sign-in refreshes
    // after the automatic switch is done.
    if reauth_target.is_none() {
        if let Err(e) = codex_quota::refresh_freshly_authorized_account_quota(
            &account.id,
            account.token_generation,
        )
        .await
        {
            logger::log_error(&format!("Không làm mới được hạn mức: {}", e));
        }
    }

    let loaded =
        codex_account::load_account(&account.id).ok_or_else(|| "Không đọc lại được tài khoản sau khi lưu".to_string())?;
    if selected_proxy {
        let for_sidecar = loaded.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if codex_local_access::sync_sidecar_auth_file_for_account(&for_sidecar).is_err() {
                logger::log_warn(&format!(
                    "Không chuyển được proxy của tài khoản OAuth sang tiến trình Dịch vụ API: account_id={}",
                    for_sidecar.id
                ));
            }
            if codex_local_access::collection_contains_account(&for_sidecar.id) {
                codex_local_access::trigger_gateway_reload_in_background("Đã cập nhật proxy của tài khoản OAuth");
            }
        });
    }
    if reauth_target.is_some() {
        if let Err(error) = codex_account::sync_bound_oauth_consumers_after_reauth(&loaded.id).await
        {
            logger::log_warn(&format!(
                "Không đồng bộ được những nơi dùng chung sau khi đăng nhập lại OAuth, thông tin đăng nhập đã lưu vẫn giữ: account_id={}, error={}",
                loaded.id, error
            ));
        }
    }
    logger::log_info(&format!(
        "Đã lưu tài khoản Codex OAuth: account_id={}, email={}",
        loaded.id, loaded.email
    ));
    Ok(loaded)
}

/// OAuth: start the sign-in, returns loginId + authUrl.
///
/// `reauth_account_id` only resolves the account's effective proxy (own binding, then unified proxy) when
/// `proxy_url` is not given. A first sign-in does not pass it.
#[tauri::command]
pub async fn codex_oauth_login_start(
    app_handle: AppHandle,
    proxy_url: Option<String>,
    reauth_account_id: Option<String>,
) -> Result<codex_oauth::CodexOAuthLoginStartResponse, String> {
    logger::log_info("Bắt đầu lệnh Codex OAuth start");
    let response =
        codex_oauth::start_oauth_login(app_handle, proxy_url, reauth_account_id).await?;
    logger::log_info(&format!(
        "Lệnh Codex OAuth start thành công: login_id={}",
        response.login_id
    ));
    Ok(response)
}

/// OAuth: official device flow, no local callback port
#[tauri::command]
pub async fn codex_oauth_device_auth_start(
    app_handle: AppHandle,
) -> Result<codex_oauth::CodexDeviceAuthStartResponse, String> {
    logger::log_info("Bắt đầu lệnh Codex OAuth device-auth");
    codex_oauth::start_device_auth(app_handle).await
}

/// OAuth: open the current authorization URL in the built-in private WebView
#[tauri::command]
pub fn codex_oauth_open_incognito_window(
    app_handle: AppHandle,
    auth_url: String,
) -> Result<(), String> {
    codex_oauth::open_incognito_oauth_window(&app_handle, &auth_url)
}

/// OAuth: open the current authorization URL in a private window of the system browser
#[tauri::command]
pub async fn codex_oauth_open_incognito_browser(auth_url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || codex_oauth::open_incognito_oauth_browser(&auth_url))
        .await
        .map_err(|error| {
            logger::log_warn(&format!("Codex private browser worker failed: {error}"));
            "CODEX_PRIVATE_BROWSER_LAUNCH_FAILED".to_string()
        })?
}

/// OAuth: finish the sign-in by loginId after the browser step
#[tauri::command]
pub async fn codex_oauth_login_completed(
    login_id: String,
    reauth_account_id: Option<String>,
) -> Result<CodexAccount, String> {
    let started_at_ms = chrono::Utc::now().timestamp_millis();
    logger::log_info(&format!(
        "Bắt đầu lệnh Codex OAuth completed: login_id={}, started_at_ms={}",
        login_id, started_at_ms
    ));
    let completion = match codex_oauth::complete_oauth_login(&login_id).await {
        Ok(completion) => completion,
        Err(e) => {
            logger::log_error(&format!(
                "Lệnh Codex OAuth completed thất bại: login_id={}, duration_ms={}, error={}",
                login_id,
                chrono::Utc::now().timestamp_millis() - started_at_ms,
                e
            ));
            return Err(e);
        }
    };
    let account = save_codex_oauth_tokens(completion.tokens, reauth_account_id.as_deref(), completion.proxy_url).await?;
    logger::log_info(&format!(
        "Lệnh Codex OAuth completed thành công: login_id={}, duration_ms={}, account_id={}, account_email={}",
        login_id,
        chrono::Utc::now().timestamp_millis() - started_at_ms,
        account.id,
        account.email
    ));
    Ok(account)
}

/// OAuth: cancel the sign-in by loginId (an empty login_id cancels the current one)
#[tauri::command]
pub fn codex_oauth_login_cancel(
    app_handle: AppHandle,
    login_id: Option<String>,
) -> Result<(), String> {
    logger::log_info(&format!(
        "Bắt đầu lệnh Codex OAuth cancel: login_id={}",
        login_id.as_deref().unwrap_or("<none>")
    ));
    let result = codex_oauth::cancel_oauth_flow_for(login_id.as_deref());
    logger::log_info(&format!(
        "Lệnh Codex OAuth cancel đã xong: {:?}",
        result.as_ref().map(|_| "ok").map_err(|e| e)
    ));
    result?;
    codex_oauth::close_oauth_window(&app_handle)
}

/// OAuth: submit the callback URL by hand when the local port cannot be reached
#[tauri::command]
pub fn codex_oauth_submit_callback_url(
    app_handle: AppHandle,
    login_id: String,
    callback_url: String,
) -> Result<(), String> {
    codex_oauth::submit_callback_url(login_id.as_str(), callback_url.as_str())?;
    let payload = serde_json::json!({ "loginId": login_id });
    let _ = app_handle.emit("codex-oauth-login-completed", payload);
    codex_oauth::close_oauth_window(&app_handle)?;
    Ok(())
}

#[tauri::command]
pub async fn add_codex_account_with_token(
    id_token: String,
    access_token: String,
    refresh_token: Option<String>,
) -> Result<CodexAccount, String> {
    let tokens = CodexTokens {
        id_token,
        access_token,
        refresh_token,
    };

    let account = codex_account::upsert_account(tokens)?;

    if let Err(e) = codex_quota::refresh_account_quota(&account.id).await {
        logger::log_error(&format!("Không làm mới được hạn mức: {}", e));
    }

    codex_account::load_account(&account.id).ok_or_else(|| "Không đọc lại được tài khoản sau khi lưu".to_string())
}

#[tauri::command]
pub fn add_codex_account_with_api_key(
    api_key: String,
    api_base_url: Option<String>,
    api_provider_mode: Option<CodexApiProviderMode>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_sync_model_catalog_to_codex: Option<bool>,
    api_wire_api: Option<String>,
    api_supports_websockets: Option<bool>,
    api_supports_vision: Option<bool>,
    api_model_vision_support: Option<std::collections::HashMap<String, bool>>,
    api_vision_routing_model: Option<String>,
    account_name: Option<String>,
    api_model_context_windows: Option<std::collections::HashMap<String, i64>>,
    api_auth_scheme: Option<String>,
) -> Result<CodexAccount, String> {
    let account = codex_account::upsert_api_key_account(
        api_key,
        api_base_url,
        api_provider_mode,
        api_provider_id,
        api_provider_name,
        api_model_catalog.unwrap_or_default(),
        api_sync_model_catalog_to_codex,
        api_wire_api,
        api_supports_websockets.unwrap_or(false),
        api_supports_vision.unwrap_or(false),
        api_model_vision_support.unwrap_or_default(),
        api_vision_routing_model,
        account_name,
        api_model_context_windows,
        api_auth_scheme.clone(),
    )?;
    codex_account::load_account(&account.id).ok_or_else(|| "Không đọc lại được tài khoản sau khi lưu".to_string())
}

#[tauri::command]
pub fn update_codex_account_name(account_id: String, name: String) -> Result<CodexAccount, String> {
    codex_account::update_account_name(&account_id, name)
}

#[tauri::command]
pub async fn use_codex_client_proxy_defaults(account_id: String) -> Result<CodexAccount, String> {
    if let Some(target) = crate::modules::codex_proxy_targets::desktop_target(&account_id).await? {
        crate::modules::codex_client_proxy::save(target.clone(), crate::modules::codex_client_proxy::Mode::ClientDefaults, None, None, None, std::collections::BTreeMap::new(), None).await?;
        return Ok(crate::modules::codex_client_proxy::target_view(&target).await?.account);
    }
    let account = crate::modules::codex_proxy_runtime::save_client_defaults(account_id).await?;
    let result = account.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if crate::modules::codex_local_access::sync_sidecar_auth_file_for_account(&account).is_err() {
            logger::log_warn("[CodexProxy] client-default setting saved; sidecar synchronization deferred");
        }
        if crate::modules::codex_local_access::collection_contains_account(&account.id) {
            crate::modules::codex_local_access::trigger_gateway_reload_in_background("Cập nhật proxy của tài khoản");
        }
    }).await.map_err(|_| "PROXY_SAVE_FAILED")?;
    Ok(result)
}

#[tauri::command]
pub async fn update_codex_account_egress_proxy(
    account_id: String,
    egress_proxy_url: Option<String>,
    disabled: Option<bool>,
) -> Result<CodexAccount, String> {
    if let Some(target) = crate::modules::codex_proxy_targets::desktop_target(&account_id).await? {
        // Desktop settings are never synchronized into provider sidecar auth files.
        return crate::modules::codex_client_proxy::save_account_binding(target, egress_proxy_url, disabled.unwrap_or(false)).await;
    }
    let saved = crate::modules::codex_proxy_targets::save(account_id, egress_proxy_url, disabled.unwrap_or(false)).await?;
    tauri::async_runtime::spawn_blocking(move || {
    let account = saved;
    if codex_local_access::sync_sidecar_auth_file_for_account(&account).is_err() {
        logger::log_warn(&format!(
            "Không chuyển được proxy của tài khoản sang tiến trình Dịch vụ API: account_id={}",
            account.id
        ));
    }
    if codex_local_access::collection_contains_account(&account.id) {
        codex_local_access::trigger_gateway_reload_in_background("Cập nhật proxy của tài khoản");
    }
    Ok(account)
    }).await.map_err(|_| "PROXY_SAVE_FAILED".to_string())?
}

#[tauri::command]
pub async fn test_codex_account_egress_proxy(
    account_id: String,
    request_id: String,
    proxy_url: Option<String>,
) -> Result<crate::modules::codex_proxy_probe::ProxyProbeResult, String> {
    let id = crate::modules::codex_proxy_targets::runtime_id(&account_id).await?;
    crate::modules::codex_proxy_probe::probe(id, request_id, proxy_url).await
}

#[tauri::command]
pub async fn cancel_codex_account_egress_proxy(account_id: String, request_id: String) -> Result<(), String> {
    let id = crate::modules::codex_proxy_targets::runtime_id(&account_id).await?;
    crate::modules::codex_proxy_probe::cancel(&id, &request_id)
}

#[tauri::command]
pub async fn measure_codex_account_proxy_latency(account_id: String) -> Result<crate::modules::codex_proxy_runtime::RuntimeStatus, String> {
    crate::modules::codex_proxy_targets::status(&account_id, true).await
}

#[tauri::command]
pub async fn get_codex_account_proxy_status(account_id: String) -> Result<crate::modules::codex_proxy_runtime::RuntimeStatus, String> {
    crate::modules::codex_proxy_targets::status(&account_id, false).await
}

#[tauri::command]
pub async fn restore_codex_account_proxy_entry(account_id: String) -> Result<(), String> {
    let id = crate::modules::codex_proxy_targets::runtime_id(&account_id).await?;
    crate::modules::codex_proxy_desktop_router::restore_account_entry(&id).await
}

#[tauri::command]
pub async fn update_codex_api_key_credentials(
    account_id: String,
    api_key: String,
    api_base_url: Option<String>,
    api_provider_mode: Option<CodexApiProviderMode>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_sync_model_catalog_to_codex: Option<bool>,
    api_wire_api: Option<String>,
    api_supports_websockets: Option<bool>,
    api_supports_vision: Option<bool>,
    api_model_vision_support: Option<std::collections::HashMap<String, bool>>,
    api_vision_routing_model: Option<String>,
    account_name: Option<String>,
    api_model_context_windows: Option<std::collections::HashMap<String, i64>>,
    api_auth_scheme: Option<String>,
) -> Result<CodexAccount, String> {
    tauri::async_runtime::spawn_blocking(move || codex_account::update_api_key_credentials(
        &account_id,
        api_key,
        api_base_url,
        api_provider_mode,
        api_provider_id,
        api_provider_name,
        api_model_catalog.unwrap_or_default(),
        api_sync_model_catalog_to_codex,
        api_wire_api,
        api_supports_websockets.unwrap_or(false),
        api_supports_vision.unwrap_or(false),
        api_model_vision_support.unwrap_or_default(),
        api_vision_routing_model,
        account_name,
        api_model_context_windows,
        api_auth_scheme.clone(),
    ))
    .await.map_err(|error| format!("Không cập nhật được API key: {}", error))?
}

#[tauri::command]
pub async fn sync_codex_api_key_provider_accounts(
    account_ids: Vec<String>,
    api_base_url: Option<String>,
    api_provider_mode: Option<CodexApiProviderMode>,
    api_provider_id: Option<String>,
    api_provider_name: Option<String>,
    api_model_catalog: Option<Vec<String>>,
    api_wire_api: Option<String>,
    api_supports_websockets: Option<bool>,
    api_supports_vision: Option<bool>,
    api_model_vision_support: Option<std::collections::HashMap<String, bool>>,
    api_vision_routing_model: Option<String>,
    api_model_context_windows: Option<std::collections::HashMap<String, i64>>,
    api_auth_scheme: Option<String>,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        codex_account::sync_api_key_provider_accounts(
            account_ids,
            api_base_url,
            api_provider_mode,
            api_provider_id,
            api_provider_name,
            api_model_catalog.unwrap_or_default(),
            api_wire_api,
            api_supports_websockets.unwrap_or(false),
            api_supports_vision.unwrap_or(false),
            api_model_vision_support.unwrap_or_default(),
            api_vision_routing_model,
            api_model_context_windows,
            api_auth_scheme.clone(),
        )
    })
    .await
    .map_err(|error| format!("Không đồng bộ được thông tin tài khoản nhà cung cấp cho Codex: {}", error))?
}

#[tauri::command]
pub async fn update_codex_api_key_bound_oauth_account(
    account_id: String,
    bound_oauth_account_id: Option<String>,
) -> Result<CodexAccount, String> {
    codex_account::update_api_key_bound_oauth_account(&account_id, bound_oauth_account_id).await
}

#[tauri::command]
pub async fn update_codex_account_tags(
    account_id: String,
    tags: Vec<String>,
) -> Result<CodexAccount, String> {
    codex_account::update_account_tags(&account_id, tags)
}

#[tauri::command]
pub async fn update_codex_account_instance_access(
    account_id: String,
    access_mode: Option<String>,
    startup_model: Option<String>,
    image_generation_account_ids: Option<Vec<String>>,
    image_generation_account_models: Option<std::collections::HashMap<String, String>>,
) -> Result<CodexAccount, String> {
    tauri::async_runtime::spawn_blocking(move || {
        codex_account::update_account_instance_access_with_image_models(
            &account_id,
            access_mode,
            startup_model,
            image_generation_account_ids,
            image_generation_account_models,
        )
    })
    .await
    .map_err(|error| format!("Không lưu được cách kết nối DeepSeek: {}", error))?
}

#[tauri::command]
pub async fn update_codex_account_api_model_mappings(
    account_id: String,
    mappings: Vec<CodexApiModelMapping>,
    api_model_context_windows: Option<std::collections::HashMap<String, i64>>,
) -> Result<CodexAccount, String> {
    let account = tauri::async_runtime::spawn_blocking(move || {
        codex_account::update_account_api_model_mappings(
            &account_id,
            mappings,
            api_model_context_windows,
        )
    })
    .await
    .map_err(|error| format!("Không lưu được bảng ánh xạ mô hình: {}", error))??;
    if codex_local_access::collection_contains_account(&account.id) {
        codex_local_access::trigger_gateway_reload_in_background("Lưu bảng ánh xạ mô hình của tài khoản");
    }
    Ok(account)
}

#[tauri::command]
pub async fn update_codex_account_note(
    account_id: String,
    note: Option<String>,
    two_factor_secret: Option<String>,
    account_password: Option<String>,
    phone_number: Option<String>,
    mail_url: Option<String>,
    chatgpt_account_id: Option<String>,
) -> Result<CodexAccount, String> {
    codex_account::update_account_note(
        &account_id,
        codex_account::CodexAccountNoteUpdate {
            note,
            two_factor_secret,
            account_password,
            phone_number,
            mail_url,
        },
        chatgpt_account_id,
    )
}

#[tauri::command]
pub async fn create_pending_codex_oauth_account(
    email: String,
    note: Option<String>,
    two_factor_secret: Option<String>,
    account_password: Option<String>,
    phone_number: Option<String>,
    mail_url: Option<String>,
) -> Result<CodexAccount, String> {
    codex_account::create_pending_oauth_account(
        email,
        codex_account::CodexAccountNoteUpdate {
            note,
            two_factor_secret,
            account_password,
            phone_number,
            mail_url,
        },
    )
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexMailPreviewFetchResult {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: String,
    pub truncated: bool,
}

#[tauri::command]
pub async fn fetch_codex_account_note_mail_url(
    mail_url: String,
) -> Result<CodexMailPreviewFetchResult, String> {
    let mail_url = mail_url.trim();
    if mail_url.is_empty() {
        return Err("MAIL_URL_EMPTY".to_string());
    }
    let parsed = reqwest::Url::parse(mail_url).map_err(|_| "MAIL_URL_INVALID".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("MAIL_URL_UNSUPPORTED_SCHEME".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent("CockpitTools-MailPreview/1.0")
        .build()
        .map_err(|e| format!("MAIL_PREVIEW_CLIENT_FAILED: {}", e))?;
    let response = client
        .get(parsed)
        .send()
        .await
        .map_err(|e| format!("MAIL_PREVIEW_REQUEST_FAILED: {}", e))?;
    let status = response.status();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("MAIL_PREVIEW_READ_FAILED: {}", e))?;
    let truncated = bytes.len() > CODEX_MAIL_PREVIEW_MAX_BYTES;
    let visible_bytes = if truncated {
        &bytes[..CODEX_MAIL_PREVIEW_MAX_BYTES]
    } else {
        &bytes[..]
    };
    let body = String::from_utf8_lossy(visible_bytes).into_owned();

    if !status.is_success() {
        return Err(format!("MAIL_PREVIEW_HTTP_FAILED:{}", status.as_u16()));
    }

    Ok(CodexMailPreviewFetchResult {
        status: status.as_u16(),
        content_type,
        body,
        truncated,
    })
}

#[tauri::command]
pub fn is_codex_oauth_port_in_use() -> Result<bool, String> {
    let port = codex_oauth::get_callback_port();
    process::is_port_in_use(port)
}

#[tauri::command]
pub fn close_codex_oauth_port() -> Result<u32, String> {
    let port = codex_oauth::get_callback_port();
    let killed = process::kill_port_processes(port)?;
    Ok(killed as u32)
}

/// Codex CLI and Node paths chosen by the user.
#[tauri::command]
pub fn codex_get_cli_runtime_config() -> Result<cli_runtime::CodexCliRuntimeConfig, String> {
    cli_runtime::load_runtime_config()
}

#[tauri::command]
pub fn codex_save_cli_runtime_config(
    codex_cli_path: Option<String>,
    node_path: Option<String>,
) -> Result<(), String> {
    cli_runtime::save_runtime_config(&cli_runtime::CodexCliRuntimeConfig {
        codex_cli_path,
        node_path,
    })
    .map(|_| ())
}

/// The Codex CLI that would run now, or `None` when no candidate starts.
#[tauri::command]
pub async fn codex_resolve_cli_path() -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(|| {
        cli_runtime::resolve_cli_runtime()
            .ok()
            .map(|runtime| runtime.binary_path)
    })
    .await
    .map_err(|error| error.to_string())
}

/// Restore the visible model catalog and the proxy takeover at startup
#[tauri::command]
pub async fn restore_codex_active_takeover_if_enabled(app: AppHandle) -> Result<bool, String> {
    let cfg = config::get_user_config();
    if !cfg.codex_auto_restore_takeover_on_launch {
        return Ok(false);
    }
    crate::modules::codex_model_catalog::initialize().await;
    let base_dir = codex_account::get_codex_home();
    let reapply_catalog_result =
        codex_account::reapply_experimental_model_policy_if_enabled(&base_dir)?;
    logger::log_info(&format!(
        "[Codex Auto-Restore] restore_codex_active_takeover_if_enabled executed: reapply_catalog={}",
        reapply_catalog_result
    ));
    Ok(reapply_catalog_result)
}

#[cfg(test)]
#[path = "codex_quota_future_tests.rs"]
mod codex_quota_future_tests;
