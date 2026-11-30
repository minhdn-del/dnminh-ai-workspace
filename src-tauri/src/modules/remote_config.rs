use serde::Serialize;

pub const DEFAULT_CODEX_OAUTH_APP_VERSION: &str = "26.820.60940";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteConfigState {
    codex_oauth_app_version: &'static str,
    current_os: &'static str,
    hidden_platform_ids: [&'static str; 0],
}

pub fn normalize_codex_oauth_app_version(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 64 || !value.is_ascii() {
        return None;
    }
    if value
        .chars()
        .any(|character| character.is_ascii_whitespace())
    {
        return None;
    }
    Some(value.to_string())
}

pub fn get_local_config_state() -> RemoteConfigState {
    RemoteConfigState {
        codex_oauth_app_version: DEFAULT_CODEX_OAUTH_APP_VERSION,
        current_os: std::env::consts::OS,
        hidden_platform_ids: [],
    }
}
