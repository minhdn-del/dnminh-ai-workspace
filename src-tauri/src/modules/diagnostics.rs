use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::panic;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use crate::modules::logger;

const FRONTEND_READY_TIMEOUT_MS: u64 = 15_000;
const MAX_STRING_CHARS: usize = 2_000;
const MAX_CONTEXT_DEPTH: usize = 4;
const MAX_OBJECT_KEYS: usize = 50;
const MAX_ARRAY_ITEMS: usize = 20;

static FRONTEND_READY: AtomicBool = AtomicBool::new(false);
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static LAST_FRONTEND_STAGE: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));
static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,}\b")
        .expect("email regex should be valid")
});
static BEARER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(bearer|token|api[_-]?key|secret|password)\s*[:=]\s*[^\s,;]+")
        .expect("bearer regex should be valid")
});
static LONG_TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Za-z0-9_\-]{32,}\b").expect("token regex should be valid"));
static PHONE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:\+?\d[\d\s\-()]{8,}\d)\b").expect("phone regex should be valid")
});

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsClientEvent {
    pub level: Option<String>,
    pub message: String,
    pub source: Option<String>,
    pub phase: Option<String>,
    pub platform_id: Option<String>,
}

pub fn install_panic_hook() {
    if PANIC_HOOK_INSTALLED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let message = panic_message(info);
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown".to_string());
        logger::log_error(&format!(
            "[Diagnostics] Lỗi Rust panic: location={}, error={}",
            sanitize_text(&location),
            sanitize_text(&message)
        ));
        previous(info);
    }));
}

pub fn start_frontend_ready_watchdog() {
    if WATCHDOG_STARTED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(FRONTEND_READY_TIMEOUT_MS));
        if FRONTEND_READY.load(Ordering::SeqCst) {
            return;
        }
        let stage = LAST_FRONTEND_STAGE
            .lock()
            .ok()
            .and_then(|value| value.clone())
            .unwrap_or_else(|| "none".to_string());
        logger::log_warn(&format!(
            "[Diagnostics] Giao diện khởi động quá thời gian chờ: timeoutMs={}, lastStage={}",
            FRONTEND_READY_TIMEOUT_MS, stage
        ));
    });
}

pub fn record_frontend_stage(stage: String, detail: Option<Value>) {
    let stage = sanitize_text(&stage);
    if let Ok(mut value) = LAST_FRONTEND_STAGE.lock() {
        *value = Some(stage.clone());
    }
    let detail = detail
        .map(|value| sanitize_value(value, 0, None))
        .unwrap_or(Value::Null);
    logger::log_info(&format!(
        "[Diagnostics] Giao diện đang khởi động: stage={}, detail={}",
        stage, detail
    ));
}

pub fn mark_frontend_ready(stage: Option<String>) {
    let stage = stage
        .map(|value| sanitize_text(&value))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "ready".to_string());
    FRONTEND_READY.store(true, Ordering::SeqCst);
    if let Ok(mut value) = LAST_FRONTEND_STAGE.lock() {
        *value = Some(stage.clone());
    }
    logger::log_info(&format!("[Diagnostics] Giao diện đã sẵn sàng: stage={}", stage));
}

pub fn capture_client_event(event: DiagnosticsClientEvent) {
    let level = normalize_level(event.level.as_deref());
    let message = sanitize_text(&event.message);
    let source = event.source.as_deref().map(sanitize_text);
    let phase = event.phase.as_deref().map(sanitize_text);
    let platform_id = event.platform_id.as_deref().map(sanitize_text);
    let log_text = format!(
        "[Diagnostics] Lỗi từ giao diện: level={}, source={}, phase={}, platform={}, message={}",
        level,
        source.as_deref().unwrap_or("-"),
        phase.as_deref().unwrap_or("-"),
        platform_id.as_deref().unwrap_or("-"),
        message
    );
    match level.as_str() {
        "fatal" | "error" => logger::log_error(&log_text),
        "warning" => logger::log_warn(&log_text),
        _ => logger::log_info(&log_text),
    }
}

fn normalize_level(level: Option<&str>) -> String {
    match level
        .unwrap_or("error")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "fatal" => "fatal".to_string(),
        "warning" | "warn" => "warning".to_string(),
        "info" => "info".to_string(),
        _ => "error".to_string(),
    }
}

fn sanitize_value(value: Value, depth: usize, key: Option<&str>) -> Value {
    if key.map(is_sensitive_key).unwrap_or(false) {
        return Value::String("[redacted]".to_string());
    }
    if depth >= MAX_CONTEXT_DEPTH {
        return match value {
            Value::Array(items) => Value::String(format!("array({})", items.len())),
            Value::Object(items) => Value::String(format!("object({})", items.len())),
            Value::String(text) => Value::String(sanitize_text(&text)),
            other => other,
        };
    }
    match value {
        Value::String(text) => Value::String(sanitize_text(&text)),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .take(MAX_ARRAY_ITEMS)
                .map(|item| sanitize_value(item, depth + 1, None))
                .collect(),
        ),
        Value::Object(items) => {
            let mut next = Map::new();
            for (key, value) in items.into_iter().take(MAX_OBJECT_KEYS) {
                next.insert(key.clone(), sanitize_value(value, depth + 1, Some(&key)));
            }
            Value::Object(next)
        }
        other => other,
    }
}

fn sanitize_text(value: &str) -> String {
    let mut text = value.trim().to_string();
    if text.chars().count() > MAX_STRING_CHARS {
        text = text.chars().take(MAX_STRING_CHARS).collect::<String>();
        text.push_str("...[truncated]");
    }
    text = EMAIL_RE.replace_all(&text, "[email]").to_string();
    text = BEARER_RE.replace_all(&text, "$1=[redacted]").to_string();
    text = LONG_TOKEN_RE.replace_all(&text, "[token]").to_string();
    text = PHONE_RE.replace_all(&text, "[phone]").to_string();
    if let Some(home) = dirs::home_dir().and_then(|path| path.to_str().map(ToString::to_string)) {
        if !home.is_empty() {
            text = text.replace(&home, "~");
        }
    }
    text
}

fn is_sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key.contains("password")
        || key.contains("token")
        || key.contains("secret")
        || key.contains("authorization")
        || key.contains("api_key")
        || key.contains("apikey")
        || key.contains("two_factor")
        || key.contains("2fa")
        || key.contains("phone")
        || key.contains("email")
}

fn panic_message(info: &panic::PanicHookInfo<'_>) -> String {
    if let Some(value) = info.payload().downcast_ref::<&str>() {
        return (*value).to_string();
    }
    if let Some(value) = info.payload().downcast_ref::<String>() {
        return value.clone();
    }
    "panic payload is not a string".to_string()
}

#[cfg(test)]
mod tests {
    use super::{sanitize_text, sanitize_value};
    use serde_json::json;

    #[test]
    fn sanitize_text_redacts_common_sensitive_values() {
        let text = sanitize_text(
            "email a@example.com token=abcdef1234567890abcdef1234567890 /Users/demo/path",
        );

        assert!(!text.contains("a@example.com"));
        assert!(!text.contains("abcdef1234567890abcdef1234567890"));
    }

    #[test]
    fn sanitize_value_redacts_sensitive_keys() {
        let value = sanitize_value(
            json!({
                "password": "plain",
                "nested": {
                    "twoFactorSecret": "JBSWY3DPEHPK3PXP"
                }
            }),
            0,
            None,
        );

        assert_eq!(value["password"], "[redacted]");
        assert_eq!(value["nested"]["twoFactorSecret"], "[redacted]");
    }
}
