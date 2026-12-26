use crate::models::Account;

const DESKTOP_FALLBACK_FILE: &str = "jetski-standalone-oauth-token";

#[derive(serde::Serialize)]
struct AntigravityCredentialToken {
    access_token: String,
    token_type: String,
    refresh_token: String,
    expiry: String,
}

#[derive(serde::Serialize)]
struct AntigravityCredentialPayload {
    token: AntigravityCredentialToken,
    auth_method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id_token: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct StoredAntigravityCredentialToken {
    access_token: Option<String>,
    refresh_token: Option<String>,
    token_type: Option<String>,
    expiry: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct StoredAntigravityCredentialPayload {
    token: StoredAntigravityCredentialToken,
    auth_method: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AntigravitySystemCredential {
    pub access_token: Option<String>,
    pub refresh_token: String,
    pub token_type: Option<String>,
    pub expiry: Option<String>,
    pub auth_method: Option<String>,
}

fn normalize_non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn normalize_antigravity_credential_secret(secret: &str) -> Result<String, String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return Err("Thông tin đăng nhập Antigravity trong hệ thống đang trống".to_string());
    }
    Ok(trimmed.to_string())
}

fn parse_antigravity_system_credential(
    secret: &str,
) -> Result<AntigravitySystemCredential, String> {
    let payload_json = normalize_antigravity_credential_secret(secret)?;
    let payload: StoredAntigravityCredentialPayload = serde_json::from_str(&payload_json)
        .map_err(|e| format!("Thông tin đăng nhập Antigravity trong hệ thống bị hỏng: {}", e))?;
    let refresh_token = normalize_non_empty(payload.token.refresh_token.as_deref())
        .ok_or_else(|| "Thông tin đăng nhập Antigravity trong hệ thống thiếu refresh_token".to_string())?;

    Ok(AntigravitySystemCredential {
        access_token: normalize_non_empty(payload.token.access_token.as_deref()),
        refresh_token,
        token_type: normalize_non_empty(payload.token.token_type.as_deref()),
        expiry: normalize_non_empty(payload.token.expiry.as_deref()),
        auth_method: normalize_non_empty(payload.auth_method.as_deref()),
    })
}

fn build_antigravity_credential_payload(account: &Account) -> Result<String, String> {
    let expiry = chrono::DateTime::from_timestamp(account.token.expiry_timestamp, 0)
        .unwrap_or_else(chrono::Utc::now)
        .to_rfc3339_opts(chrono::SecondsFormat::Micros, true);

    serde_json::to_string(&AntigravityCredentialPayload {
        token: AntigravityCredentialToken {
            access_token: account.token.access_token.clone(),
            token_type: "Bearer".to_string(),
            refresh_token: account.token.refresh_token.clone(),
            expiry,
        },
        auth_method: "consumer".to_string(),
        id_token: account.token.id_token.clone(),
    })
    .map_err(|e| format!("Không chuyển được thông tin đăng nhập Antigravity sang JSON: {}", e))
}

pub fn write_antigravity_system_credential(account: &Account) -> Result<(), String> {
    write_antigravity_credentials(account, CliSync::Skip)
}

pub fn write_antigravity_desktop_switch_credentials(account: &Account) -> Result<(), String> {
    write_antigravity_credentials(account, CliSync::IfInitialized)
}

pub(crate) fn write_antigravity_cli_switch_credentials(account: &Account) -> Result<(), String> {
    write_antigravity_credentials(account, CliSync::Always)
}

enum CliSync {
    Skip,
    IfInitialized,
    Always,
}

fn write_antigravity_credentials(account: &Account, sync_cli: CliSync) -> Result<(), String> {
    let payload_json = build_antigravity_credential_payload(account)?;
    let home = dirs::home_dir().ok_or("Không lấy được thư mục người dùng")?;
    // Standalone 2.13.0 / 2.25.0's compositeTokenStorage falls back to this file when
    // Keyring is unavailable. This is distinct from Gemini CLI / agy storage.
    let gemini_dir = home.join(".gemini");
    let fallback_path = gemini_dir.join(DESKTOP_FALLBACK_FILE);
    let cli_session = match sync_cli {
        CliSync::Skip => None,
        CliSync::IfInitialized => initialized_cli_session_path(&gemini_dir)?,
        CliSync::Always => Some(cli_session_path(&gemini_dir.join("antigravity-cli"))),
    };

    crate::modules::logger::log_info(&format!(
        "[Antigravity 2.0] Ghi thông tin đăng nhập vào hệ thống: {}",
        account.email
    ));

    write_antigravity_credential_payload(
        &payload_json,
        &fallback_path,
        cli_session.as_deref(),
        write_antigravity_system_payload,
    )?;
    crate::modules::logger::log_info("[Antigravity 2.0] Đã ghi thông tin đăng nhập vào hệ thống và bản dự phòng của ứng dụng desktop");
    Ok(())
}

fn initialized_cli_session_path(
    gemini_dir: &std::path::Path,
) -> Result<Option<std::path::PathBuf>, String> {
    let directory = gemini_dir.join("antigravity-cli");
    match std::fs::metadata(&directory) {
        Ok(metadata) if metadata.is_dir() => Ok(Some(cli_session_path(&directory))),
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", directory.display())),
    }
}

fn cli_session_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join("antigravity-oauth-token")
}

fn write_antigravity_credential_payload(
    payload_json: &str,
    fallback_path: &std::path::Path,
    cli_session: Option<&std::path::Path>,
    write_system: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    write_system(payload_json)?;
    // Use the same payload in both stores: an old fallback must not resurrect a
    // previous account after a Keyring timeout. Never report a partial sync as success.
    crate::modules::atomic_write::write_secret_string_atomic(fallback_path, payload_json).map_err(
        |error| format!("Đã ghi thông tin đăng nhập vào hệ thống nhưng không ghi được bản dự phòng của Antigravity desktop, hãy đổi tài khoản lại: {error}"),
    )?;
    if let Some(path) = cli_session {
        crate::modules::atomic_write::write_secret_string_atomic(path, payload_json)
            .map_err(|error| format!("ANTIGRAVITY_SWITCH_STATE_SAVE_FAILED: agy: {error}"))?;
    }
    Ok(())
}

fn validate_windows_credential_size(size: usize) -> Result<(), String> {
    const CRED_MAX_CREDENTIAL_BLOB_SIZE: usize = 5 * 512;
    if size > CRED_MAX_CREDENTIAL_BLOB_SIZE {
        return Err("ANTIGRAVITY_WINDOWS_CREDENTIAL_TOO_LARGE".to_string());
    }
    Ok(())
}

fn windows_credential_write_error(error: std::io::Error) -> String {
    const ERROR_NOT_ENOUGH_MEMORY: i32 = 8;
    if error.raw_os_error() == Some(ERROR_NOT_ENOUGH_MEMORY) {
        return "ANTIGRAVITY_WINDOWS_CREDENTIAL_STORE_CAPACITY".to_string();
    }
    format!("Không ghi được vào Windows Credential Manager: {error}")
}

fn write_antigravity_system_payload(payload_json: &str) -> Result<(), String> {
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use std::ptr;

        #[repr(C)]
        struct FileTime {
            dw_low_date_time: u32,
            dw_high_date_time: u32,
        }

        #[repr(C)]
        struct CredentialW {
            flags: u32,
            cred_type: u32,
            target_name: *const u16,
            comment: *const u16,
            last_written: FileTime,
            credential_blob_size: u32,
            credential_blob: *const u8,
            persist: u32,
            attribute_count: u32,
            attributes: *const std::ffi::c_void,
            target_alias: *const u16,
            user_name: *const u16,
        }

        #[link(name = "advapi32")]
        extern "system" {
            fn CredWriteW(credential: *const CredentialW, flags: u32) -> i32;
        }

        const CRED_TYPE_GENERIC: u32 = 1;
        const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;

        let target_wide: Vec<u16> = OsStr::new("gemini:antigravity")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let user_wide: Vec<u16> = OsStr::new("antigravity")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let secret = payload_json.as_bytes();
        validate_windows_credential_size(secret.len())?;

        let credential = CredentialW {
            flags: 0,
            cred_type: CRED_TYPE_GENERIC,
            target_name: target_wide.as_ptr(),
            comment: ptr::null(),
            last_written: FileTime {
                dw_low_date_time: 0,
                dw_high_date_time: 0,
            },
            credential_blob_size: secret.len() as u32,
            credential_blob: secret.as_ptr(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
            attribute_count: 0,
            attributes: ptr::null(),
            target_alias: ptr::null(),
            user_name: user_wide.as_ptr(),
        };

        unsafe {
            // CredWriteW replaces an existing target without deleting it first.
            if CredWriteW(&credential, 0) == 0 {
                return Err(windows_credential_write_error(std::io::Error::last_os_error()));
            }
        }
    }

    Ok(())
}

fn read_antigravity_system_credential_secret() -> Result<Option<String>, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    #[repr(C)]
    struct FileTime {
        dw_low_date_time: u32,
        dw_high_date_time: u32,
    }

    #[repr(C)]
    struct CredentialW {
        flags: u32,
        cred_type: u32,
        target_name: *const u16,
        comment: *const u16,
        last_written: FileTime,
        credential_blob_size: u32,
        credential_blob: *const u8,
        persist: u32,
        attribute_count: u32,
        attributes: *const std::ffi::c_void,
        target_alias: *const u16,
        user_name: *const u16,
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn CredReadW(
            target_name: *const u16,
            type_: u32,
            flags: u32,
            credential: *mut *mut CredentialW,
        ) -> i32;
        fn CredFree(buffer: *mut std::ffi::c_void);
    }

    const CRED_TYPE_GENERIC: u32 = 1;
    const ERROR_NOT_FOUND: i32 = 1168;

    let target_wide: Vec<u16> = OsStr::new("gemini:antigravity")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut credential_ptr: *mut CredentialW = ptr::null_mut();

    unsafe {
        if CredReadW(
            target_wide.as_ptr(),
            CRED_TYPE_GENERIC,
            0,
            &mut credential_ptr,
        ) == 0
        {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(ERROR_NOT_FOUND) {
                return Ok(None);
            }
            return Err(format!(
                "Không đọc được thông tin đăng nhập Antigravity trong Windows Credential Manager: {}",
                error
            ));
        }

        if credential_ptr.is_null() {
            return Ok(None);
        }

        let credential = &*credential_ptr;
        let secret = if credential.credential_blob.is_null() || credential.credential_blob_size == 0
        {
            String::new()
        } else {
            let bytes = std::slice::from_raw_parts(
                credential.credential_blob,
                credential.credential_blob_size as usize,
            );
            String::from_utf8_lossy(bytes).trim().to_string()
        };
        CredFree(credential_ptr.cast());

        if secret.is_empty() {
            Ok(None)
        } else {
            Ok(Some(secret))
        }
    }
}

pub fn read_antigravity_system_credential() -> Result<Option<AntigravitySystemCredential>, String> {
    let Some(secret) = read_antigravity_system_credential_secret()? else {
        return Ok(None);
    };
    parse_antigravity_system_credential(&secret).map(Some)
}

pub fn read_antigravity_desktop_credential() -> Result<Option<AntigravitySystemCredential>, String> {
    let home = dirs::home_dir().ok_or("Không lấy được thư mục người dùng")?;
    read_desktop_credential(
        &home.join(".gemini").join(DESKTOP_FALLBACK_FILE),
        read_antigravity_system_credential,
    )
}

fn read_desktop_credential(
    fallback_path: &std::path::Path,
    read_system: impl FnOnce() -> Result<Option<AntigravitySystemCredential>, String>,
) -> Result<Option<AntigravitySystemCredential>, String> {
    if let Some(credential) = read_system()? {
        return Ok(Some(credential));
    }
    match std::fs::read_to_string(fallback_path) {
        Ok(secret) => parse_antigravity_system_credential(&secret).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Không đọc được tệp thông tin đăng nhập của Antigravity desktop: {error}")),
    }
}

#[cfg(test)]
#[path = "antigravity_credential_tests.rs"]
mod tests;
