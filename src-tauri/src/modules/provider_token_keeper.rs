use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use tauri::AppHandle;
use tokio::sync::Notify;

use crate::modules::{codex_account, config, logger};

const TOKEN_KEEPER_TICK_SECONDS: u64 = 60;
const TOKEN_KEEPER_STARTUP_DELAY_SECONDS: u64 = 5 * 60;
const TOKEN_KEEPER_MAX_REFRESHES_PER_PLATFORM: usize = 3;
const TOKEN_KEEPER_IDLE_SCAN_SECONDS: i64 = 10 * 60;
const TOKEN_KEEPER_ACTIVE_SCAN_SECONDS: i64 = 60;
const REFRESH_FAILURE_BACKOFF_SECONDS: i64 = 15 * 60;
const TOKEN_KEEPER_LIST_TIMEOUT: Duration = Duration::from_secs(15);

static TOKEN_KEEPER_STARTED: AtomicBool = AtomicBool::new(false);
static TOKEN_KEEPER_CONFIG_CHANGED: LazyLock<Notify> = LazyLock::new(Notify::new);
static NEXT_ALLOWED_ATTEMPT_AT: LazyLock<Mutex<HashMap<String, i64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_PLATFORM_SCAN_AT: LazyLock<Mutex<HashMap<&'static str, i64>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static ACCOUNT_LIST_IN_FLIGHT: LazyLock<Mutex<HashSet<&'static str>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

struct AccountListInFlightGuard(&'static str);

impl Drop for AccountListInFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut in_flight) = ACCOUNT_LIST_IN_FLIGHT.lock() {
            in_flight.remove(self.0);
        }
    }
}

pub fn ensure_started(app_handle: AppHandle) {
    if TOKEN_KEEPER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    logger::log_info("[TokenKeeper] Đã bật giữ đăng nhập OAuth ở nền");
    tauri::async_runtime::spawn(async move {
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(TOKEN_KEEPER_STARTUP_DELAY_SECONDS)) => {}
            _ = TOKEN_KEEPER_CONFIG_CHANGED.notified() => {}
        }

        loop {
            run_refresh_cycle(&app_handle).await;
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(TOKEN_KEEPER_TICK_SECONDS)) => {}
                _ = TOKEN_KEEPER_CONFIG_CHANGED.notified() => {}
            }
        }
    });
}

pub fn notify_config_changed(app_handle: AppHandle, enabled: bool) {
    ensure_started(app_handle);
    reset_platform_scan_schedule();
    logger::log_info(&format!(
        "[TokenKeeper] Giữ đăng nhập OAuth ở nền đã {}, đã đồng bộ trạng thái chạy",
        if enabled { "bật" } else { "tắt" }
    ));
    TOKEN_KEEPER_CONFIG_CHANGED.notify_one();
}

async fn list_accounts_blocking<T, F>(platform: &'static str, list: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    {
        let mut in_flight = ACCOUNT_LIST_IN_FLIGHT
            .lock()
            .map_err(|_| format!("[TokenKeeper][{platform}] Khoá đọc danh sách tài khoản bị hỏng"))?;
        if !in_flight.insert(platform) {
            return Err(format!(
                "[TokenKeeper][{platform}] Lần đọc danh sách tài khoản trước chưa xong, bỏ qua lượt này"
            ));
        }
    }

    let task = tauri::async_runtime::spawn_blocking(move || {
        let _in_flight_guard = AccountListInFlightGuard(platform);
        list()
    });
    tokio::time::timeout(TOKEN_KEEPER_LIST_TIMEOUT, task)
        .await
        .map_err(|_| {
            format!(
                "[TokenKeeper][{platform}] Đọc danh sách tài khoản quá thời gian chờ ({:?}), chờ việc nền xong mới đọc lại",
                TOKEN_KEEPER_LIST_TIMEOUT
            )
        })?
        .map_err(|e| format!("[TokenKeeper][{platform}] Không đọc nền được danh sách tài khoản: {e}"))?
}

async fn run_refresh_cycle(app_handle: &AppHandle) {
    if !config::get_user_config().token_keeper_enabled {
        return;
    }

    let refreshed_any = refresh_platform_if_due("codex", refresh_due_codex_accounts).await;

    if refreshed_any {
        let _ = crate::modules::tray::update_tray_menu(app_handle);
    }
}

fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

fn allow_platform_scan(platform: &'static str) -> bool {
    let now = now_ts();
    let Ok(state) = NEXT_PLATFORM_SCAN_AT.lock() else {
        return true;
    };
    state.get(platform).map(|next| *next <= now).unwrap_or(true)
}

fn mark_platform_scan(platform: &'static str, refreshed_any: bool) {
    let next_delay = if refreshed_any {
        TOKEN_KEEPER_ACTIVE_SCAN_SECONDS
    } else {
        TOKEN_KEEPER_IDLE_SCAN_SECONDS
    };
    if let Ok(mut state) = NEXT_PLATFORM_SCAN_AT.lock() {
        state.insert(platform, now_ts() + next_delay);
    }
}

fn reset_platform_scan_schedule() {
    if let Ok(mut state) = NEXT_PLATFORM_SCAN_AT.lock() {
        state.clear();
    }
}

async fn refresh_platform_if_due<F, Fut>(platform: &'static str, refresh: F) -> bool
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = bool>,
{
    // A platform disabled in the platform layout takes no part in keeping tokens alive
    if !crate::modules::tray_layout::is_platform_enabled(platform) {
        return false;
    }

    if !allow_platform_scan(platform) {
        return false;
    }

    let refreshed_any = refresh().await;
    mark_platform_scan(platform, refreshed_any);
    refreshed_any
}

fn reached_platform_refresh_limit(attempted_refreshes: usize) -> bool {
    attempted_refreshes >= TOKEN_KEEPER_MAX_REFRESHES_PER_PLATFORM
}

fn allow_attempt(key: &str) -> bool {
    let now = now_ts();
    let Ok(state) = NEXT_ALLOWED_ATTEMPT_AT.lock() else {
        return true;
    };
    state.get(key).map(|next| *next <= now).unwrap_or(true)
}

fn clear_attempt_backoff(key: &str) {
    if let Ok(mut state) = NEXT_ALLOWED_ATTEMPT_AT.lock() {
        state.remove(key);
    }
}

fn mark_attempt_failure(key: &str) {
    if let Ok(mut state) = NEXT_ALLOWED_ATTEMPT_AT.lock() {
        state.insert(key.to_string(), now_ts() + REFRESH_FAILURE_BACKOFF_SECONDS);
    }
}

async fn refresh_due_codex_accounts() -> bool {
    let accounts = match list_accounts_blocking("codex", codex_account::list_accounts_checked).await
    {
        Ok(accounts) => accounts,
        Err(err) => {
            logger::log_warn(&format!(
                "[TokenKeeper][Codex] Không đọc được danh sách tài khoản, bỏ qua lượt giữ đăng nhập này: {}",
                err
            ));
            return false;
        }
    };

    let mut refreshed_any = false;
    let mut attempted_refreshes = 0usize;
    for account in accounts
        .into_iter()
        .filter(|account| !account.is_api_key_auth())
    {
        if reached_platform_refresh_limit(attempted_refreshes) {
            break;
        }
        if !account.requires_reauth && !codex_account::is_managed_auth_refresh_due(&account) {
            continue;
        }

        let key = format!("codex:{}", account.id);
        if !allow_attempt(&key) {
            continue;
        }

        match codex_account::keepalive_managed_account(&account.id, "TokenKeeper giữ đăng nhập").await
        {
            Ok(codex_account::CodexKeepaliveOutcome::Updated(updated)) => {
                attempted_refreshes += 1;
                clear_attempt_backoff(&key);
                refreshed_any = true;
                logger::log_info(&format!(
                    "[TokenKeeper][Codex] Đã giữ được đăng nhập: account_id={}, email={}",
                    updated.id, updated.email
                ));
            }
            Ok(codex_account::CodexKeepaliveOutcome::Unchanged) => {
                attempted_refreshes += 1;
                clear_attempt_backoff(&key);
            }
            Ok(codex_account::CodexKeepaliveOutcome::DeferredToDefaultProfile) => {
                clear_attempt_backoff(&key);
                logger::log_info(&format!(
                    "[TokenKeeper][Codex] Ứng dụng mặc định giữ cùng refresh token, để ứng dụng chính thức tự gia hạn: account_id={}",
                    account.id
                ));
            }
            Err(err) => {
                attempted_refreshes += 1;
                mark_attempt_failure(&key);
                logger::log_warn(&format!(
                    "[TokenKeeper][Codex] Không giữ được đăng nhập, sẽ thử lại thưa hơn: account_id={}, error={}",
                    account.id, err
                ));
            }
        }
    }

    refreshed_any
}
