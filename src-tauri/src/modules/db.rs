use crate::{models::Account, utils::protobuf};
use base64::{engine::general_purpose, Engine as _};
use rusqlite::{Connection, Error as SqliteError, ErrorCode, OptionalExtension};
use std::path::{Path, PathBuf};

pub fn get_db_path() -> Result<PathBuf, String> {
    let path = crate::modules::antigravity_paths::state_db_path()?;
    if path.exists() {
        return Ok(path);
    }
    return Err(format!("Tệp cơ sở dữ liệu không tồn tại: {:?}", path));

}

pub fn is_unusable_sqlite_database_error(error: &SqliteError) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    ) || is_unusable_sqlite_database_message(&error.to_string())
}

pub fn is_unusable_sqlite_database_message(message: &str) -> bool {
    let lowered = message.to_ascii_lowercase();
    lowered.contains("file is not a database")
        || lowered.contains("not a database")
        || lowered.contains("database disk image is malformed")
}

/// is_gcp_tos of an account: the token's field first, then the quota
pub fn resolve_account_is_gcp_tos(account: &Account) -> Option<bool> {
    if let Some(is_gcp_tos) = account.token.is_gcp_tos {
        return Some(is_gcp_tos);
    }
    if let Some(ref quota) = account.quota {
        if let Some(is_gcp_tos) = quota.is_gcp_tos {
            return Some(is_gcp_tos);
        }
    }
    None
}

/// project_id of an account: token, then quota; None without a valid one (aicode-consumers is not valid)
pub fn resolve_account_project_id(account: &Account) -> Option<String> {
    if let Some(ref project_id) = account.token.project_id {
        let trimmed = project_id.trim();
        if !trimmed.is_empty() && trimmed != "aicode-consumers" {
            return Some(trimmed.to_string());
        }
    }
    if let Some(ref quota) = account.quota {
        if let Some(ref project_id) = quota.project_id {
            let trimmed = project_id.trim();
            if !trimmed.is_empty() && trimmed != "aicode-consumers" {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Writes the account's token to the given database.
pub fn inject_account_token_to_path(db_path: &Path, account: &Account) -> Result<String, String> {
    let resolved_is_gcp_tos = resolve_account_is_gcp_tos(account);
    let resolved_project_id = resolve_account_project_id(account);
    inject_token_to_path_with_metadata(
        db_path,
        &account.token.access_token,
        &account.token.refresh_token,
        account.token.expiry_timestamp,
        resolved_is_gcp_tos,
        account.token.id_token.as_deref(),
        Some(account.email.as_str()),
        resolved_project_id.as_deref(),
    )
}

fn inject_token_to_path_with_metadata(
    db_path: &Path,
    access_token: &str,
    refresh_token: &str,
    expiry: i64,
    is_gcp_tos: Option<bool>,
    id_token: Option<&str>,
    email: Option<&str>,
    project_id: Option<&str>,
) -> Result<String, String> {
    crate::modules::logger::log_info(&format!("Ghi token vào cơ sở dữ liệu: {:?}", db_path));

    let conn = Connection::open(db_path).map_err(|e| format!("Không mở được cơ sở dữ liệu: {}", e))?;
    inject_unified_oauth_token(
        &conn,
        access_token,
        refresh_token,
        expiry,
        is_gcp_tos,
        id_token,
        email,
    )?;

    if let Some(email) = email.map(str::trim).filter(|value| !value.is_empty()) {
        inject_user_status(&conn, email)?;
    }

    if let Some(project_id) = project_id.map(str::trim).filter(|value| !value.is_empty()) {
        inject_enterprise_project_preference(&conn, project_id)?;
    } else {
        clear_enterprise_project_preference(&conn)?;
    }

    let onboarding_key = "antigravityOnboarding";
    conn.execute(
        "INSERT OR REPLACE INTO ItemTable (key, value) VALUES (?, ?)",
        [onboarding_key, "true"],
    )
    .map_err(|e| format!("Không ghi được dấu Onboarding: {}", e))?;

    crate::modules::logger::log_info("Đã ghi token");
    Ok(format!("Đã ghi token!\nCơ sở dữ liệu: {:?}", db_path))
}

fn inject_unified_oauth_token(
    conn: &Connection,
    access_token: &str,
    refresh_token: &str,
    expiry: i64,
    is_gcp_tos: Option<bool>,
    id_token: Option<&str>,
    email: Option<&str>,
) -> Result<(), String> {
    let current_topic = conn
        .query_row(
            "SELECT value FROM ItemTable WHERE key = ?",
            ["antigravityUnifiedStateSync.oauthToken"],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| format!("Không đọc được dữ liệu Unified OAuth: {}", e))?
        .map(|value| {
            general_purpose::STANDARD
                .decode(value)
                .map_err(|e| format!("Không giải mã được Base64 của Unified OAuth: {}", e))
        })
        .transpose()?
        .unwrap_or_default();
    let mut topic =
        protobuf::remove_unified_topic_entry(&current_topic, "oauthTokenInfoSentinelKey")?;
    topic = protobuf::remove_unified_topic_entry(&topic, "authStateWithContextSentinelKey")?;

    // OAuthTokenInfo in binary form
    let oauth_info = protobuf::create_oauth_info_with_metadata(
        access_token,
        refresh_token,
        expiry,
        is_gcp_tos,
        id_token,
        email,
    );

    // Topic.data: repeated map entry, field 1 = entry
    topic.extend(protobuf::create_unified_topic_entry(
        "oauthTokenInfoSentinelKey",
        &oauth_info,
    ));
    let topic_b64 = general_purpose::STANDARD.encode(&topic);

    conn.execute(
        "INSERT OR REPLACE INTO ItemTable (key, value) VALUES (?, ?)",
        ["antigravityUnifiedStateSync.oauthToken", &topic_b64],
    )
    .map_err(|e| format!("Không ghi được định dạng mới: {}", e))?;

    Ok(())
}

fn inject_user_status(conn: &Connection, email: &str) -> Result<(), String> {
    const USER_STATUS_KEY: &str = "antigravityUnifiedStateSync.userStatus";

    // If userStatus already belongs to this account keep it, or cached models and features are lost
    let existing: Option<Vec<u8>> = conn
        .query_row(
            "SELECT CAST(value AS BLOB) FROM ItemTable WHERE key = ?",
            [USER_STATUS_KEY],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        )
        .optional()
        .map_err(|error| format!("Không đọc được UserStatus: {error}"))?
        .flatten();

    if let Some(existing) = existing {
        let existing_email = general_purpose::STANDARD
            .decode(existing.as_slice())
            .ok()
            .and_then(|topic| protobuf::extract_email_from_unified_user_status(&topic));

        if existing_email
            .as_deref()
            .is_none_or(|previous| previous.eq_ignore_ascii_case(email))
        {
            crate::modules::logger::log_info(
                "antigravityUnifiedStateSync.userStatus: giữ bản đang có, Language Server sẽ tự cập nhật",
            );
            return Ok(());
        }
        crate::modules::logger::log_info(
            "antigravityUnifiedStateSync.userStatus là của tài khoản trước, tạo lại theo tài khoản mới",
        );
    }

    let payload = protobuf::create_minimal_user_status_payload(email);
    let topic = protobuf::create_unified_topic_entry("userStatusSentinelKey", &payload);
    let topic_b64 = general_purpose::STANDARD.encode(topic);
    conn.execute(
        "INSERT OR REPLACE INTO ItemTable (key, value) VALUES (?, ?)",
        [USER_STATUS_KEY, &topic_b64],
    )
    .map_err(|e| format!("Không ghi được UserStatus: {}", e))?;
    Ok(())
}

fn inject_enterprise_project_preference(conn: &Connection, project_id: &str) -> Result<(), String> {
    let payload = protobuf::create_string_value_payload(project_id);
    let topic = protobuf::create_unified_topic_entry("enterpriseGcpProjectId", &payload);
    let topic_b64 = general_purpose::STANDARD.encode(topic);
    conn.execute(
        "INSERT OR REPLACE INTO ItemTable (key, value) VALUES (?, ?)",
        [
            "antigravityUnifiedStateSync.enterprisePreferences",
            &topic_b64,
        ],
    )
    .map_err(|e| format!("Không ghi được Enterprise Preference: {}", e))?;
    Ok(())
}

fn clear_enterprise_project_preference(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM ItemTable WHERE key = ?",
        ["antigravityUnifiedStateSync.enterprisePreferences"],
    )
    .map_err(|e| format!("Không dọn được Enterprise Preference: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Account, QuotaData, TokenData};

    fn make_test_account(is_gcp_tos: Option<bool>, quota: Option<QuotaData>) -> Account {
        let mut token = TokenData::new(
            "access".to_string(),
            "refresh".to_string(),
            3600,
            Some("test@example.com".to_string()),
            None,
            None,
        );
        token.is_gcp_tos = is_gcp_tos;
        let mut account = Account::new("id-1".to_string(), "test@example.com".to_string(), token);
        account.quota = quota;
        account
    }

    #[test]
    fn test_inject_user_status_replaces_state_from_previous_account() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE ItemTable(key TEXT PRIMARY KEY, value BLOB);")
            .unwrap();

        inject_user_status(&conn, "first@example.com").unwrap();
        assert_eq!(
            read_user_status_email(&conn).as_deref(),
            Some("first@example.com")
        );

        // Same account again: keep the full cached settings
        inject_user_status(&conn, "first@example.com").unwrap();
        assert_eq!(
            read_user_status_email(&conn).as_deref(),
            Some("first@example.com")
        );

        // IDE/Cockpit databases can store the base64 as TEXT or BLOB.
        inject_user_status(&conn, "second@example.com").unwrap();
        assert_eq!(read_user_status_email(&conn).as_deref(), Some("second@example.com"));
        conn.execute_batch("UPDATE ItemTable SET value = CAST(value AS BLOB);").unwrap();
        inject_user_status(&conn, "third@example.com").unwrap();
        assert_eq!(read_user_status_email(&conn).as_deref(), Some("third@example.com"));
    }

    fn read_user_status_email(conn: &Connection) -> Option<String> {
        let value: Vec<u8> = conn
            .query_row(
                "SELECT CAST(value AS BLOB) FROM ItemTable WHERE key = 'antigravityUnifiedStateSync.userStatus'",
                [],
                |row| row.get(0),
            )
            .ok()?;
        let topic = general_purpose::STANDARD.decode(value.as_slice()).ok()?;
        protobuf::extract_email_from_unified_user_status(&topic)
    }

    #[test]
    fn test_resolve_account_is_gcp_tos_from_token() {
        let acc_true = make_test_account(Some(true), None);
        assert_eq!(resolve_account_is_gcp_tos(&acc_true), Some(true));

        let acc_false = make_test_account(Some(false), None);
        assert_eq!(resolve_account_is_gcp_tos(&acc_false), Some(false));
    }

    #[test]
    fn test_resolve_account_is_gcp_tos_from_quota() {
        let mut quota = QuotaData::new();
        quota.is_gcp_tos = Some(true);
        let acc = make_test_account(None, Some(quota));
        assert_eq!(resolve_account_is_gcp_tos(&acc), Some(true));

        let mut quota_tier = QuotaData::new();
        quota_tier.tier_id = Some("standard-tier".to_string());
        let acc_tier = make_test_account(None, Some(quota_tier));
        assert_eq!(resolve_account_is_gcp_tos(&acc_tier), None);

        let mut quota_sub = QuotaData::new();
        quota_sub.subscription_tier = Some("standard-tier".to_string());
        let acc_sub = make_test_account(None, Some(quota_sub));
        assert_eq!(resolve_account_is_gcp_tos(&acc_sub), None);

        let mut quota_free = QuotaData::new();
        quota_free.tier_id = Some("free-tier".to_string());
        let acc_free = make_test_account(None, Some(quota_free));
        assert_eq!(resolve_account_is_gcp_tos(&acc_free), None);
    }

    #[test]
    fn test_resolve_account_project_id() {
        // 1. An explicit token setting wins
        let mut acc_token = make_test_account(Some(true), None);
        acc_token.token.project_id = Some("custom-project".to_string());
        assert_eq!(
            resolve_account_project_id(&acc_token),
            Some("custom-project".to_string())
        );

        // 2. Then the project_id from the quota
        let mut quota = QuotaData::new();
        quota.project_id = Some("quota-project".to_string());
        let acc_quota = make_test_account(Some(false), Some(quota));
        assert_eq!(
            resolve_account_project_id(&acc_quota),
            Some("quota-project".to_string())
        );

        // 3. Ignore the stale aicode-consumers value
        let mut acc_dirty = make_test_account(Some(true), None);
        acc_dirty.token.project_id = Some("aicode-consumers".to_string());
        assert_eq!(resolve_account_project_id(&acc_dirty), None);

        // 4. A GCP ToS account without a real project id also returns None; never make one up
        let acc_tos = make_test_account(Some(true), None);
        assert_eq!(resolve_account_project_id(&acc_tos), None);

        // 5. A plain personal account without GCP ToS returns None
        let acc_personal = make_test_account(Some(false), None);
        assert_eq!(resolve_account_project_id(&acc_personal), None);
    }
}

