use crate::models::codex::CodexTokens;
use crate::modules::logger;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use url::Url;
use uuid::Uuid;

const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const AUTH_ENDPOINT: &str = "https://auth.openai.com/oauth/authorize";
const TOKEN_ENDPOINT: &str = "https://auth.openai.com/oauth/token";
const SCOPES: &str =
    "openid profile email offline_access api.connectors.read api.connectors.invoke";
const ORIGINATOR: &str = "Codex Desktop";
const OAUTH_CALLBACK_PORT: u16 = 1455;
/// The official sign-in service falls back to 1457 when 1455 is taken; do the same.
const OAUTH_FALLBACK_CALLBACK_PORT: u16 = 1457;
const OAUTH_PORT_IN_USE_CODE: &str = "CODEX_OAUTH_PORT_IN_USE";
const OAUTH_STATE_FILE: &str = "codex_oauth_pending.json";
const OAUTH_WINDOW_LABEL: &str = "codex-oauth-incognito";
const OAUTH_TIMEOUT_SECONDS: i64 = 10 * 60;
const OFFICIAL_HOSTED_AUTH_ENDPOINT: &str = "https://chatgpt.com/codex/desktop-auth";
const OFFICIAL_CLIENT_IDENTITY_FILE: &str = "codex-official-client-identity.txt";
const TOKEN_REFRESH_SKEW_SECONDS: i64 = 300;
pub const ID_TOKEN_REFRESH_LEAD_SECONDS: i64 = 10 * 60;
const TOKEN_REFRESH_TIMEOUT: Duration = Duration::from_secs(25);
const DEVICE_USER_CODE_ENDPOINT: &str = "https://auth.openai.com/api/accounts/deviceauth/usercode";
const DEVICE_TOKEN_ENDPOINT: &str = "https://auth.openai.com/api/accounts/deviceauth/token";
const DEVICE_VERIFICATION_URL: &str = "https://auth.openai.com/codex/device";
const DEVICE_EXCHANGE_REDIRECT_URI: &str = "https://auth.openai.com/deviceauth/callback";
const DEVICE_TIMEOUT_SECONDS: u64 = 15 * 60;
const DEVICE_DEFAULT_POLL_SECONDS: u64 = 5;

pub fn get_callback_port() -> u16 {
    OAUTH_CALLBACK_PORT
}

fn apply_codex_auth_identity_headers(request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    request
        .header(
            "User-Agent",
            format!(
                "{}/{} ({}; {})",
                ORIGINATOR,
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        )
        .header("originator", ORIGINATOR)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexOAuthLoginStartResponse {
    pub login_id: String,
    pub auth_url: String,
    /// Proxy used by this sign-in; None means the default route.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<CodexOAuthLoginProxyUse>,
}

/// Description of that proxy: summary and editable address only, never credentials.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexOAuthLoginProxyUse {
    /// `account`: the effective proxy of the account signing in again; `explicit`: the address typed by the user.
    pub source: String,
    /// Protocol, server and port, or the resource name, masked like in account responses.
    pub summary: serde_json::Value,
    /// Address for the input box. A resource snapshot is not put back; the backend uses it through the sign-in session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexDeviceAuthStartResponse {
    pub login_id: String,
    pub user_code: String,
    pub verification_url: String,
    pub poll_interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexDeviceAuthErrorEvent {
    login_id: String,
    error: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexOAuthLoginCallbackEvent {
    login_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexOAuthLoginTimeoutEvent {
    login_id: String,
    callback_url: String,
    timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OAuthState {
    login_id: String,
    auth_url: String,
    redirect_uri: String,
    code_verifier: String,
    state: String,
    port: u16,
    expires_at: i64,
    code: Option<String>,
    #[serde(default)]
    device_auth_id: Option<String>,
    #[serde(default)]
    device_user_code: Option<String>,
    #[serde(default)]
    device_poll_interval_seconds: Option<u64>,
    #[serde(default)]
    exchange_redirect_uri: Option<String>,
    #[serde(default)]
    proxy_required: bool,
}

struct PendingOAuthProxy {
    login_id: String,
    raw_url: String,
    browser_url: String,
    request_url: String,
    tunnel: Option<crate::modules::codex_proxy_engine::NodeTunnel>,
}

pub struct CodexOAuthCompletion {
    pub tokens: CodexTokens,
    pub proxy_url: Option<String>,
}

lazy_static::lazy_static! {
    static ref OAUTH_STATE: Arc<Mutex<Option<OAuthState>>> = Arc::new(Mutex::new(None));
    static ref OAUTH_PROXY: Mutex<Option<PendingOAuthProxy>> = Mutex::new(None);
    static ref COMPLETE_ATTEMPT_SEQ: AtomicU64 = AtomicU64::new(0);
    static ref OFFICIAL_CLIENT_STABLE_ID: Mutex<Option<String>> = Mutex::new(None);
}
static OAUTH_START_GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn generate_base64url_token() -> String {
    let mut rng = rand::thread_rng();
    let bytes: Vec<u8> = (0..32).map(|_| rng.gen::<u8>()).collect();
    URL_SAFE_NO_PAD.encode(bytes)
}

fn generate_code_challenge(code_verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    let result = hasher.finalize();
    URL_SAFE_NO_PAD.encode(result)
}

fn now_timestamp() -> i64 {
    chrono::Utc::now().timestamp()
}

fn extract_token_error_code(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    value
        .get("error")
        .and_then(|item| item.as_str())
        .or_else(|| {
            value
                .get("error")
                .and_then(|item| item.get("code"))
                .and_then(|item| item.as_str())
        })
        .or_else(|| value.get("code").and_then(|item| item.as_str()))
        .filter(|code| {
            !code.is_empty()
                && code
                    .bytes()
                    .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'_')
        })
        .map(str::to_owned)
}

pub(crate) fn format_token_refresh_http_error(status: reqwest::StatusCode, body: &str) -> String {
    let mut message = format!("Làm mới token thất bại: status={}", status);
    if let Some(code) = extract_token_error_code(body) {
        message.push_str(&format!(", error_code={}", code));
    }
    message.push_str(&format!(", body_len={}", body.len()));
    message
}

fn load_pending_state_from_disk() -> Option<OAuthState> {
    match crate::modules::oauth_pending_state::load::<OAuthState>(OAUTH_STATE_FILE) {
        Ok(Some(state)) => {
            if state.expires_at <= now_timestamp() {
                let _ = crate::modules::oauth_pending_state::clear(OAUTH_STATE_FILE);
                None
            } else {
                Some(state)
            }
        }
        Ok(None) => None,
        Err(err) => {
            logger::log_warn(&format!(
                "Codex OAuth không đọc được trạng thái chờ đã lưu, đã bỏ qua: {}",
                err
            ));
            let _ = crate::modules::oauth_pending_state::clear(OAUTH_STATE_FILE);
            None
        }
    }
}

fn persist_state_to_disk(state: Option<&OAuthState>) {
    let result = match state {
        // Device auth is tied to an in-process poller. Do not restore a stale
        // device code after restart as if it were a local callback flow.
        Some(value) if value.device_auth_id.is_some() => {
            crate::modules::oauth_pending_state::clear(OAUTH_STATE_FILE)
        }
        Some(value) => crate::modules::oauth_pending_state::save(OAUTH_STATE_FILE, value),
        None => crate::modules::oauth_pending_state::clear(OAUTH_STATE_FILE),
    };
    if let Err(err) = result {
        logger::log_warn(&format!("Codex OAuth không lưu được trạng thái chờ: {}", err));
    }
}

fn hydrate_oauth_state_if_missing() {
    let mut guard = OAUTH_STATE.lock().unwrap();
    if guard.is_none() {
        *guard = load_pending_state_from_disk();
    }
}

fn set_oauth_state(state: Option<OAuthState>) {
    {
        let mut guard = OAUTH_STATE.lock().unwrap();
        *guard = state.clone();
    }
    persist_state_to_disk(state.as_ref());
    if state.is_none() {
        if let Ok(mut pending) = OAUTH_PROXY.lock() {
            pending.take();
        }
    }
}

fn active_proxy(login_id: &str) -> Result<(String, String, String), String> {
    let guard = OAUTH_PROXY.lock().map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?;
    let proxy = guard
        .as_ref()
        .filter(|proxy| {
            proxy.login_id == login_id
                && proxy
                    .tunnel
                    .as_ref()
                    .is_none_or(|tunnel| tunnel.is_running())
        })
        .ok_or("PROXY_OAUTH_UNAVAILABLE")?;
    Ok((
        proxy.raw_url.clone(),
        proxy.browser_url.clone(),
        proxy.request_url.clone(),
    ))
}

/// Read-only: effective proxy of the account signing in again (own binding > unified proxy > default).
///
/// Calls `codex_account_proxy::configured_url` instead of repeating the order. An unknown account gets no other account's
/// proxy, and a read failure is shown in the sign-in dialog.
async fn resolve_reauth_egress_proxy(account_id: &str) -> Result<Option<String>, String> {
    let account_id = account_id.trim();
    if account_id.is_empty() {
        return Ok(None);
    }
    let account = crate::modules::codex_proxy_runtime::load(account_id).await?;
    Ok(crate::modules::codex_account_proxy::configured_url(&account)?
        .map(|value| value.into_owned()))
}

/// Uses the masked summary of the account response. The resource snapshot holds credentials and never reaches the frontend.
fn oauth_proxy_use(source: &str, value: &str) -> CodexOAuthLoginProxyUse {
    struct Redacted<'a>(&'a str);
    impl Serialize for Redacted<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            crate::modules::codex_account_proxy::serialize_summary(
                &Some(self.0.to_string()),
                serializer,
            )
        }
    }
    let summary = serde_json::to_value(Redacted(value))
        .unwrap_or_else(|_| serde_json::json!({ "protocol": "UNKNOWN" }));
    let input = (!value.starts_with(crate::modules::codex_proxy_catalog_binding::PREFIX))
        .then(|| value.to_string());
    CodexOAuthLoginProxyUse {
        source: source.to_string(),
        summary,
        input,
    }
}

fn oauth_proxy_matches_request(requested: Option<&str>, normalized: &str) -> bool {
    requested.is_some_and(|value| {
        crate::modules::codex_proxy_runtime::normalize_binding(value)
            .is_ok_and(|value| value == normalized)
    })
}

async fn prepare_proxy(login_id: String, input: String) -> Result<PendingOAuthProxy, String> {
    let raw_url = crate::modules::codex_proxy_runtime::normalize_binding(&input)?;
    let parsed = Url::parse(&raw_url).map_err(|_| "PROXY_INVALID_URL")?;
    if matches!(parsed.scheme(), "http" | "socks5")
        && parsed.username().is_empty()
        && parsed.password().is_none()
    {
        return Ok(PendingOAuthProxy {
            login_id,
            raw_url: raw_url.clone(),
            browser_url: raw_url.clone(),
            request_url: raw_url,
            tunnel: None,
        });
    }
    let tunnel = crate::modules::codex_proxy_engine::start_desktop(&raw_url).await?;
    let loopback = tunnel.proxy_url().to_string();
    Ok(PendingOAuthProxy {
        login_id,
        raw_url,
        browser_url: loopback.clone(),
        request_url: loopback,
        tunnel: Some(tunnel),
    })
}

fn ensure_callback_listener_for_state(app_handle: &AppHandle, state: &OAuthState) {
    if state.device_auth_id.is_some() {
        return;
    }
    if state.expires_at <= now_timestamp() {
        clear_oauth_state_if_matches(&state.state, &state.login_id);
        return;
    }

    match TcpListener::bind(("127.0.0.1", state.port)) {
        Ok(listener) => {
            let server = match tiny_http::Server::from_listener(listener, None) {
                Ok(server) => server,
                Err(error) => {
                    logger::log_warn(&format!(
                        "Codex OAuth không mở lại được cổng nhận kết quả: login_id={}, port={}, error={}",
                        state.login_id, state.port, error
                    ));
                    return;
                }
            };
            let expected_state = state.state.clone();
            let expected_login_id = state.login_id.clone();
            let callback_url = state.redirect_uri.clone();
            let app_handle_clone = app_handle.clone();
            let port = state.port;
            tokio::spawn(start_callback_server(
                server,
                port,
                expected_state,
                expected_login_id,
                callback_url,
                app_handle_clone,
            ));
            logger::log_info(&format!(
                "Codex OAuth đã mở lại cổng nhận kết quả: login_id={}, port={}",
                state.login_id, state.port
            ));
        }
        Err(err) if err.kind() == ErrorKind::AddrInUse => {
            logger::log_info(&format!(
                "Cổng nhận kết quả Codex OAuth đang bị dùng, coi như đang lắng nghe: login_id={}, port={}",
                state.login_id, state.port
            ));
        }
        Err(err) => {
            logger::log_warn(&format!(
                "Codex OAuth không mở lại được cổng nhận kết quả: login_id={}, port={}, error={}",
                state.login_id, state.port, err
            ));
        }
    }
}

fn bind_callback_listener() -> Result<(u16, TcpListener), String> {
    let mut last_error: Option<String> = None;

    for port in [OAUTH_CALLBACK_PORT, OAUTH_FALLBACK_CALLBACK_PORT] {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => return Ok((port, listener)),
            Err(error) if error.kind() == ErrorKind::AddrInUse => {
                logger::log_warn(&format!(
                    "Cổng nhận kết quả Codex OAuth đang bị dùng, thử cổng tiếp theo: port={}",
                    port
                ));
            }
            Err(error) => {
                last_error = Some(format!("Không dùng được cổng {}: {}", port, error));
            }
        }
    }

    match last_error {
        Some(error) => Err(error),
        None => Err(format!(
            "{}:{}",
            OAUTH_PORT_IN_USE_CODE, OAUTH_CALLBACK_PORT
        )),
    }
}

fn parse_device_poll_interval(value: Option<&serde_json::Value>) -> u64 {
    value
        .and_then(|item| item.as_u64().or_else(|| item.as_str()?.parse().ok()))
        .filter(|seconds| *seconds > 0)
        .unwrap_or(DEVICE_DEFAULT_POLL_SECONDS)
}

async fn request_device_user_code() -> Result<(String, String, u64), String> {
    let client = reqwest::Client::builder()
        .connect_timeout(TOKEN_REFRESH_TIMEOUT)
        .timeout(TOKEN_REFRESH_TIMEOUT)
        .build()
        .map_err(|error| format!("Không tạo được kết nối đăng nhập Codex bằng mã thiết bị: {}", error))?;
    let response = client
        .post(DEVICE_USER_CODE_ENDPOINT)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&serde_json::json!({ "client_id": CLIENT_ID }))
        .send()
        .await
        .map_err(|error| format!("Không xin được mã thiết bị Codex: {}", error))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("Không đọc được phản hồi mã thiết bị Codex: {}", error))?;
    if !status.is_success() {
        return Err(format!("Xin mã thiết bị Codex thất bại: status={}", status));
    }
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|error| format!("Phản hồi mã thiết bị Codex bị hỏng: {}", error))?;
    let device_auth_id = value
        .get("device_auth_id")
        .and_then(|item| item.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let user_code = value
        .get("user_code")
        .or_else(|| value.get("usercode"))
        .and_then(|item| item.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    if device_auth_id.is_empty() || user_code.is_empty() {
        return Err("Phản hồi mã thiết bị Codex thiếu device_auth_id hoặc user_code".to_string());
    }
    Ok((
        device_auth_id,
        user_code,
        parse_device_poll_interval(value.get("interval")),
    ))
}

async fn poll_device_token(
    login_id: String,
    device_auth_id: String,
    user_code: String,
    poll_interval_seconds: u64,
    app_handle: AppHandle,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(DEVICE_TIMEOUT_SECONDS);
    let client = match reqwest::Client::builder()
        .connect_timeout(TOKEN_REFRESH_TIMEOUT)
        .timeout(TOKEN_REFRESH_TIMEOUT)
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            emit_device_auth_error(
                &app_handle,
                &login_id,
                format!("Không tạo được kết nối HTTP: {}", error),
            );
            return;
        }
    };
    loop {
        let still_active = OAUTH_STATE.lock().unwrap().as_ref().is_some_and(|state| {
            state.login_id == login_id
                && state.device_auth_id.as_deref() == Some(device_auth_id.as_str())
        });
        if !still_active {
            return;
        }
        if tokio::time::Instant::now() >= deadline {
            clear_oauth_state_for_login_id(&login_id);
            let _ = app_handle.emit(
                "codex-oauth-login-timeout",
                CodexOAuthLoginTimeoutEvent {
                    login_id: login_id.clone(),
                    callback_url: DEVICE_VERIFICATION_URL.to_string(),
                    timeout_seconds: DEVICE_TIMEOUT_SECONDS,
                },
            );
            return;
        }
        let response = client
            .post(DEVICE_TOKEN_ENDPOINT)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(&serde_json::json!({
                "device_auth_id": device_auth_id,
                "user_code": user_code,
            }))
            .send()
            .await;
        match response {
            Ok(response) if response.status().is_success() => {
                let body = match response.text().await {
                    Ok(body) => body,
                    Err(error) => {
                        logger::log_warn(&format!("Không đọc được phản hồi token thiết bị Codex: {}", error));
                        continue;
                    }
                };
                let value: serde_json::Value = match serde_json::from_str(&body) {
                    Ok(value) => value,
                    Err(error) => {
                        logger::log_warn(&format!("Phản hồi token thiết bị Codex bị hỏng: {}", error));
                        continue;
                    }
                };
                let code = value
                    .get("authorization_code")
                    .and_then(|item| item.as_str())
                    .unwrap_or_default()
                    .trim();
                let verifier = value
                    .get("code_verifier")
                    .and_then(|item| item.as_str())
                    .unwrap_or_default()
                    .trim();
                let challenge = value
                    .get("code_challenge")
                    .and_then(|item| item.as_str())
                    .unwrap_or_default()
                    .trim();
                if code.is_empty() || verifier.is_empty() || challenge.is_empty() {
                    emit_device_auth_error(
                        &app_handle,
                        &login_id,
                        "Phản hồi token thiết bị Codex thiếu authorization_code/code_verifier/code_challenge"
                            .to_string(),
                    );
                    return;
                }
                let mut guard = OAUTH_STATE.lock().unwrap();
                if let Some(state) = guard.as_mut().filter(|state| {
                    state.login_id == login_id
                        && state.device_auth_id.as_deref() == Some(device_auth_id.as_str())
                }) {
                    state.code = Some(code.to_string());
                    state.code_verifier = verifier.to_string();
                    state.exchange_redirect_uri = Some(DEVICE_EXCHANGE_REDIRECT_URI.to_string());
                    persist_state_to_disk(Some(state));
                    drop(guard);
                    let _ = app_handle.emit(
                        "codex-oauth-login-completed",
                        CodexOAuthLoginCallbackEvent { login_id },
                    );
                }
                return;
            }
            Ok(response) => {
                let status = response.status();
                let started = crate::modules::codex_device_restrictions::now();
                let body = crate::modules::codex_device_restrictions::bounded_error_body(response).await.unwrap_or_default();
                if crate::modules::codex_device_restrictions::explicit_message(&body) {
                    crate::modules::codex_device_restrictions::observe(format!("login:{login_id}"),
                        crate::modules::codex_device_restrictions::OAUTH, "device_authorization", None, started, true).await;
                    emit_device_auth_error(&app_handle, &login_id, crate::modules::codex_device_restrictions::paused_message());
                    return;
                }
                if status != reqwest::StatusCode::FORBIDDEN && status != reqwest::StatusCode::NOT_FOUND {
                    emit_device_auth_error(&app_handle, &login_id, format!("Chờ đăng nhập Codex bằng mã thiết bị thất bại: status={}", status));
                    return;
                }
            }
            Err(error) => logger::log_warn(&format!("Không gửi được yêu cầu chờ đăng nhập Codex bằng mã thiết bị: {}", error)),
        }
        tokio::time::sleep(Duration::from_secs(poll_interval_seconds.max(1))).await;
    }
}

fn emit_device_auth_error(app_handle: &AppHandle, login_id: &str, error: String) {
    logger::log_warn(&format!(
        "Đăng nhập Codex bằng mã thiết bị thất bại: login_id={}, error={}",
        login_id, error
    ));
    clear_oauth_state_for_login_id(login_id);
    let _ = app_handle.emit(
        "codex-device-auth-error",
        CodexDeviceAuthErrorEvent {
            login_id: login_id.to_string(),
            error,
        },
    );
}

pub async fn start_device_auth(
    app_handle: AppHandle,
) -> Result<CodexDeviceAuthStartResponse, String> {
    let _start_guard = OAUTH_START_GATE
        .try_lock()
        .map_err(|_| "CODEX_OAUTH_START_BUSY")?;
    hydrate_oauth_state_if_missing();
    if OAUTH_STATE.lock().unwrap().is_some() {
        return Err("Đang có một lượt đăng nhập Codex OAuth, hãy huỷ lượt đó trước".to_string());
    }
    let (device_auth_id, user_code, poll_interval_seconds) = request_device_user_code().await?;
    let login_id = generate_base64url_token();
    let state = OAuthState {
        login_id: login_id.clone(),
        auth_url: DEVICE_VERIFICATION_URL.to_string(),
        redirect_uri: DEVICE_EXCHANGE_REDIRECT_URI.to_string(),
        code_verifier: String::new(),
        state: generate_base64url_token(),
        port: 0,
        expires_at: now_timestamp() + DEVICE_TIMEOUT_SECONDS as i64,
        code: None,
        device_auth_id: Some(device_auth_id.clone()),
        device_user_code: Some(user_code.clone()),
        device_poll_interval_seconds: Some(poll_interval_seconds),
        exchange_redirect_uri: Some(DEVICE_EXCHANGE_REDIRECT_URI.to_string()),
        proxy_required: false,
    };
    set_oauth_state(Some(state));
    tokio::spawn(poll_device_token(
        login_id.clone(),
        device_auth_id,
        user_code.clone(),
        poll_interval_seconds,
        app_handle,
    ));
    Ok(CodexDeviceAuthStartResponse {
        login_id,
        user_code,
        verification_url: DEVICE_VERIFICATION_URL.to_string(),
        poll_interval_seconds,
    })
}

fn notify_cancel(port: u16) {
    if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
        let _ = stream
            .write_all(b"GET /cancel HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        let _ = stream.flush();
    }
}

fn decode_query_component(value: &str) -> String {
    urlencoding::decode(value)
        .map(|v| v.into_owned())
        .unwrap_or_else(|_| value.to_string())
}

fn parse_query_params(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let mut parts = pair.splitn(2, '=');
            let key = parts.next()?.trim();
            if key.is_empty() {
                return None;
            }
            let raw_value = parts.next().unwrap_or("");
            Some((key.to_string(), decode_query_component(raw_value)))
        })
        .collect()
}

fn parse_callback_url(callback_url: &str, port: u16) -> Result<Url, String> {
    let trimmed = callback_url.trim();
    if trimmed.is_empty() {
        return Err("Liên kết trả về không được để trống".to_string());
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Url::parse(trimmed).map_err(|e| format!("Liên kết trả về sai định dạng: {}", e));
    }

    if trimmed.starts_with('/') {
        return Url::parse(format!("http://localhost:{}{}", port, trimmed).as_str())
            .map_err(|e| format!("Liên kết trả về sai định dạng: {}", e));
    }

    Url::parse(
        format!(
            "http://localhost:{}/auth/callback?{}",
            port,
            trimmed.trim_start_matches('?')
        )
        .as_str(),
    )
    .map_err(|e| format!("Liên kết trả về sai định dạng: {}", e))
}

fn build_auth_url(redirect_uri: &str, code_challenge: &str, state: &str) -> String {
    let mut url = Url::parse(AUTH_ENDPOINT).expect("valid Codex OAuth authorize endpoint");
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("response_type", "code");
        query.append_pair("client_id", CLIENT_ID);
        query.append_pair("redirect_uri", redirect_uri);
        query.append_pair("scope", SCOPES);
        query.append_pair("code_challenge", code_challenge);
        query.append_pair("code_challenge_method", "S256");
        query.append_pair("id_token_add_organizations", "true");
        query.append_pair("codex_cli_simplified_flow", "true");
        query.append_pair("codex_streamlined_login", "true");
        query.append_pair("state", state);
        query.append_pair("originator", ORIGINATOR);
        query.append_pair("codex_app_version", &official_client_version());
        let stable_id = official_client_stable_id();
        query.append_pair("source_surface_stable_id", &stable_id);
        query.append_pair("codex_origin_stable_id", &stable_id);
    }
    hosted_auth_url(&url.to_string())
}

/// Shown as the placeholder in Settings too; keep src/utils/codexOAuthClientVersion.ts equal.
const DEFAULT_CLIENT_VERSION: &str = "26.820.60940";

fn normalize_client_version(value: &str) -> Option<String> {
    let value = value.trim();
    let valid = !value.is_empty()
        && value.len() <= 64
        && value.is_ascii()
        && !value.chars().any(|character| character.is_ascii_whitespace());
    valid.then(|| value.to_string())
}

/// A locally configured client version takes precedence over the bundled default.
pub(crate) fn official_client_version() -> String {
    let configured = crate::modules::config::get_user_config().codex_oauth_app_version;
    normalize_client_version(&configured).unwrap_or_else(|| DEFAULT_CLIENT_VERSION.to_string())
}

/// One saved value serves both stable ids, which the official sign-in uses to recognise the client.
fn official_client_stable_id() -> String {
    if let Ok(mut cached) = OFFICIAL_CLIENT_STABLE_ID.lock() {
        if let Some(value) = cached.as_ref() {
            return value.clone();
        }

        let path = crate::modules::account::get_data_dir()
            .ok()
            .map(|dir| dir.join(OFFICIAL_CLIENT_IDENTITY_FILE));
        if let Some(path) = path.as_ref() {
            if let Ok(value) = fs::read_to_string(path) {
                let value = value.trim();
                if !value.is_empty() {
                    let value = value.to_string();
                    *cached = Some(value.clone());
                    return value;
                }
            }
        }

        let value = Uuid::new_v4().to_string();
        if let Some(path) = path {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, &value);
        }
        *cached = Some(value.clone());
        value
    } else {
        Uuid::new_v4().to_string()
    }
}

/// Wraps the authorization URL in the hosted login URL of the official desktop app.
fn hosted_auth_url(auth_url: &str) -> String {
    format!(
        "{}?authorize_url={}&codex_streamlined_login=true&no_universal_links=1",
        OFFICIAL_HOSTED_AUTH_ENDPOINT,
        urlencoding::encode(auth_url)
    )
}

fn authorize_url_matches_pending(url: &Url, pending: &OAuthState) -> bool {
    Url::parse(&pending.auth_url).is_ok_and(|expected| expected == *url)
}

fn is_callback_navigation(url: &Url, callback_port: u16) -> bool {
    url.scheme() == "http"
        && url.host_str() == Some("localhost")
        && url.port() == Some(callback_port)
        && url.path() == "/auth/callback"
}

pub fn open_incognito_oauth_window(app: &AppHandle, auth_url: &str) -> Result<(), String> {
    hydrate_oauth_state_if_missing();
    let parsed = Url::parse(auth_url.trim())
        .map_err(|error| format!("Địa chỉ đăng nhập Codex OAuth không hợp lệ: {}", error))?;
    let pending = OAUTH_STATE
        .lock()
        .map_err(|_| "Không lấy được khoá trạng thái Codex OAuth".to_string())?
        .as_ref()
        .cloned()
        .ok_or_else(|| "Lượt đăng nhập Codex OAuth không tồn tại hoặc đã kết thúc".to_string())?;
    if pending.expires_at <= now_timestamp() {
        return Err("Đăng nhập Codex OAuth quá thời gian chờ, hãy bắt đầu lại".to_string());
    }
    if !authorize_url_matches_pending(&parsed, &pending) {
        return Err("Địa chỉ đăng nhập Codex OAuth không khớp lượt đăng nhập hiện tại".to_string());
    }

    let browser_proxy = if pending.proxy_required {
        let (_, browser_url, _) = active_proxy(&pending.login_id)?;
        Some(Url::parse(&browser_url).map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?)
    } else {
        None
    };
    let callback = Url::parse(&format!("http://localhost:{}/auth/callback", pending.port))
        .map_err(|_| "Codex OAuth callback is invalid")?;
    build_incognito_oauth_window(
        app,
        OAUTH_WINDOW_LABEL,
        "Codex OAuth",
        parsed,
        callback,
        browser_proxy,
        &pending.login_id,
    )
}

/// Shared ephemeral WebView for independent OAuth registrations. The caller
/// must supply its own session-owned URL and exact loopback callback.
/// This uses the native WebView, not a shell/browser subprocess on Windows.
pub(crate) fn build_incognito_oauth_window(
    app: &AppHandle,
    label: &str,
    title: &str,
    authorize: Url,
    callback: Url,
    browser_proxy: Option<Url>,
    login_id: &str,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(label) {
        window.destroy().map_err(|_| "OAuth window reset failed")?;
    }
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(authorize));
    if let Some(proxy) = browser_proxy {
        {
            // WebView2 can reuse a browser process for the same data folder,
            // which would ignore new proxy flags or affect the main window.
            let isolated = app
                .path()
                .app_cache_dir()
                .map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?
                .join("oauth-proxy-webview")
                .join(login_id);
            builder = builder.data_directory(isolated);
        }
        builder = builder.proxy_url(proxy).on_new_window(|_, _| {
            // A separate popup may not inherit this WebView's proxy. Keep the
            // opted-in flow fail closed instead of opening an uncontrolled tab.
            tauri::webview::NewWindowResponse::Deny
        });
    }
    builder
        .title(title)
        .inner_size(920.0, 720.0)
        .min_inner_size(640.0, 560.0)
        .center()
        .incognito(true)
        .on_navigation(move |url| {
            if url.origin() == callback.origin()
                && url.path() == callback.path()
                && url.username().is_empty()
                && url.password().is_none()
                && url.fragment().is_none()
            {
                logger::log_info("Cửa sổ riêng tư Codex OAuth đang mở địa chỉ nhận kết quả trên máy");
                return true;
            }
            let allowed = matches!(url.scheme(), "https" | "about");
            if !allowed {
                logger::log_warn(&format!(
                    "Cửa sổ riêng tư Codex OAuth đã chặn trang không phải HTTPS: scheme={}",
                    url.scheme()
                ));
            }
            allowed
        })
        .build()
        .map_err(|error| format!("Không mở được cửa sổ riêng tư Codex OAuth: {}", error))?;

    Ok(())
}

pub fn close_oauth_window(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(OAUTH_WINDOW_LABEL) {
        window
            .destroy()
            .map_err(|error| format!("Không đóng được cửa sổ riêng tư Codex OAuth: {}", error))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrivateBrowserKind {
    Edge,
    Chrome,
    Brave,
    Vivaldi,
    Opera,
    Firefox,
}

impl PrivateBrowserKind {
    fn from_system_identifier(identifier: &str) -> Option<Self> {
        let value = identifier.to_ascii_lowercase();
        if value.contains("edge") || value.contains("microsoft-edge") || value.contains("msedge") {
            Some(Self::Edge)
        } else if value.contains("brave") {
            Some(Self::Brave)
        } else if value.contains("vivaldi") {
            Some(Self::Vivaldi)
        } else if value.contains("opera") {
            Some(Self::Opera)
        } else if value.contains("firefox") {
            Some(Self::Firefox)
        } else if value.contains("chrome") || value.contains("chromium") {
            Some(Self::Chrome)
        } else {
            None
        }
    }

    fn launch_args<'a>(self, auth_url: &'a str) -> Vec<&'a str> {
        match self {
            Self::Edge => vec!["--inprivate", "--new-window", auth_url],
            Self::Chrome | Self::Brave | Self::Vivaldi => {
                vec!["--incognito", "--new-window", auth_url]
            }
            Self::Opera => vec!["--private", "--new-window", auth_url],
            Self::Firefox => vec!["-private-window", auth_url],
        }
    }
}

fn parse_windows_command_executable(command_line: &str) -> Option<std::path::PathBuf> {
    let trimmed = command_line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let exe = rest[..end].trim();
        return (!exe.is_empty()).then(|| std::path::PathBuf::from(exe));
    }
    let bytes = trimmed.as_bytes();
    for i in 0..=bytes.len().saturating_sub(4) {
        if trimmed.is_char_boundary(i)
            && trimmed.is_char_boundary(i + 4)
            && trimmed[i..i + 4].eq_ignore_ascii_case(".exe")
        {
            let after = &trimmed[i + 4..];
            if after.is_empty() || after.starts_with(char::is_whitespace) {
                return Some(std::path::PathBuf::from(&trimmed[..i + 4]));
            }
        }
    }
    trimmed
        .split_whitespace()
        .next()
        .map(std::path::PathBuf::from)
}

const PRIVATE_BROWSER_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

fn windows_default_browser_prog_id() -> Option<String> {
    let mut command = std::process::Command::new("reg.exe");
    command.args([
        "query",
        r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
        "/v",
        "ProgId",
    ]);
    let output = super::process_timeout::output_with_timeout(&mut command, PRIVATE_BROWSER_PROBE_TIMEOUT)
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.lines().find_map(|line| {
        if !line.to_ascii_lowercase().contains("progid") {
            return None;
        }
        let (_, value) = line.split_once("REG_SZ")?;
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    })
}

fn expand_windows_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Some(val) = std::env::var_os(var_name) {
                    out.push_str(&val.to_string_lossy());
                    rest = &after_start[end + 1..];
                    continue;
                }
            }
            out.push('%');
            out.push_str(var_name);
            out.push('%');
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            out.push_str(after_start);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn windows_prog_id_executable(prog_id: &str) -> Option<std::path::PathBuf> {
    let trimmed_id = prog_id.trim();
    if trimmed_id.is_empty() {
        return None;
    }
    let key = format!(r"HKCR\{trimmed_id}\shell\open\command");
    let mut command = std::process::Command::new("reg.exe");
    command.args(["query", &key, "/ve"]);
    let output = super::process_timeout::output_with_timeout(&mut command, PRIVATE_BROWSER_PROBE_TIMEOUT)
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let command_line = stdout.lines().find_map(|line| {
        let value = line
            .split_once("REG_EXPAND_SZ")
            .map(|(_, v)| v)
            .or_else(|| line.split_once("REG_SZ").map(|(_, v)| v))?;
        let trimmed = value.trim();
        (!trimmed.is_empty()).then_some(trimmed)
    })?;
    let expanded = expand_windows_env_vars(command_line);
    parse_windows_command_executable(&expanded).filter(|path| path.is_file())
}

fn open_windows_private_browser(
    auth_url: &str,
) -> Result<(std::path::PathBuf, PrivateBrowserKind), String> {
    use std::os::windows::process::CommandExt;
    let default_prog_id = windows_default_browser_prog_id();
    let default_kind = default_prog_id
        .as_deref()
        .and_then(PrivateBrowserKind::from_system_identifier);

    let default_resolved = default_prog_id.as_deref().and_then(|prog_id| {
        let path = windows_prog_id_executable(prog_id)?;
        let kind = default_kind.or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(PrivateBrowserKind::from_system_identifier)
        })?;
        Some((path, kind))
    });

    let selected = if let Some(found) = default_resolved {
        Some(found)
    } else {
        let mut candidates = Vec::new();
        for (variable, relative_path, kind) in [
            (
                "ProgramFiles(x86)",
                "Microsoft/Edge/Application/msedge.exe",
                PrivateBrowserKind::Edge,
            ),
            (
                "ProgramFiles",
                "Microsoft/Edge/Application/msedge.exe",
                PrivateBrowserKind::Edge,
            ),
            (
                "LOCALAPPDATA",
                "Microsoft/Edge/Application/msedge.exe",
                PrivateBrowserKind::Edge,
            ),
            (
                "ProgramFiles",
                "Google/Chrome/Application/chrome.exe",
                PrivateBrowserKind::Chrome,
            ),
            (
                "ProgramFiles(x86)",
                "Google/Chrome/Application/chrome.exe",
                PrivateBrowserKind::Chrome,
            ),
            (
                "LOCALAPPDATA",
                "Google/Chrome/Application/chrome.exe",
                PrivateBrowserKind::Chrome,
            ),
            (
                "ProgramFiles",
                "BraveSoftware/Brave-Browser/Application/brave.exe",
                PrivateBrowserKind::Brave,
            ),
            (
                "ProgramFiles(x86)",
                "BraveSoftware/Brave-Browser/Application/brave.exe",
                PrivateBrowserKind::Brave,
            ),
            (
                "LOCALAPPDATA",
                "BraveSoftware/Brave-Browser/Application/brave.exe",
                PrivateBrowserKind::Brave,
            ),
            (
                "ProgramFiles",
                "Mozilla Firefox/firefox.exe",
                PrivateBrowserKind::Firefox,
            ),
            (
                "ProgramFiles(x86)",
                "Mozilla Firefox/firefox.exe",
                PrivateBrowserKind::Firefox,
            ),
            (
                "LOCALAPPDATA",
                "Mozilla Firefox/firefox.exe",
                PrivateBrowserKind::Firefox,
            ),
            (
                "ProgramFiles",
                "Vivaldi/Application/vivaldi.exe",
                PrivateBrowserKind::Vivaldi,
            ),
            (
                "ProgramFiles(x86)",
                "Vivaldi/Application/vivaldi.exe",
                PrivateBrowserKind::Vivaldi,
            ),
            (
                "LOCALAPPDATA",
                "Vivaldi/Application/vivaldi.exe",
                PrivateBrowserKind::Vivaldi,
            ),
            (
                "ProgramFiles",
                "Programs/Opera/opera.exe",
                PrivateBrowserKind::Opera,
            ),
            (
                "ProgramFiles(x86)",
                "Programs/Opera/opera.exe",
                PrivateBrowserKind::Opera,
            ),
            (
                "LOCALAPPDATA",
                "Programs/Opera/opera.exe",
                PrivateBrowserKind::Opera,
            ),
            (
                "ProgramFiles",
                "Programs/Opera GX/opera.exe",
                PrivateBrowserKind::Opera,
            ),
            (
                "ProgramFiles(x86)",
                "Programs/Opera GX/opera.exe",
                PrivateBrowserKind::Opera,
            ),
            (
                "LOCALAPPDATA",
                "Programs/Opera GX/opera.exe",
                PrivateBrowserKind::Opera,
            ),
        ] {
            if let Some(root) = std::env::var_os(variable) {
                candidates.push((std::path::PathBuf::from(root).join(relative_path), kind));
            }
        }

        default_kind
            .and_then(|kind| {
                candidates
                    .iter()
                    .find(|(path, candidate_kind)| *candidate_kind == kind && path.is_file())
                    .cloned()
            })
            .or_else(|| candidates.into_iter().find(|(path, _)| path.is_file()))
    };

    let (browser, kind) = selected.ok_or_else(|| "CODEX_PRIVATE_BROWSER_UNAVAILABLE".to_string())?;

    std::process::Command::new(&browser)
        .creation_flags(0x08000000)
        .args(kind.launch_args(auth_url))
        .spawn()
        .map_err(private_browser_launch_error)?;
    Ok((browser, kind))
}

fn private_browser_launch_error(error: impl std::fmt::Display) -> String {
    logger::log_warn(&format!("Codex private browser launch failed: {error}"));
    "CODEX_PRIVATE_BROWSER_LAUNCH_FAILED".to_string()
}

pub fn open_incognito_oauth_browser(auth_url: &str) -> Result<(), String> {
    hydrate_oauth_state_if_missing();
    const INVALID_SESSION: &str = "CODEX_PRIVATE_BROWSER_SESSION_INVALID";
    let parsed = Url::parse(auth_url.trim()).map_err(|_| INVALID_SESSION.to_string())?;
    let pending = OAUTH_STATE
        .lock()
        .map_err(private_browser_launch_error)?
        .as_ref()
        .cloned()
        .ok_or_else(|| INVALID_SESSION.to_string())?;
    if pending.expires_at <= now_timestamp() || !authorize_url_matches_pending(&parsed, &pending) {
        return Err(INVALID_SESSION.to_string());
    }
    if pending.proxy_required {
        return Err("PROXY_OAUTH_BROWSER_UNSUPPORTED".to_string());
    }

    let kind = {
        let (_browser, kind) = open_windows_private_browser(parsed.as_str())?;
        kind
    };

    logger::log_info(&format!(
        "Đã mở trình duyệt riêng tư của hệ thống cho Codex OAuth: kind={:?}, login_id={}, port={}",
        kind, pending.login_id, pending.port
    ));
    Ok(())
}

fn to_start_response(
    state: &OAuthState,
    proxy: Option<CodexOAuthLoginProxyUse>,
) -> CodexOAuthLoginStartResponse {
    CodexOAuthLoginStartResponse {
        login_id: state.login_id.clone(),
        auth_url: state.auth_url.clone(),
        proxy,
    }
}

fn clear_oauth_state_if_matches(expected_state: &str, expected_login_id: &str) {
    let should_clear = {
        let oauth_state = OAUTH_STATE.lock().unwrap();
        oauth_state
            .as_ref()
            .is_some_and(|s| s.state == expected_state && s.login_id == expected_login_id)
    };
    if should_clear {
        set_oauth_state(None);
    }
}

fn clear_oauth_state_for_login_id(expected_login_id: &str) {
    let should_clear = OAUTH_STATE
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|state| state.login_id == expected_login_id);
    if should_clear {
        set_oauth_state(None);
    }
}

pub async fn start_oauth_login(
    app_handle: AppHandle,
    proxy_url: Option<String>,
    reauth_account_id: Option<String>,
) -> Result<CodexOAuthLoginStartResponse, String> {
    let _start_guard = OAUTH_START_GATE
        .try_lock()
        .map_err(|_| "CODEX_OAUTH_START_BUSY")?;
    // Signing in again without an address uses the account's effective proxy. A first sign-in has no account id and thus no
    // proxy. A failed lookup is an error, never a silent direct connection.
    let (requested_proxy, proxy_source) = match proxy_url.filter(|value| !value.trim().is_empty()) {
        Some(value) => (Some(value), Some("explicit")),
        None => {
            let account_id = reauth_account_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            match account_id {
                Some(account_id) => match resolve_reauth_egress_proxy(account_id).await? {
                    Some(value) => (Some(value), Some("account")),
                    None => (None, None),
                },
                None => (None, None),
            }
        }
    };
    let proxy_use = requested_proxy
        .as_deref()
        .map(|value| oauth_proxy_use(proxy_source.unwrap_or("explicit"), value));
    hydrate_oauth_state_if_missing();
    {
        let oauth_state = OAUTH_STATE.lock().unwrap();
        if let Some(state) = oauth_state.as_ref() {
            if state.expires_at <= now_timestamp() {
                let expected_state = state.state.clone();
                let expected_login_id = state.login_id.clone();
                drop(oauth_state);
                clear_oauth_state_if_matches(&expected_state, &expected_login_id);
            } else if state.proxy_required && active_proxy(&state.login_id).is_err() {
                // A restored session has no in-memory proxy lease. Discard it
                // before any browser or token request can use a direct route.
                let expected_state = state.state.clone();
                let expected_login_id = state.login_id.clone();
                drop(oauth_state);
                clear_oauth_state_if_matches(&expected_state, &expected_login_id);
            } else {
                if state.proxy_required != requested_proxy.is_some()
                    || (state.proxy_required
                        && active_proxy(&state.login_id).map_or(true, |(raw, _, _)| {
                            !oauth_proxy_matches_request(requested_proxy.as_deref(), &raw)
                        }))
                {
                    return Err("PROXY_OAUTH_SESSION_ACTIVE".into());
                }
                ensure_callback_listener_for_state(&app_handle, state);
                logger::log_info(&format!(
                    "Codex OAuth dùng lại lượt đăng nhập đang chờ: login_id={}, port={}, redirect_uri={}",
                    state.login_id, state.port, state.redirect_uri
                ));
                return Ok(to_start_response(state, proxy_use));
            }
        }
    }

    let (port, listener) = bind_callback_listener()?;
    let code_verifier = generate_base64url_token();
    let code_challenge = generate_code_challenge(&code_verifier);
    let state_token = generate_base64url_token();
    let login_id = generate_base64url_token();
    let prepared_proxy = if let Some(input) = requested_proxy {
        Some(prepare_proxy(login_id.clone(), input).await?)
    } else {
        None
    };
    if OAUTH_STATE
        .lock()
        .map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?
        .is_some()
    {
        return Err("PROXY_OAUTH_SESSION_ACTIVE".into());
    }
    let server = tiny_http::Server::from_listener(listener, None)
        .map_err(|error| format!("Không khởi động được máy chủ: {error}"))?;
    let redirect_uri = format!("http://localhost:{}/auth/callback", port);
    let auth_url = build_auth_url(&redirect_uri, &code_challenge, &state_token);

    let oauth_state = OAuthState {
        login_id: login_id.clone(),
        auth_url: auth_url.clone(),
        redirect_uri: redirect_uri.clone(),
        code_verifier: code_verifier.clone(),
        state: state_token.clone(),
        port,
        expires_at: now_timestamp() + OAUTH_TIMEOUT_SECONDS,
        code: None,
        device_auth_id: None,
        device_user_code: None,
        device_poll_interval_seconds: None,
        exchange_redirect_uri: None,
        proxy_required: prepared_proxy.is_some(),
    };

    *OAUTH_PROXY.lock().map_err(|_| "PROXY_OAUTH_UNAVAILABLE")? = prepared_proxy;
    set_oauth_state(Some(oauth_state));

    tokio::spawn(start_callback_server(
        server,
        port,
        state_token,
        login_id.clone(),
        redirect_uri.clone(),
        app_handle,
    ));

    logger::log_info(&format!(
        "Đã tạo lượt đăng nhập Codex OAuth: login_id={}, port={}, redirect_uri={}",
        login_id, port, redirect_uri
    ));

    Ok(CodexOAuthLoginStartResponse {
        login_id,
        auth_url,
        proxy: proxy_use,
    })
}

async fn start_callback_server(
    server: tiny_http::Server,
    port: u16,
    expected_state: String,
    expected_login_id: String,
    callback_url: String,
    app_handle: AppHandle,
) {
    use tiny_http::Response;
    let timeout = std::time::Duration::from_secs(OAUTH_TIMEOUT_SECONDS as u64);

    logger::log_info(&format!(
        "Đã mở cổng nhận kết quả Codex OAuth: login_id={}, port={}, timeout_seconds={}",
        expected_login_id,
        port,
        timeout.as_secs()
    ));

    let start = std::time::Instant::now();
    let mut clear_state_on_exit = false;

    loop {
        let should_stop = {
            let oauth_state = OAUTH_STATE.lock().unwrap();
            match oauth_state.as_ref() {
                Some(state) => state.state != expected_state || state.login_id != expected_login_id,
                None => true,
            }
        };

        if should_stop {
            logger::log_info(&format!(
                "Codex OAuth đã huỷ hoặc trạng thái đã đổi, ngừng chờ kết quả: login_id={}",
                expected_login_id
            ));
            break;
        }

        if start.elapsed() > timeout {
            logger::log_error(&format!(
                "Chờ kết quả Codex OAuth quá thời gian: login_id={}, callback_url={}, elapsed={}s",
                expected_login_id,
                callback_url,
                start.elapsed().as_secs()
            ));
            clear_state_on_exit = true;
            break;
        }

        if let Ok(Some(request)) = server.try_recv() {
            let url = request.url().to_string();

            if url.starts_with("/auth/callback") {
                let has_query = url.contains('?');
                logger::log_info(&format!(
                    "Codex OAuth nhận được kết quả: login_id={}, path=/auth/callback, has_query={}",
                    expected_login_id, has_query
                ));
                let query = url.split('?').nth(1).unwrap_or("");
                let params = parse_query_params(query);
                let code = params.get("code").cloned().unwrap_or_default();
                let state = params.get("state").cloned().unwrap_or_default();
                logger::log_info(&format!(
                    "Codex OAuth kiểm tra tham số kết quả: login_id={}, has_code={}, has_state={}",
                    expected_login_id,
                    !code.is_empty(),
                    !state.is_empty()
                ));

                if state != expected_state {
                    logger::log_warn(&format!(
                        "Mã state của Codex OAuth không khớp: login_id={}, expected_state={}, actual_state={}",
                        expected_login_id, expected_state, state
                    ));
                    let response = Response::from_string("State mismatch").with_status_code(400);
                    let _ = request.respond(response);
                    continue;
                }

                if params.get("error_description").is_some_and(|text|
                    crate::modules::codex_device_restrictions::explicit_message(text)) {
                    crate::modules::codex_device_restrictions::observe(format!("login:{expected_login_id}"),
                        crate::modules::codex_device_restrictions::OAUTH, "oauth_callback", None,
                        crate::modules::codex_device_restrictions::now(), true).await;
                    emit_device_auth_error(&app_handle, &expected_login_id, crate::modules::codex_device_restrictions::paused_message());
                    let _ = request.respond(Response::from_string(crate::modules::codex_device_restrictions::paused_message()).with_status_code(403));
                    break;
                }

                if code.is_empty() {
                    let mut param_keys = params.keys().cloned().collect::<Vec<_>>();
                    param_keys.sort();
                    logger::log_warn(&format!(
                        "Kết quả Codex OAuth thiếu code: login_id={}, param_keys={:?}",
                        expected_login_id, param_keys
                    ));
                    let response = Response::from_string("Missing code").with_status_code(400);
                    let _ = request.respond(response);
                    continue;
                }

                let html = r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>Đăng nhập xong</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, sans-serif; display: flex; justify-content: center; align-items: center; height: 100vh; margin: 0; background: linear-gradient(135deg, #667eea 0%, #764ba2 100%); }
        .container { text-align: center; color: white; }
        h1 { font-size: 2.5rem; margin-bottom: 1rem; }
        p { font-size: 1.2rem; opacity: 0.9; }
    </style>
</head>
<body>
    <div class="container">
        <h1>✅ Đăng nhập xong</h1>
        <p>Bạn có thể đóng cửa sổ này và quay lại ứng dụng</p>
    </div>
</body>
</html>"#;

                let response = Response::from_string(html).with_header(
                    tiny_http::Header::from_bytes(
                        &b"Content-Type"[..],
                        &b"text/html; charset=utf-8"[..],
                    )
                    .unwrap(),
                );
                let _ = request.respond(response);

                let login_id = {
                    let mut oauth_state = OAUTH_STATE.lock().unwrap();
                    if let Some(state_data) = oauth_state.as_mut() {
                        if state_data.state == expected_state
                            && state_data.login_id == expected_login_id
                        {
                            state_data.code = Some(code.clone());
                            persist_state_to_disk(Some(state_data));
                            Some(state_data.login_id.clone())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };

                if let Some(login_id) = login_id {
                    let _ = app_handle.emit(
                        "codex-oauth-login-completed",
                        CodexOAuthLoginCallbackEvent { login_id },
                    );
                    logger::log_info(&format!(
                        "Kết quả Codex OAuth hợp lệ, đã báo cho giao diện: login_id={}",
                        expected_login_id
                    ));
                    if let Err(error) = close_oauth_window(&app_handle) {
                        logger::log_warn(&error);
                    }
                }

                break;
            } else if url.starts_with("/cancel") {
                let response = Response::from_string("Login cancelled").with_status_code(200);
                let _ = request.respond(response);
                clear_oauth_state_if_matches(&expected_state, &expected_login_id);
                logger::log_info(&format!(
                    "Codex OAuth nhận được yêu cầu huỷ trên máy: login_id={}",
                    expected_login_id
                ));
                break;
            } else {
                let response = Response::from_string("Not Found").with_status_code(404);
                let _ = request.respond(response);
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    }

    if clear_state_on_exit {
        clear_oauth_state_if_matches(&expected_state, &expected_login_id);
        logger::log_info(&format!(
            "Codex OAuth đã dọn trạng thái sau khi quá thời gian chờ: login_id={}",
            expected_login_id
        ));
        let _ = app_handle.emit(
            "codex-oauth-login-timeout",
            CodexOAuthLoginTimeoutEvent {
                login_id: expected_login_id.clone(),
                callback_url: callback_url.clone(),
                timeout_seconds: timeout.as_secs(),
            },
        );
        logger::log_info(&format!(
            "Codex OAuth đã báo quá thời gian chờ cho giao diện: login_id={}, callback_url={}, timeout_seconds={}",
            expected_login_id,
            callback_url,
            timeout.as_secs()
        ));
        if let Err(error) = close_oauth_window(&app_handle) {
            logger::log_warn(&error);
        }
    }
}

async fn exchange_code_for_token_internal(
    login_id: &str,
    code: &str,
    code_verifier: &str,
    port: u16,
    exchange_redirect_uri: Option<&str>,
    proxy_url: Option<&str>,
) -> Result<CodexTokens, String> {
    let observation_started = crate::modules::codex_device_restrictions::now();
    let redirect_uri = resolve_exchange_redirect_uri(port, exchange_redirect_uri);
    let mut builder = reqwest::Client::builder()
        .connect_timeout(TOKEN_REFRESH_TIMEOUT)
        .timeout(TOKEN_REFRESH_TIMEOUT);
    if let Some(proxy_url) = proxy_url {
        let proxy = reqwest::Proxy::all(proxy_url).map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?;
        builder = builder.no_proxy().proxy(proxy);
    }
    let client = builder.build().map_err(|_| "PROXY_OAUTH_UNAVAILABLE")?;

    let params = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &redirect_uri),
        ("client_id", CLIENT_ID),
        ("code_verifier", code_verifier),
    ];

    logger::log_info("Codex OAuth bắt đầu đổi token");

    // The official authorization-code exchange uses the raw auth client without the runtime originator headers.
    let response = client
        .post(TOKEN_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|e| {
            if proxy_url.is_some() {
                "PROXY_OAUTH_REQUEST_FAILED".to_string()
            } else {
                format!("Gửi yêu cầu token thất bại: {}", e)
            }
        })?;

    let status = response.status();
    let body = response.text().await.map_err(|e| {
        if proxy_url.is_some() {
            "PROXY_OAUTH_REQUEST_FAILED".to_string()
        } else {
            format!("Không đọc được phản hồi: {}", e)
        }
    })?;

    if !status.is_success() {
        if crate::modules::codex_device_restrictions::explicit_message(&body) {
            crate::modules::codex_device_restrictions::observe(format!("login:{login_id}"),
                crate::modules::codex_device_restrictions::OAUTH, "oauth_exchange", None, observation_started, true).await;
            return Err(crate::modules::codex_device_restrictions::paused_message());
        }
        let response_summary = serde_json::from_str::<serde_json::Value>(&body)
            .map(|value| crate::modules::codex_auth_diagnostic::oauth_response_summary(&value))
            .unwrap_or_else(|_| serde_json::json!({"body_type":"non_json"}));
        crate::modules::codex_auth_diagnostic::log_event(
            "oauth_token_exchange_failed",
            serde_json::json!({
                "status": status.as_u16(),
                "body_length": body.len(),
                "response": response_summary,
            }),
        );
        logger::log_error(&format!(
            "Không đổi được token: status={}, body_len={}",
            status,
            body.len()
        ));
        return Err(format!(
            "Không đổi được token: status={}, body_len={}",
            status,
            body.len()
        ));
    }

    logger::log_info("Codex OAuth đã đổi được token");

    let token_response: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Phản hồi token bị hỏng: {}", e))?;

    crate::modules::codex_auth_diagnostic::log_event(
        "oauth_token_exchange_response",
        serde_json::json!({
            "status": status.as_u16(),
            "body_length": body.len(),
            "response": crate::modules::codex_auth_diagnostic::oauth_response_summary(&token_response),
        }),
    );

    let id_token = token_response
        .get("id_token")
        .and_then(|v| v.as_str())
        .ok_or("Phản hồi thiếu id_token")?
        .to_string();

    let access_token = token_response
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or("Phản hồi thiếu access_token")?
        .to_string();

    let refresh_token = token_response
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    if !access_token.trim().is_empty() && !id_token.trim().is_empty() {
        crate::modules::codex_device_restrictions::observe(format!("login:{login_id}"),
            crate::modules::codex_device_restrictions::OAUTH, "oauth_exchange", None, observation_started, false).await;
    }
    Ok(CodexTokens {
        id_token,
        access_token,
        refresh_token,
    })
}

fn resolve_exchange_redirect_uri(port: u16, exchange_redirect_uri: Option<&str>) -> String {
    exchange_redirect_uri
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("http://localhost:{}/auth/callback", port))
}

const OAUTH_SESSION_MISSING: &str =
    "CODEX_OAUTH_RESTART_REQUIRED: trạng thái OAuth không tồn tại, hãy đăng nhập lại từ đầu";

pub async fn complete_oauth_login(login_id: &str) -> Result<CodexOAuthCompletion, String> {
    hydrate_oauth_state_if_missing();
    let attempt_id = COMPLETE_ATTEMPT_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let started_at_ms = chrono::Utc::now().timestamp_millis();
    logger::log_info(&format!(
        "Codex OAuth bắt đầu hoàn tất đăng nhập: attempt_id={}, login_id={}, started_at_ms={}",
        attempt_id, login_id, started_at_ms
    ));
    let (code, code_verifier, port, exchange_redirect_uri, proxy_required) = {
        let oauth_state = OAUTH_STATE.lock().unwrap();
        let state = oauth_state
            .as_ref()
            .ok_or(OAUTH_SESSION_MISSING)?;
        if state.expires_at <= now_timestamp() {
            return Err("Đăng nhập OAuth quá thời gian chờ, hãy bắt đầu lại".to_string());
        }
        if state.login_id != login_id {
            logger::log_warn(&format!(
                "loginId của Codex OAuth không khớp: attempt_id={}, requested={}, current={}",
                attempt_id, login_id, state.login_id
            ));
            return Err("loginId của OAuth không khớp".to_string());
        }

        let code = state
            .code
            .clone()
            .ok_or("Chưa cho phép xong, hãy hoàn tất trong trình duyệt trước")?;
        logger::log_info(&format!(
            "Codex OAuth chuẩn bị hoàn tất đăng nhập: attempt_id={}, login_id={}",
            attempt_id, login_id
        ));
        (
            code,
            state.code_verifier.clone(),
            state.port,
            state.exchange_redirect_uri.clone(),
            state.proxy_required,
        )
    };

    let (raw_proxy, request_proxy) = if proxy_required {
        let (raw, _, request) = active_proxy(login_id)?;
        (Some(raw), Some(request))
    } else {
        (None, None)
    };

    let tokens = match exchange_code_for_token_internal(
        login_id,
        &code,
        &code_verifier,
        port,
        exchange_redirect_uri.as_deref(),
        request_proxy.as_deref(),
    )
    .await
    {
        Ok(tokens) => tokens,
        Err(e) => {
            let finished_ms = chrono::Utc::now().timestamp_millis();
            logger::log_error(&format!(
                "Codex OAuth không hoàn tất được đăng nhập: attempt_id={}, login_id={}, duration_ms={}, error={}",
                attempt_id,
                login_id,
                finished_ms - started_at_ms,
                e
            ));
            return Err(e);
        }
    };

    crate::modules::codex_auth_diagnostic::log_event(
        "oauth_login_tokens_received",
        serde_json::json!({
            "attempt_id": attempt_id,
            "login_id": login_id,
            "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&tokens),
        }),
    );

    set_oauth_state(None);

    logger::log_info(&format!(
        "Codex OAuth đã hoàn tất và dọn trạng thái: attempt_id={}, login_id={}, duration_ms={}",
        attempt_id,
        login_id,
        chrono::Utc::now().timestamp_millis() - started_at_ms
    ));
    Ok(CodexOAuthCompletion {
        tokens,
        proxy_url: raw_proxy,
    })
}

pub fn cancel_oauth_flow_for(login_id: Option<&str>) -> Result<(), String> {
    hydrate_oauth_state_if_missing();
    let port = {
        let oauth_state = OAUTH_STATE.lock().unwrap();
        let Some(current) = oauth_state.as_ref() else {
            logger::log_info("Đã bỏ qua yêu cầu huỷ Codex OAuth: không có lượt nào đang chạy");
            return Ok(());
        };
        logger::log_info(&format!(
            "Codex OAuth nhận yêu cầu huỷ: current_login_id={}, current_port={}",
            current.login_id, current.port,
        ));

        if let Some(login_id) = login_id {
            if current.login_id != login_id {
                logger::log_warn(&format!(
                    "Không huỷ được Codex OAuth, loginId không khớp: requested={}, current={}",
                    login_id, current.login_id
                ));
                return Err("loginId của OAuth không khớp".to_string());
            }
        }

        let port = current.port;
        port
    };
    set_oauth_state(None);

    if port > 0 {
        notify_cancel(port);
    }
    logger::log_info(&format!(
        "Đã huỷ đăng nhập Codex OAuth: login_id={}",
        login_id.unwrap_or("<none>")
    ));
    Ok(())
}

pub fn submit_callback_url(login_id: &str, callback_url: &str) -> Result<(), String> {
    hydrate_oauth_state_if_missing();
    let (expected_state, port) = {
        let guard = OAUTH_STATE.lock().unwrap();
        let state = guard
            .as_ref()
            .ok_or_else(|| OAUTH_SESSION_MISSING.to_string())?;
        if state.login_id != login_id {
            return Err("loginId của OAuth không khớp".to_string());
        }
        (state.state.clone(), state.port)
    };

    let parsed = parse_callback_url(callback_url, port)?;
    if parsed.path() != "/auth/callback" {
        return Err("Đường dẫn trong liên kết trả về không hợp lệ, phải là /auth/callback".to_string());
    }

    let params = parse_query_params(parsed.query().unwrap_or_default());
    let code = params
        .get("code")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Liên kết trả về thiếu tham số code".to_string())?
        .to_string();
    let state = params
        .get("state")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Liên kết trả về thiếu tham số state".to_string())?;

    if state != expected_state {
        return Err("Mã state trong liên kết trả về không khớp, hãy kiểm tra bạn đã dán đúng liên kết của lượt đăng nhập này".to_string());
    }

    let mut guard = OAUTH_STATE.lock().unwrap();
    let current = guard
        .as_mut()
        .ok_or_else(|| OAUTH_SESSION_MISSING.to_string())?;
    if current.login_id != login_id {
        return Err("loginId của OAuth không khớp".to_string());
    }
    current.code = Some(code);
    persist_state_to_disk(Some(current));

    logger::log_info(&format!(
        "Codex OAuth đã nhận liên kết dán tay: login_id={}",
        login_id
    ));
    Ok(())
}

pub fn restore_pending_oauth_listener(app_handle: AppHandle) {
    hydrate_oauth_state_if_missing();
    let state = {
        let guard = OAUTH_STATE.lock().unwrap();
        guard.as_ref().cloned()
    };
    if let Some(pending) = state.as_ref() {
        ensure_callback_listener_for_state(&app_handle, pending);
    }
}

pub fn is_jwt_token_expired(token: &str) -> bool {
    let Some(exp) = jwt_token_expiration_timestamp(token) else {
        return true;
    };

    let now = chrono::Utc::now().timestamp();
    exp < now + TOKEN_REFRESH_SKEW_SECONDS
}

pub fn is_id_token_expired(id_token: &str) -> bool {
    is_jwt_token_expired(id_token.trim())
}

pub fn is_id_token_refresh_due(id_token: &str) -> bool {
    let Some(exp) = jwt_token_expiration_timestamp(id_token.trim()) else {
        return true;
    };

    exp <= chrono::Utc::now().timestamp() + ID_TOKEN_REFRESH_LEAD_SECONDS
}

pub fn jwt_token_expiration_timestamp(token: &str) -> Option<i64> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }

    let payload_base64 = parts[1];
    let payload_bytes = match URL_SAFE_NO_PAD.decode(payload_base64) {
        Ok(bytes) => bytes,
        Err(_) => return None,
    };

    let payload_str = match String::from_utf8(payload_bytes) {
        Ok(s) => s,
        Err(_) => return None,
    };

    let payload: serde_json::Value = match serde_json::from_str(&payload_str) {
        Ok(v) => v,
        Err(_) => return None,
    };

    payload.get("exp").and_then(|e| e.as_i64())
}

pub fn is_token_expired(access_token: &str) -> bool {
    let token = access_token.trim();
    if token.is_empty() {
        return true;
    }

    // Some short-lived Codex credentials are opaque ChatGPT access tokens
    // (`at-...`) rather than JWTs. They do not carry a local `exp` claim, so
    // treating them as expired makes Cockpit immediately force an OAuth refresh
    // and reject access-token-only imports. Let the first real upstream request
    // decide whether the opaque token is still accepted; 401 handling will mark
    // it invalid when it actually dies. Other malformed/non-JWT values still
    // fail closed instead of being treated as valid.
    if token.split('.').count() != 3 {
        return !token.starts_with("at-");
    }

    is_jwt_token_expired(token)
}

pub(crate) fn has_access_token_validity_margin(access_token: &str, now: i64) -> bool {
    jwt_token_expiration_timestamp(access_token.trim()).is_some_and(|expiry| expiry > now + 30)
}

pub(crate) fn is_access_token_usable_for_client(access_token: &str) -> bool {
    has_access_token_validity_margin(access_token, chrono::Utc::now().timestamp())
        || (!is_token_expired(access_token) && access_token.trim().starts_with("at-"))
}

pub async fn refresh_access_token(refresh_token: &str) -> Result<CodexTokens, String> {
    refresh_access_token_with_fallback(refresh_token, None).await
}

fn resolve_refreshed_id_token(
    token_response: &serde_json::Value,
    current_id_token: Option<&str>,
) -> Result<String, String> {
    if let Some(id_token) = token_response
        .get("id_token")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if !is_id_token_expired(id_token) {
            return Ok(id_token.to_string());
        }
    }

    if let Some(id_token) = current_id_token
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        // OAuth refresh responses are allowed to omit id_token. Keep the old
        // value long enough to persist a possibly rotated refresh_token. The
        // client-runtime preparation layer validates id_token afterwards and
        // blocks stale auth.json projection when the old value is no longer usable.
        return Ok(id_token.to_string());
    }

    // Codex app-server authentication is based on access_token. Persist the
    // rotated token chain even when the response omits the optional OIDC token;
    // desktop runtime preparation will reject this empty value before launch.
    Ok(String::new())
}

pub async fn refresh_access_token_with_fallback(
    refresh_token: &str,
    current_id_token: Option<&str>,
) -> Result<CodexTokens, String> {
    refresh_access_token_with_account_proxy(refresh_token, current_id_token, None).await
}

pub async fn refresh_access_token_with_account_proxy(
    refresh_token: &str,
    current_id_token: Option<&str>,
    account: Option<&crate::models::codex::CodexAccount>,
) -> Result<CodexTokens, String> {
    let refresh_token = refresh_token.trim();
    if refresh_token.is_empty() {
        return Err("Đăng nhập Codex thiếu refresh_token nên không tự gia hạn được, hãy đăng nhập lại.".into());
    }
    use crate::modules::codex_device_restrictions as restrictions;
    if let Some(account) = account {
        restrictions::ensure_allowed(&account.id, restrictions::TOKEN).await?;
    }
    let observation_started = restrictions::now();
    let builder = reqwest::Client::builder()
        .connect_timeout(TOKEN_REFRESH_TIMEOUT)
        .timeout(TOKEN_REFRESH_TIMEOUT);
    let builder = match account {
        Some(account) => {
            crate::modules::codex_proxy_runtime::client_builder(account, builder).await?
        }
        None => builder,
    };
    let client = builder
        .build()
        .map_err(|e| format!("Không tạo được kết nối làm mới token: {}", e))?;

    logger::log_info("Đang làm mới token Codex...");

    let response = apply_codex_auth_identity_headers(client.post(TOKEN_ENDPOINT))
        .json(&serde_json::json!({
            "client_id": CLIENT_ID,
            "grant_type": "refresh_token",
            "refresh_token": refresh_token,
        }))
        .send()
        .await
        .map_err(|e| super::oauth::format_refresh_transport_error("Gửi yêu cầu làm mới token thất bại", e))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| super::oauth::format_refresh_transport_error("Không đọc được phản hồi", e))?;

    if !status.is_success() {
        if restrictions::explicit_message(&body) {
            if let Some(account) = account {
                restrictions::observe_account(account, restrictions::TOKEN, "token_response", observation_started, true).await;
            }
            return Err(restrictions::paused_message());
        }
        let error_code = extract_token_error_code(&body);
        let response_summary = serde_json::from_str::<serde_json::Value>(&body)
            .map(|value| crate::modules::codex_auth_diagnostic::oauth_response_summary(&value))
            .unwrap_or_else(|_| serde_json::json!({"body_type":"non_json"}));
        crate::modules::codex_auth_diagnostic::log_event(
            "oauth_token_refresh_failed",
            serde_json::json!({
                "status": status.as_u16(),
                "error_code": error_code,
                "body_length": body.len(),
                "response": response_summary,
                "refresh_token": crate::modules::codex_auth_diagnostic::token_summary(refresh_token, "refresh_token"),
            }),
        );
        logger::log_error(&format!(
            "Làm mới token thất bại: status={}, error_code={:?}, body_len={}",
            status,
            error_code,
            body.len()
        ));
        return Err(format_token_refresh_http_error(status, &body));
    }

    logger::log_info("Đã làm mới token Codex");

    let token_response: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("Phản hồi token bị hỏng: {}", e))?;

    let id_token = resolve_refreshed_id_token(&token_response, current_id_token)?;

    let access_token = token_response
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or("Phản hồi thiếu access_token")?
        .to_string();

    let new_refresh_token = token_response
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| Some(refresh_token.to_string()));

    let refreshed_tokens = CodexTokens {
        id_token,
        access_token,
        refresh_token: new_refresh_token,
    };
    crate::modules::codex_auth_diagnostic::log_event(
        "oauth_token_refresh_response",
        serde_json::json!({
            "status": status.as_u16(),
            "body_length": body.len(),
            "response": crate::modules::codex_auth_diagnostic::oauth_response_summary(&token_response),
            "tokens": crate::modules::codex_auth_diagnostic::tokens_summary(&refreshed_tokens),
        }),
    );

    if let Some(account) = account {
        restrictions::observe_account(account, restrictions::TOKEN, "token_response", observation_started, false).await;
    }
    Ok(refreshed_tokens)
}

#[cfg(test)]
mod tests {
    use super::{
        authorize_url_matches_pending, bind_callback_listener, build_auth_url, is_callback_navigation,
        is_id_token_expired, is_id_token_refresh_due, is_token_expired, parse_device_poll_interval,
        parse_windows_command_executable, resolve_exchange_redirect_uri, resolve_refreshed_id_token, OAuthState, PrivateBrowserKind,
        DEVICE_DEFAULT_POLL_SECONDS, DEVICE_EXCHANGE_REDIRECT_URI, ID_TOKEN_REFRESH_LEAD_SECONDS,
        OAUTH_CALLBACK_PORT, OAUTH_FALLBACK_CALLBACK_PORT, OAUTH_PORT_IN_USE_CODE, ORIGINATOR,
        TOKEN_REFRESH_SKEW_SECONDS,
    };
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use std::net::TcpListener;

    fn make_jwt(exp: i64) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(serde_json::json!({ "exp": exp }).to_string());
        format!("{}.{}.sig", header, payload)
    }

    #[test]
    fn oauth_originator_matches_current_desktop_client() {
        assert_eq!(ORIGINATOR, "Codex Desktop");
    }

    /// The official sign-in service falls back from 1455 to 1457; report a taken port only when both are.
    #[test]
    fn oauth_callback_port_falls_back_when_primary_port_is_taken() {
        let Ok(occupied) = TcpListener::bind(("127.0.0.1", OAUTH_CALLBACK_PORT)) else {
            // Port 1455 is already taken on this machine, so the test cannot run.
            return;
        };
        let result = bind_callback_listener();
        drop(occupied);

        match result {
            Ok((port, listener)) => {
                assert_eq!(port, OAUTH_FALLBACK_CALLBACK_PORT);
                assert_eq!(listener.local_addr().unwrap().port(), port);
                let server = tiny_http::Server::from_listener(listener, None).unwrap();
                assert_eq!(server.server_addr().to_ip().unwrap().port(), port);
            }
            Err(error) => assert!(
                error.contains(OAUTH_PORT_IN_USE_CODE),
                "A port-in-use error is required when neither 1455 nor 1457 is free, got: {error}"
            ),
        }
    }

    #[test]
    fn browser_oauth_uses_official_hosted_url_without_app_server() {
        let auth_url = build_auth_url(
            "http://localhost:1455/auth/callback",
            "challenge-1",
            "state-1",
        );
        let hosted = url::Url::parse(&auth_url).expect("parse hosted auth url");
        assert_eq!(hosted.host_str(), Some("chatgpt.com"));
        assert_eq!(hosted.path(), "/codex/desktop-auth");

        let hosted_params = hosted
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(
            hosted_params
                .get("codex_streamlined_login")
                .map(|value| value.as_ref()),
            Some("true")
        );
        assert_eq!(
            hosted_params
                .get("no_universal_links")
                .map(|value| value.as_ref()),
            Some("1")
        );

        let authorize_url = hosted_params
            .get("authorize_url")
            .expect("hosted URL contains authorize_url");
        let authorize = url::Url::parse(authorize_url).expect("parse authorize URL");
        assert_eq!(authorize.host_str(), Some("auth.openai.com"));
        assert_eq!(authorize.path(), "/oauth/authorize");
        let params = authorize
            .query_pairs()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(
            params.get("redirect_uri").map(|value| value.as_ref()),
            Some("http://localhost:1455/auth/callback")
        );
        assert_eq!(
            params.get("code_challenge").map(|value| value.as_ref()),
            Some("challenge-1")
        );
        assert_eq!(
            params.get("state").map(|value| value.as_ref()),
            Some("state-1")
        );
        assert_eq!(
            params.get("originator").map(|value| value.as_ref()),
            Some("Codex Desktop")
        );
        assert!(params.contains_key("codex_app_version"));
        let source_id = params
            .get("source_surface_stable_id")
            .expect("source stable ID");
        assert_eq!(params.get("codex_origin_stable_id"), Some(source_id));
    }

    #[test]
    fn device_auth_uses_official_exchange_redirect_and_poll_interval() {
        assert_eq!(
            resolve_exchange_redirect_uri(0, Some(DEVICE_EXCHANGE_REDIRECT_URI)),
            DEVICE_EXCHANGE_REDIRECT_URI
        );
        assert_eq!(
            parse_device_poll_interval(None),
            DEVICE_DEFAULT_POLL_SECONDS
        );
        assert_eq!(parse_device_poll_interval(Some(&serde_json::json!("7"))), 7);
        assert_eq!(
            resolve_exchange_redirect_uri(1455, None),
            "http://localhost:1455/auth/callback"
        );
    }

    #[tokio::test]
    async fn explicit_http_oauth_proxy_needs_no_node_engine() {
        let prepared = super::prepare_proxy("login-1".into(), "http://127.0.0.1:18080".into())
            .await
            .expect("direct proxy");
        assert_eq!(prepared.login_id, "login-1");
        assert_eq!(prepared.browser_url, prepared.request_url);
        assert!(prepared.browser_url.starts_with("http://127.0.0.1:18080"));
        assert!(prepared.tunnel.is_none());
    }

    #[tokio::test]
    async fn oauth_proxy_session_reuse_compares_normalized_addresses() {
        let prepared = super::prepare_proxy("login-1".into(), "http://127.0.0.1:18080".into())
            .await
            .expect("direct proxy");
        assert_eq!(prepared.raw_url, "http://127.0.0.1:18080/");
        for requested in ["http://127.0.0.1:18080", "http://127.0.0.1:18080/"] {
            assert!(super::oauth_proxy_matches_request(Some(requested), &prepared.raw_url));
        }
        for requested in [None, Some("http://127.0.0.1:18081"), Some("invalid")] {
            assert!(!super::oauth_proxy_matches_request(requested, &prepared.raw_url));
        }
    }

    fn reauth_proxy_account() -> crate::models::codex::CodexAccount {
        crate::models::codex::CodexAccount::new(
            "reauth-account".into(),
            "reauth@example.com".into(),
            crate::models::codex::CodexTokens {
                access_token: "access".into(),
                refresh_token: Some("refresh".into()),
                id_token: "id".into(),
            },
        )
    }

    /// Default proxy of a repeated sign-in: own binding > unified proxy > default route.
    #[test]
    fn reauth_proxy_priority_matches_account_proxy_policy() {
        use crate::modules::codex_account_proxy::{configured_url, has_effective_proxy};
        // With its own binding the account ignores the unified proxy.
        let mut bound = reauth_proxy_account();
        bound.egress_proxy_url = Some("socks5://127.0.0.1:1080".into());
        assert_eq!(
            configured_url(&bound).unwrap().as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
        assert!(has_effective_proxy(&bound, true));
        // Without one, the unified proxy applies only when it is on.
        let unbound = reauth_proxy_account();
        assert!(has_effective_proxy(&unbound, true));
        // Neither: the default route, never another account's proxy.
        assert!(!has_effective_proxy(&unbound, false));
        assert_eq!(crate::modules::codex_account_proxy::resolve_effective(&unbound, None), None);
    }

    /// Without an account id nothing is looked up.
    #[tokio::test]
    async fn reauth_proxy_resolution_needs_a_real_account_id() {
        assert_eq!(super::resolve_reauth_egress_proxy("   ").await, Ok(None));
    }

    #[test]
    fn oauth_proxy_use_redacts_direct_proxy_credentials() {
        let proxy = super::oauth_proxy_use("account", "http://user:TOPSECRET@proxy.example:8080");
        assert_eq!(proxy.source, "account");
        assert_eq!(proxy.summary["protocol"], "HTTP");
        assert_eq!(proxy.summary["server"], "proxy.example");
        assert_eq!(proxy.summary["port"], 8080);
        assert!(!proxy.summary.to_string().contains("TOPSECRET"));
        // A plain address goes into the input box, where the user can change it.
        assert_eq!(
            proxy.input.as_deref(),
            Some("http://user:TOPSECRET@proxy.example:8080")
        );
    }

    #[test]
    fn oauth_proxy_use_keeps_resource_snapshots_backend_side() {
        let catalog = crate::modules::codex_proxy_subscription_parser::ParsedCatalog {
            native: None,
            nodes: vec![crate::modules::codex_proxy_subscription_parser::ParsedNode {
                id: "node-1".into(),
                name: "Alpha".into(),
                protocol: "HTTP".into(),
                outbound: Some(serde_json::json!({
                    "type": "http",
                    "server": "proxy.example",
                    "server_port": 8080,
                    "username": "user",
                    "password": "TOP_SECRET",
                })),
                error: None,
            }],
            groups: Vec::new(),
        };
        let snapshot = crate::modules::codex_proxy_catalog_binding::encode(
            "source-1",
            "Demo",
            "node-1",
            &catalog,
            &std::collections::BTreeMap::new(),
        )
        .expect("binding snapshot");
        let proxy = super::oauth_proxy_use("account", &snapshot);
        assert_eq!(proxy.summary["protocol"], "RESOURCE");
        assert_eq!(proxy.summary["name"], "Alpha");
        assert!(!proxy.summary.to_string().contains("TOP_SECRET"));
        // A resource snapshot may be large and is not an editable address: show the summary only.
        assert!(proxy.input.is_none());
    }

    #[test]
    fn pending_oauth_state_records_only_proxy_requirement() {
        let mut state = pending("https://auth.openai.com/oauth/authorize");
        state.proxy_required = true;
        let serialized = serde_json::to_string(&state).expect("serialize");
        assert!(serialized.contains("\"proxy_required\":true"));
        assert!(!serialized.contains("proxy_url"));
        let legacy = serialized.replace(",\"proxy_required\":true", "");
        let restored: OAuthState = serde_json::from_str(&legacy).expect("legacy state");
        assert!(!restored.proxy_required);
    }

    fn pending(auth_url: &str) -> OAuthState {
        OAuthState {
            login_id: "login-1".to_string(),
            auth_url: auth_url.to_string(),
            redirect_uri: "http://localhost:1455/auth/callback".to_string(),
            code_verifier: "verifier".to_string(),
            state: "state-1".to_string(),
            port: 1455,
            expires_at: chrono::Utc::now().timestamp() + 60,
            code: None,
            device_auth_id: None,
            device_user_code: None,
            device_poll_interval_seconds: None,
            exchange_redirect_uri: None,
            proxy_required: false,
        }
    }

    #[test]
    fn incognito_window_accepts_only_current_hosted_authorize_url() {
        let url = "https://chatgpt.com/codex/desktop-auth?authorize_url=https%3A%2F%2Fauth.openai.com%2Foauth%2Fauthorize%3Fstate%3Dstate-1";
        let pending = pending(url);
        assert!(authorize_url_matches_pending(
            &url::Url::parse(url).unwrap(),
            &pending
        ));
        assert!(!authorize_url_matches_pending(
            &url::Url::parse("https://example.com/oauth/authorize?state=state-1").unwrap(),
            &pending
        ));
        assert!(!authorize_url_matches_pending(
            &url::Url::parse("https://auth.openai.com/oauth/authorize?state=other").unwrap(),
            &pending
        ));
    }

    #[test]
    fn incognito_window_allows_only_exact_local_callback_route() {
        assert!(is_callback_navigation(
            &url::Url::parse("http://localhost:1455/auth/callback?code=x&state=y").unwrap(),
            1455
        ));
        assert!(!is_callback_navigation(
            &url::Url::parse("http://localhost:1456/auth/callback?code=x&state=y").unwrap(),
            1455
        ));
        assert!(!is_callback_navigation(
            &url::Url::parse("http://localhost:1455/other").unwrap(),
            1455
        ));
    }

    #[test]
    fn private_browser_kind_maps_platform_identifiers() {
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("MSEdgeHTM"),
            Some(PrivateBrowserKind::Edge)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("microsoft-edge"),
            Some(PrivateBrowserKind::Edge)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("ChromeHTML"),
            Some(PrivateBrowserKind::Chrome)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("chromium-browser"),
            Some(PrivateBrowserKind::Chrome)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("BraveHTML"),
            Some(PrivateBrowserKind::Brave)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("VivaldiHTM"),
            Some(PrivateBrowserKind::Vivaldi)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("OperaStable"),
            Some(PrivateBrowserKind::Opera)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("org.mozilla.firefox"),
            Some(PrivateBrowserKind::Firefox)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("FirefoxURL-308046B0AF4A39CB"),
            Some(PrivateBrowserKind::Firefox)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("brave-chrome"),
            Some(PrivateBrowserKind::Brave)
        );
        assert_eq!(
            PrivateBrowserKind::from_system_identifier("com.apple.Safari"),
            None
        );
    }

    #[test]
    fn private_browser_kind_builds_expected_launch_args() {
        let url = "https://auth.openai.com/oauth/authorize?state=abc";
        assert_eq!(
            PrivateBrowserKind::Edge.launch_args(url),
            vec!["--inprivate", "--new-window", url]
        );
        assert_eq!(
            PrivateBrowserKind::Chrome.launch_args(url),
            vec!["--incognito", "--new-window", url]
        );
        assert_eq!(
            PrivateBrowserKind::Brave.launch_args(url),
            vec!["--incognito", "--new-window", url]
        );
        assert_eq!(
            PrivateBrowserKind::Vivaldi.launch_args(url),
            vec!["--incognito", "--new-window", url]
        );
        assert_eq!(
            PrivateBrowserKind::Opera.launch_args(url),
            vec!["--private", "--new-window", url]
        );
        assert_eq!(
            PrivateBrowserKind::Firefox.launch_args(url),
            vec!["-private-window", url]
        );
    }

    #[test]
    fn parse_windows_command_executable_handles_quoted_and_unquoted_paths() {
        assert_eq!(parse_windows_command_executable("   "), None);
        assert_eq!(parse_windows_command_executable(r#""""#), None);
        assert_eq!(
            parse_windows_command_executable(
                r#""C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --single-argument %1"#
            ),
            Some(std::path::PathBuf::from(
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
            ))
        );
        assert_eq!(
            parse_windows_command_executable(
                r#"C:\Program Files\Mozilla Firefox\firefox.exe -osint -url "%1""#
            ),
            Some(std::path::PathBuf::from(
                r"C:\Program Files\Mozilla Firefox\firefox.exe"
            ))
        );
        assert_eq!(
            parse_windows_command_executable(r#"C:\Apps\my.exe.dir\Browser.EXE"#),
            Some(std::path::PathBuf::from(r"C:\Apps\my.exe.dir\Browser.EXE"))
        );
        assert_eq!(
            parse_windows_command_executable("/usr/bin/google-chrome %U"),
            Some(std::path::PathBuf::from("/usr/bin/google-chrome"))
        );
    }

    #[test]
    fn opaque_access_token_is_not_locally_expired() {
        assert!(!is_token_expired("at-short-lived-opaque-token"));
    }

    #[test]
    fn unknown_non_jwt_access_token_is_expired() {
        assert!(is_token_expired("opaque-without-known-prefix"));
    }

    #[test]
    fn empty_access_token_is_expired() {
        assert!(is_token_expired("   "));
    }

    #[test]
    fn malformed_jwt_access_token_is_expired() {
        assert!(is_token_expired("not-valid.jwt.token"));
    }

    #[test]
    fn jwt_shaped_at_access_token_is_expired_when_malformed() {
        assert!(is_token_expired("at-not.valid.jwt"));
    }

    #[test]
    fn expired_jwt_access_token_is_expired() {
        let expired = chrono::Utc::now().timestamp() - 3600;
        assert!(is_token_expired(&make_jwt(expired)));
    }

    #[test]
    fn fresh_jwt_access_token_is_not_expired() {
        let fresh = chrono::Utc::now().timestamp() + TOKEN_REFRESH_SKEW_SECONDS + 3600;
        assert!(!is_token_expired(&make_jwt(fresh)));
    }

    #[test]
    fn expired_id_token_is_expired() {
        let expired = chrono::Utc::now().timestamp() - 3600;
        assert!(is_id_token_expired(&make_jwt(expired)));
    }

    #[test]
    fn id_token_is_due_within_refresh_lead_time() {
        let due = chrono::Utc::now().timestamp() + ID_TOKEN_REFRESH_LEAD_SECONDS - 30;
        assert!(is_id_token_refresh_due(&make_jwt(due)));
    }

    #[test]
    fn id_token_is_not_due_beyond_refresh_lead_time() {
        let fresh = chrono::Utc::now().timestamp() + ID_TOKEN_REFRESH_LEAD_SECONDS + 3600;
        assert!(!is_id_token_refresh_due(&make_jwt(fresh)));
    }

    #[tokio::test]
    async fn refresh_rejects_empty_credentials_before_network_io() {
        for token in ["", " \t\n"] {
            let error = super::refresh_access_token(token).await.unwrap_err();
            assert!(error.contains("thiếu refresh_token") && error.contains("Hãy đăng nhập lại"), "{error}");
        }
    }

    #[test]
    fn refreshed_id_token_prefers_fresh_response_value() {
        let fresh = make_jwt(chrono::Utc::now().timestamp() + TOKEN_REFRESH_SKEW_SECONDS + 3600);
        let old = make_jwt(chrono::Utc::now().timestamp() - 3600);
        let response = serde_json::json!({ "id_token": fresh });

        assert_eq!(
            resolve_refreshed_id_token(&response, Some(&old)).expect("resolve response id_token"),
            response["id_token"].as_str().unwrap()
        );
    }

    #[test]
    fn refreshed_id_token_reuses_only_fresh_current_value() {
        let fresh = make_jwt(chrono::Utc::now().timestamp() + TOKEN_REFRESH_SKEW_SECONDS + 3600);
        let response = serde_json::json!({});

        assert_eq!(
            resolve_refreshed_id_token(&response, Some(&fresh)).expect("reuse fresh id_token"),
            fresh
        );
    }

    #[test]
    fn refreshed_id_token_keeps_current_value_when_response_omits_it() {
        let expired = make_jwt(chrono::Utc::now().timestamp() - 3600);
        let resolved = resolve_refreshed_id_token(&serde_json::json!({}), Some(&expired))
            .expect("current id_token can be retained until runtime validation");

        assert_eq!(resolved, expired);
    }

    #[test]
    fn refreshed_id_token_omits_expired_response_value_without_losing_rotated_chain() {
        let expired = make_jwt(chrono::Utc::now().timestamp() - 3600);
        let response = serde_json::json!({ "id_token": expired });

        assert_eq!(
            resolve_refreshed_id_token(&response, None)
                .expect("access refresh result remains persistable"),
            ""
        );
    }
}
