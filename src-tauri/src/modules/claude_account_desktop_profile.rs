fn is_desktop_session_cookie(name: &str) -> bool {
    matches!(name, "sessionKey" | "sessionKeyV2" | "sessionKeyV3")
}

fn desktop_account_display_name(account_name: Option<&str>) -> String {
    if let Some(name) = normalize_non_empty(account_name) {
        return name;
    }
    format!("Claude {}", chrono::Utc::now().format("%Y-%m-%d %H:%M"))
}

fn build_desktop_account_id(label: &str) -> String {
    let random = generate_random_url_token(18);
    format!(
        "claude_desktop_{:x}",
        md5::compute(format!("{}:{}:{}", label, now_ts_ms(), random).as_bytes())
    )
}

fn desktop_cookies_path(profile_dir: &Path) -> PathBuf {
    resolve_desktop_cookies_path(profile_dir)
        .unwrap_or_else(|| default_desktop_cookies_path(profile_dir))
}

fn default_desktop_cookies_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join("Network").join("Cookies")
}

fn desktop_cookie_path_candidates(profile_dir: &Path) -> Vec<PathBuf> {
    vec![
        profile_dir.join("Network").join("Cookies"),
        profile_dir.join("Cookies"),
        profile_dir.join("Default").join("Network").join("Cookies"),
        profile_dir.join("Default").join("Cookies"),
    ]
}

fn resolve_desktop_cookies_path(profile_dir: &Path) -> Option<PathBuf> {
    let candidates = desktop_cookie_path_candidates(profile_dir);
    let mut first_existing = None;
    for candidate in &candidates {
        if !candidate.exists() {
            continue;
        }
        if first_existing.is_none() {
            first_existing = Some(candidate.clone());
        }
        if matches!(cookies_db_has_required_desktop_session(candidate), Ok(true)) {
            return Some(candidate.clone());
        }
    }
    first_existing
}

fn cookies_db_has_required_desktop_session(cookies_path: &Path) -> Result<bool, String> {
    if !cookies_path.exists() {
        return Ok(false);
    }
    let conn = open_desktop_cookie_snapshot(cookies_path).map_err(|e| {
        format!(
            "Không đọc được Cookies của Claude: path={}, error={}",
            cookies_path.display(),
            e
        )
    })?;
    let count: i64 = conn
        .query_row(
            "select count(distinct case when name in ('sessionKey', 'sessionKeyV2', 'sessionKeyV3') then 'session' else name end) from cookies \
             where name in ('sessionKey', 'sessionKeyV2', 'sessionKeyV3', 'lastActiveOrg') \
             and (host_key like '%claude.ai' or host_key like '%claude.com') \
             and (length(value) > 0 or length(encrypted_value) > 0)",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("Không tra được Cookies của Claude: {}", e))?;
    Ok(count >= 2)
}

fn ensure_desktop_profile_logged_in(profile_dir: &Path) -> Result<(), String> {
    if !profile_dir.exists() {
        return Err(format!("Hồ sơ Claude không tồn tại: {}", profile_dir.display()));
    }
    let mut last_error = None;
    for cookies_path in desktop_cookie_path_candidates(profile_dir) {
        if !cookies_path.exists() {
            continue;
        }
        match cookies_db_has_required_desktop_session(&cookies_path) {
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(error) => last_error = Some(error),
        }
    }
    if let Some(error) = last_error {
        return Err(error);
    }
    Err("Chưa thấy đăng nhập Claude, hãy đăng nhập trong cửa sổ đăng nhập hoặc ứng dụng Claude rồi nhập lại.".to_string())
}

fn chromium_cookie_expires_utc_to_unix_ms(expires_utc: i64) -> Option<i64> {
    if expires_utc <= 0 {
        return None;
    }
    let unix_ms = expires_utc / 1000 - CHROMIUM_EPOCH_OFFSET_MS;
    (unix_ms > 0).then_some(unix_ms)
}

fn desktop_session_expiration_to_ms(expiration_date: Option<f64>) -> Option<i64> {
    let seconds = expiration_date?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    Some((seconds * 1000.0).round() as i64)
}

fn desktop_cookie_names(cookies: &[ClaudeDesktopAuthCookie]) -> Vec<String> {
    let mut names = BTreeSet::new();
    for cookie in cookies {
        if is_claude_cookie_domain(&cookie.domain) {
            names.insert(cookie.name.clone());
        }
    }
    names.into_iter().collect()
}

fn desktop_profile_metadata_from_export(
    export: &ClaudeDesktopAuthCookieExport,
    source: &str,
) -> ClaudeDesktopProfileMetadata {
    let session_key = export.cookies.iter().find(|cookie| {
        is_desktop_session_cookie(&cookie.name)
            && !cookie.value.is_empty()
            && is_claude_cookie_domain(&cookie.domain)
    });
    let last_active_org = export.cookies.iter().find(|cookie| {
        cookie.name == "lastActiveOrg"
            && !cookie.value.is_empty()
            && is_claude_cookie_domain(&cookie.domain)
    });
    ClaudeDesktopProfileMetadata {
        source: source.to_string(),
        has_session_key: session_key.is_some(),
        has_last_active_org: last_active_org.is_some(),
        last_active_org: last_active_org
            .and_then(|cookie| normalize_non_empty(Some(&cookie.value))),
        session_expires_at: session_key
            .and_then(|cookie| desktop_session_expiration_to_ms(cookie.expiration_date)),
        cookie_names: desktop_cookie_names(&export.cookies),
        web_profile: export.web_profile.clone(),
    }
}

fn desktop_profile_metadata_from_cookies_db(
    profile_dir: &Path,
    source: &str,
) -> Result<ClaudeDesktopProfileMetadata, String> {
    let cookies_path = desktop_cookies_path(profile_dir);
    let conn = open_desktop_cookie_snapshot(&cookies_path).map_err(|e| {
        format!(
            "Không đọc được Cookies của Claude: path={}, error={}",
            cookies_path.display(),
            e
        )
    })?;
    let mut stmt = conn
        .prepare(
            "select name, value, coalesce(length(encrypted_value), 0), expires_utc from cookies \
             where (host_key like '%claude.ai' or host_key like '%claude.com')",
        )
        .map_err(|e| format!("Không tra được Cookies của Claude: {}", e))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| format!("Không đọc được Cookies của Claude: {}", e))?;

    let mut cookie_names = BTreeSet::new();
    let mut has_session_key = false;
    let mut has_last_active_org = false;
    let mut last_active_org = None;
    let mut session_expires_at = None;
    for row in rows {
        let (name, value, encrypted_len, expires_utc) =
            row.map_err(|e| format!("Không đọc được dòng Cookie của Claude: {}", e))?;
        let has_value = !value.is_empty() || encrypted_len > 0;
        if !has_value {
            continue;
        }
        cookie_names.insert(name.clone());
        if is_desktop_session_cookie(&name) {
            has_session_key = true;
            session_expires_at = chromium_cookie_expires_utc_to_unix_ms(expires_utc);
        } else if name == "lastActiveOrg" {
            has_last_active_org = true;
            last_active_org = normalize_non_empty(Some(&value));
        }
    }

    Ok(ClaudeDesktopProfileMetadata {
        source: source.to_string(),
        has_session_key,
        has_last_active_org,
        last_active_org,
        session_expires_at,
        cookie_names: cookie_names.into_iter().collect(),
        web_profile: None,
    })
}

fn desktop_profile_metadata(
    profile_dir: &Path,
    source: &str,
) -> Result<ClaudeDesktopProfileMetadata, String> {
    match read_desktop_auth_cookie_export(profile_dir)
        .and_then(|export| ensure_desktop_auth_export_logged_in(&export).map(|_| export))
    {
        Ok(export) => Ok(desktop_profile_metadata_from_export(&export, source)),
        Err(_) => desktop_profile_metadata_from_cookies_db(profile_dir, source),
    }
}

fn printable_ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| {
            if (32..=126).contains(byte) {
                *byte as char
            } else {
                ' '
            }
        })
        .collect()
}

fn normalize_profile_text_value(raw: &str) -> Option<String> {
    let mut result = String::new();
    let mut last_was_space = false;
    for ch in raw.chars() {
        if ch == '"' || ch == '\\' || ch == '{' || ch == '}' || ch == '[' || ch == ']' {
            break;
        }
        if ch.is_ascii_control() {
            break;
        }
        let keep = ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                ' ' | '_' | '-' | '.' | '\'' | '@' | '&' | '(' | ')' | '+'
            );
        if !keep {
            if result.is_empty() {
                continue;
            }
            break;
        }
        if ch.is_ascii_whitespace() {
            if !result.is_empty() && !last_was_space {
                result.push(' ');
            }
            last_was_space = true;
        } else {
            result.push(ch);
            last_was_space = false;
        }
        if result.len() >= 120 {
            break;
        }
    }
    normalize_non_empty(Some(result.trim()))
}

fn extract_text_after_key(text: &str, key: &str) -> Option<String> {
    let pos = text.find(key)?;
    let after = &text[pos + key.len()..text.len().min(pos + key.len() + 220)];
    let start = after
        .char_indices()
        .find(|(_, ch)| ch.is_ascii_alphanumeric())?
        .0;
    normalize_profile_text_value(&after[start..])
}

fn is_ignored_profile_email(email: &str) -> bool {
    let email = email.trim().to_ascii_lowercase();
    let Some((local, domain)) = email.split_once('@') else {
        return true;
    };
    if local.len() < 2 || !domain.contains('.') {
        return true;
    }
    if email.contains("example")
        || email.contains("placeholder")
        || email.contains("noreply")
        || email.contains("no-reply")
        || domain.contains("sentry")
        || domain == "w3.org"
        || domain == "schema.org"
        || domain == "chromium.org"
    {
        return true;
    }
    false
}

fn extract_desktop_local_profile_from_bytes(
    source: &Path,
    bytes: &[u8],
) -> Option<ClaudeDesktopLocalProfile> {
    let text = printable_ascii(bytes);
    let mut best: Option<ClaudeDesktopLocalProfile> = None;
    for email_match in EMAIL_RE.find_iter(&text) {
        let email = email_match.as_str().to_ascii_lowercase();
        if is_ignored_profile_email(&email) {
            continue;
        }
        let start = email_match.start().saturating_sub(900);
        let end = (email_match.end() + 2200).min(text.len());
        let window = &text[start..end];
        let email_local_index = email_match.start().saturating_sub(start);
        let before_email = &window[..email_local_index.min(window.len())];
        let after_email = &window[email_local_index.min(window.len())..];
        let profile_context = window.contains("email_address")
            || window.contains("display_name")
            || window.contains("full_name")
            || window.contains("memberships")
            || window.contains("organization");
        if !profile_context {
            continue;
        }

        let account_uuid = UUID_RE
            .find_iter(before_email)
            .last()
            .map(|item| item.as_str().to_string());
        let organization_window = after_email
            .find("organization")
            .map(|pos| &after_email[pos..after_email.len().min(pos + 1200)]);
        let organization_uuid = organization_window
            .and_then(|value| UUID_RE.find(value))
            .map(|item| item.as_str().to_string());
        let organization_name =
            organization_window.and_then(|value| extract_text_after_key(value, "name"));
        let full_name = extract_text_after_key(after_email, "full_name");
        let display_name = extract_text_after_key(after_email, "display_name");
        let candidate = ClaudeDesktopLocalProfile {
            email: Some(email),
            account_uuid,
            full_name,
            display_name,
            organization_uuid,
            organization_name,
            source: Some(source.to_string_lossy().to_string()),
        };
        if best
            .as_ref()
            .map(|current| candidate.score() > current.score())
            .unwrap_or(true)
        {
            best = Some(candidate);
        }
    }
    best
}

fn collect_desktop_local_profile_files(root: &Path, files: &mut Vec<PathBuf>) {
    if files.len() >= CLAUDE_DESKTOP_LOCAL_PROFILE_MAX_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= CLAUDE_DESKTOP_LOCAL_PROFILE_MAX_FILES {
            return;
        }
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            collect_desktop_local_profile_files(&path, files);
        } else if metadata.is_file()
            && metadata.len() > 0
            && metadata.len() <= CLAUDE_DESKTOP_LOCAL_PROFILE_MAX_FILE_BYTES
        {
            files.push(path);
        }
    }
}

fn read_desktop_local_profile(profile_dir: &Path) -> Option<ClaudeDesktopLocalProfile> {
    let mut files = Vec::new();
    for dir in CLAUDE_DESKTOP_LOCAL_PROFILE_SCAN_DIRS {
        let root = profile_dir.join(dir);
        if root.exists() {
            collect_desktop_local_profile_files(&root, &mut files);
        }
    }

    let mut best: Option<ClaudeDesktopLocalProfile> = None;
    for file in files {
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        let Some(mut candidate) = extract_desktop_local_profile_from_bytes(&file, &bytes) else {
            continue;
        };
        candidate.source = file
            .strip_prefix(profile_dir)
            .ok()
            .map(|value| value.to_string_lossy().to_string())
            .or(candidate.source);
        if !candidate.has_identity() {
            continue;
        }
        if best
            .as_ref()
            .map(|current| candidate.score() > current.score())
            .unwrap_or(true)
        {
            best = Some(candidate);
        }
    }
    best
}

fn upsert_desktop_profile_json(account: &mut ClaudeAccount, key: &str, value: Value) {
    if account.claude_config_raw.is_none() {
        account.claude_config_raw = Some(json!({}));
    }
    let Some(config) = account.claude_config_raw.as_mut() else {
        return;
    };
    if !config.is_object() {
        *config = json!({});
    }
    if let Some(object) = config.as_object_mut() {
        let desktop_profile = object
            .entry("desktopProfile".to_string())
            .or_insert_with(|| json!({}));
        if !desktop_profile.is_object() {
            *desktop_profile = json!({});
        }
        if let Some(desktop_object) = desktop_profile.as_object_mut() {
            desktop_object.insert(key.to_string(), value);
        }
    }
}

fn apply_desktop_local_profile(account: &mut ClaudeAccount, profile_dir: &Path) -> bool {
    let Some(local_profile) = read_desktop_local_profile(profile_dir) else {
        return false;
    };
    let mut changed = false;
    if let Some(email) = local_profile.email.as_ref() {
        if account.email.trim() != email {
            account.email = email.clone();
            changed = true;
        }
    }
    if account.account_uuid.is_none() && local_profile.account_uuid.is_some() {
        account.account_uuid = local_profile.account_uuid.clone();
        changed = true;
    }
    if account.organization_uuid.is_none() && local_profile.organization_uuid.is_some() {
        account.organization_uuid = local_profile.organization_uuid.clone();
        changed = true;
    }
    if let Some(organization_name) = local_profile.organization_name.as_ref() {
        let should_update = account
            .organization_name
            .as_deref()
            .map(|value| value.trim().is_empty() || value.eq_ignore_ascii_case("Claude"))
            .unwrap_or(true);
        if should_update {
            account.organization_name = Some(organization_name.clone());
            changed = true;
        }
    }
    if account
        .plan_type
        .as_deref()
        .map(is_desktop_plan_placeholder)
        .unwrap_or(false)
    {
        account.plan_type = None;
        changed = true;
    }
    if changed {
        account.profile_updated_at = Some(now_ts_ms());
    }
    let summary = json!({
        "email": local_profile.email,
        "accountUuid": local_profile.account_uuid,
        "fullName": local_profile.full_name,
        "displayName": local_profile.display_name,
        "organizationUuid": local_profile.organization_uuid,
        "organizationName": local_profile.organization_name,
        "source": local_profile.source,
        "fetchedAt": chrono::Utc::now().to_rfc3339(),
    });
    upsert_desktop_profile_json(account, "localProfileSummary", summary);
    changed
}

fn desktop_profile_metadata_json(
    metadata: &ClaudeDesktopProfileMetadata,
    snapshot_dir: &Path,
    imported_at: i64,
) -> Value {
    json!({
        "snapshotDir": snapshot_dir.to_string_lossy().to_string(),
        "importedAt": imported_at,
        "source": metadata.source.clone(),
        "profileSnapshot": true,
        "hasSessionKey": metadata.has_session_key,
        "hasLastActiveOrg": metadata.has_last_active_org,
        "lastActiveOrg": metadata.last_active_org.clone(),
        "sessionExpiresAt": metadata.session_expires_at,
        "cookieNames": metadata.cookie_names.clone(),
        "webProfileFetchedAt": metadata.web_profile.as_ref().and_then(|profile| read_string_path(profile, &["fetchedAt"])),
        "webProfileErrors": metadata.web_profile.as_ref().and_then(|profile| profile.get("errors")).cloned(),
    })
}

fn desktop_auth_export_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join(CLAUDE_DESKTOP_AUTH_EXPORT_FILE)
}

fn read_desktop_auth_cookie_export(
    profile_dir: &Path,
) -> Result<ClaudeDesktopAuthCookieExport, String> {
    let path = desktop_auth_export_path(profile_dir);
    let content = fs::read_to_string(&path).map_err(|e| {
        format!(
            "Không đọc được tệp cookie đăng nhập Claude đã xuất: path={}, error={}",
            path.display(),
            e
        )
    })?;
    serde_json::from_str(&content).map_err(|e| {
        format!(
            "Tệp cookie đăng nhập Claude đã xuất bị hỏng: path={}, error={}",
            path.display(),
            e
        )
    })
}

fn decrypt_windows_v10_cookie(
    host_key: &str,
    encrypted_value: &[u8],
    key: &[u8],
) -> Result<String, String> {
    const V10_PREFIX: &[u8] = b"v10";
    const V20_PREFIX: &[u8] = b"v20";
    if encrypted_value.starts_with(V20_PREFIX) {
        return Err("Cookie Claude dùng mã hoá gắn với ứng dụng (v20) nên không giải mã ngầm được.".to_string());
    }
    if !encrypted_value.starts_with(V10_PREFIX) {
        return Err("Cookie Claude dùng kiểu mã hoá chưa hỗ trợ.".to_string());
    }
    if encrypted_value.len() < 3 + 12 + 16 {
        return Err("Độ dài dữ liệu mã hoá của Cookie Claude không hợp lệ.".to_string());
    }
    if key.len() != 32 {
        return Err(format!("Độ dài khoá giải mã Cookie Claude không hợp lệ: {}", key.len()));
    }
    let cipher = Aes256Gcm::new(AesGcmGenericArray::from_slice(key));
    let nonce = AesGcmNonce::from_slice(&encrypted_value[3..15]);
    let mut plaintext = cipher
        .decrypt(nonce, &encrypted_value[15..])
        .map_err(|e| format!("Không giải mã được Cookie Claude trên Windows: {}", e))?;

    // Chromium DB schema >= 24 prefixes encrypted cookie plaintext with SHA256(host_key).
    let host_digest = Sha256::digest(host_key.as_bytes());
    if plaintext.len() > 32 && plaintext[..32] == host_digest[..] {
        plaintext = plaintext[32..].to_vec();
    }

    if plaintext.iter().any(|byte| !(0x20..=0x7e).contains(byte)) {
        return Err("Cookie Claude sau giải mã có ký tự không hợp lệ.".to_string());
    }
    String::from_utf8(plaintext).map_err(|e| format!("Cookie Claude bị hỏng: {}", e))
}

fn dpapi_decrypt_desktop_cookie_key(encrypted: &[u8]) -> Result<Vec<u8>, String> {
    unsafe {
        let mut input = CRYPT_INTEGER_BLOB {
            cbData: encrypted.len() as u32,
            pbData: encrypted.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        CryptUnprotectData(&mut input, None, None, None, None, 0, &mut output)
            .map_err(|e| format!("DPAPI không giải mã được khoá Cookie Claude: {}", e))?;
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(output.pbData as *mut _));
        Ok(result)
    }
}

fn read_windows_local_state_cookie_key(profile_dir: &Path) -> Result<Vec<u8>, String> {
    let local_state_path = profile_dir.join("Local State");
    let content = fs::read_to_string(&local_state_path).map_err(|e| {
        format!(
            "Không đọc được Local State của Claude: path={}, error={}",
            local_state_path.display(),
            e
        )
    })?;
    let json: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Local State của Claude bị hỏng: {}", e))?;
    let encrypted_key_b64 = json
        .get("os_crypt")
        .and_then(|value| value.get("encrypted_key"))
        .and_then(Value::as_str)
        .ok_or_else(|| "Local State của Claude thiếu os_crypt.encrypted_key.".to_string())?;
    let encrypted_key_bytes = base64::engine::general_purpose::STANDARD
        .decode(encrypted_key_b64)
        .map_err(|e| format!("Không đọc được khoá trong Local State của Claude: {}", e))?;
    if encrypted_key_bytes.len() <= 5 || &encrypted_key_bytes[..5] != b"DPAPI" {
        return Err("Khoá trong Local State của Claude không có tiền tố DPAPI.".to_string());
    }
    let key = dpapi_decrypt_desktop_cookie_key(&encrypted_key_bytes[5..])?;
    if key.len() != 32 {
        return Err(format!("Độ dài khoá Local State của Claude sau giải mã bất thường: {}", key.len()));
    }
    Ok(key)
}

enum DesktopCookieDecryptKey {
    WindowsDpapiAes256Gcm(Vec<u8>),
}

fn load_desktop_cookie_decrypt_key(_profile_dir: &Path) -> Result<DesktopCookieDecryptKey, String> {
    return read_windows_local_state_cookie_key(_profile_dir)
        .map(DesktopCookieDecryptKey::WindowsDpapiAes256Gcm);
}

fn decrypt_desktop_cookie_row(
    domain: &str,
    encrypted_value: &[u8],
    key: &DesktopCookieDecryptKey,
) -> Result<String, String> {
    let DesktopCookieDecryptKey::WindowsDpapiAes256Gcm(aes_key) = key;
    return decrypt_windows_v10_cookie(domain, encrypted_value, aes_key);
}

fn read_decrypted_desktop_cookie_export(
    profile_dir: &Path,
) -> Result<ClaudeDesktopAuthCookieExport, String> {
    let cookies_path = desktop_cookies_path(profile_dir);
    if !cookies_path.exists() {
        return Err(format!("Không có Cookies của Claude: {}", cookies_path.display()));
    }
    let conn = open_desktop_cookie_snapshot(&cookies_path).map_err(|e| {
        format!(
            "Không đọc được Cookies của Claude: path={}, error={}",
            cookies_path.display(),
            e
        )
    })?;
    let mut stmt = conn
        .prepare(
            "select host_key, path, name, value, encrypted_value, expires_utc, is_secure, is_httponly \
             from cookies \
             where (host_key like '%claude.ai' or host_key like '%claude.com') \
             and (length(value) > 0 or length(encrypted_value) > 0)",
        )
        .map_err(|e| format!("Không tra được Cookies của Claude: {}", e))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Vec<u8>>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, i64>(7)?,
            ))
        })
        .map_err(|e| format!("Không đọc được Cookies của Claude: {}", e))?;

    let mut cookies = Vec::new();
    let mut decrypt_key: Option<Result<DesktopCookieDecryptKey, String>> = None;
    let mut decrypt_errors = Vec::new();
    for row in rows {
        let (domain, path, name, value, encrypted_value, expires_utc, is_secure, is_httponly) =
            row.map_err(|e| format!("Không đọc được dòng Cookie của Claude: {}", e))?;
        if !is_claude_cookie_domain(&domain) {
            continue;
        }
        let cookie_value = if !value.is_empty() {
            value
        } else if !encrypted_value.is_empty() {
            let key_result = decrypt_key
                .get_or_insert_with(|| load_desktop_cookie_decrypt_key(profile_dir));
            match key_result {
                Ok(key) => match decrypt_desktop_cookie_row(&domain, &encrypted_value, key) {
                    Ok(decrypted) => decrypted,
                    Err(error) => {
                        decrypt_errors.push(error);
                        continue;
                    }
                },
                Err(error) => {
                    decrypt_errors.push(error.clone());
                    continue;
                }
            }
        } else {
            String::new()
        };
        if cookie_value.is_empty() {
            continue;
        }
        cookies.push(ClaudeDesktopAuthCookie {
            name,
            value: cookie_value,
            domain,
            path,
            secure: is_secure != 0,
            http_only: is_httponly != 0,
            expiration_date: chromium_cookie_expires_utc_to_unix_ms(expires_utc)
                .map(|ms| ms as f64 / 1000.0),
            same_site: None,
        });
    }
    let export = ClaudeDesktopAuthCookieExport {
        cookies,
        web_profile: None,
    };
    if let Err(login_error) = ensure_desktop_auth_export_logged_in(&export) {
        if let Some(decrypt_error) = decrypt_errors.into_iter().next() {
            return Err(decrypt_error);
        }
        return Err(login_error);
    }
    Ok(export)
}

fn is_claude_cookie_domain(domain: &str) -> bool {
    let domain = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    domain == "claude.ai"
        || domain.ends_with(".claude.ai")
        || domain == "claude.com"
        || domain.ends_with(".claude.com")
}

fn exported_cookie_host_key(cookie: &ClaudeDesktopAuthCookie) -> String {
    let domain = cookie.domain.trim();
    if domain.is_empty() {
        return "claude.ai".to_string();
    }
    domain.to_string()
}

fn exported_cookie_path(cookie: &ClaudeDesktopAuthCookie) -> &str {
    let path = cookie.path.trim();
    if path.is_empty() {
        "/"
    } else {
        path
    }
}

fn chromium_cookie_time_now() -> i64 {
    (now_ts_ms() + CHROMIUM_EPOCH_OFFSET_MS) * 1000
}

fn exported_cookie_expires_utc(cookie: &ClaudeDesktopAuthCookie) -> i64 {
    let Some(seconds) = cookie.expiration_date else {
        return 0;
    };
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    ((seconds * 1000.0).round() as i64 + CHROMIUM_EPOCH_OFFSET_MS) * 1000
}

fn exported_cookie_samesite(cookie: &ClaudeDesktopAuthCookie) -> i64 {
    match cookie.same_site.as_deref().map(str::to_ascii_lowercase) {
        Some(value) if value == "strict" => 2,
        Some(value) if value == "lax" => 1,
        Some(value) if value == "no_restriction" || value == "none" => 0,
        _ => -1,
    }
}

fn exported_cookie_source_type(cookie: &ClaudeDesktopAuthCookie) -> i64 {
    if cookie.http_only {
        1
    } else {
        2
    }
}

fn ensure_desktop_auth_export_logged_in(
    export: &ClaudeDesktopAuthCookieExport,
) -> Result<(), String> {
    let has_session_key = export.cookies.iter().any(|cookie| {
        is_desktop_session_cookie(&cookie.name)
            && !cookie.value.is_empty()
            && is_claude_cookie_domain(&cookie.domain)
    });
    let has_last_active_org = export.cookies.iter().any(|cookie| {
        cookie.name == "lastActiveOrg"
            && !cookie.value.is_empty()
            && is_claude_cookie_domain(&cookie.domain)
    });
    if !has_session_key || !has_last_active_org {
        return Err("Chưa thấy đăng nhập Claude, hãy đăng nhập trong cửa sổ đăng nhập rồi nhập lại.".to_string());
    }
    Ok(())
}

fn wait_for_desktop_auth_export_logged_in(
    profile_dir: &Path,
) -> Result<ClaudeDesktopAuthCookieExport, String> {
    let started_at = Instant::now();
    let timeout = Duration::from_secs(CLAUDE_DESKTOP_AUTH_EXPORT_WAIT_SECONDS);
    let mut last_error = "Chưa thấy đăng nhập Claude, hãy đăng nhập trong cửa sổ đăng nhập rồi nhập lại.".to_string();

    while started_at.elapsed() <= timeout {
        match read_desktop_auth_cookie_export(profile_dir)
            .and_then(|export| ensure_desktop_auth_export_logged_in(&export).map(|_| export))
        {
            Ok(export) => return Ok(export),
            Err(error) => {
                last_error = error;
                std::thread::sleep(Duration::from_millis(400));
            }
        }
    }

    Err(last_error)
}

fn wait_for_desktop_web_profile_export(
    profile_dir: &Path,
    timeout: Duration,
) -> Result<ClaudeDesktopAuthCookieExport, String> {
    let started_at = Instant::now();
    let mut last_error = "Không đọc được thông tin tài khoản Claude".to_string();

    while started_at.elapsed() <= timeout {
        match read_desktop_auth_cookie_export(profile_dir)
            .and_then(|export| ensure_desktop_auth_export_logged_in(&export).map(|_| export))
        {
            Ok(export) if export.web_profile.is_some() => return Ok(export),
            Ok(_) => {
                last_error = "Đã đọc đăng nhập Claude nhưng không nhận được thông tin tài khoản".to_string();
            }
            Err(error) => {
                last_error = error;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }

    Err(last_error)
}

fn desktop_web_profile_has_usage_error(profile: &Value) -> bool {
    profile
        .get("errors")
        .and_then(|value| value.as_object())
        .and_then(|errors| errors.get("organizationUsage"))
        .is_some()
}

fn desktop_error_is_cloudflare_challenge(error: &str) -> bool {
    let normalized = error.to_ascii_lowercase();
    normalized.contains("cloudflare")
        || normalized.contains("just a moment")
        || normalized.contains("cf-ray")
        || normalized.contains("challenge-platform")
        || normalized.contains("verify you are human")
        || normalized.contains("checking your browser")
}

fn desktop_web_profile_error_strings(profile: &Value) -> Vec<String> {
    profile
        .get("errors")
        .and_then(|value| value.as_object())
        .map(|errors| {
            errors
                .values()
                .filter_map(|value| normalize_non_empty(value.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

fn desktop_web_profile_has_cloudflare_challenge(profile: &Value) -> bool {
    desktop_web_profile_error_strings(profile)
        .iter()
        .any(|error| desktop_error_is_cloudflare_challenge(error))
}

fn desktop_web_profile_needs_hidden_probe(profile: &Value) -> bool {
    !desktop_web_profile_error_strings(profile).is_empty()
}

fn should_attempt_desktop_hidden_probe_at(
    attempts: &mut HashMap<String, Instant>,
    account_id: &str,
    now: Instant,
    cooldown: Duration,
) -> bool {
    if let Some(previous) = attempts.get(account_id) {
        if now.duration_since(*previous) < cooldown {
            return false;
        }
    }
    attempts.insert(account_id.to_string(), now);
    true
}

fn begin_desktop_hidden_probe_attempt_at(
    attempts: &mut HashMap<String, DesktopHiddenProbeAttempt>,
    account_id: &str,
    now: Instant,
    initial_cooldown: Duration,
) -> Result<Option<DesktopHiddenProbeAttempt>, u64> {
    if let Some(previous) = attempts.get(account_id) {
        if now.duration_since(previous.attempted_at) < previous.cooldown {
            return Err(previous.cooldown.as_secs());
        }
    }
    let previous = attempts.insert(
        account_id.to_string(),
        DesktopHiddenProbeAttempt {
            attempted_at: now,
            cooldown: initial_cooldown,
        },
    );
    Ok(previous)
}

fn finish_desktop_hidden_probe_attempt_at(
    attempts: &mut HashMap<String, DesktopHiddenProbeAttempt>,
    account_id: &str,
    previous: Option<DesktopHiddenProbeAttempt>,
    succeeded: bool,
    launched_electron: bool,
    finished_at: Instant,
    success_cooldown: Duration,
    failure_cooldown: Duration,
) {
    if succeeded {
        attempts.insert(
            account_id.to_string(),
            DesktopHiddenProbeAttempt {
                attempted_at: finished_at,
                cooldown: success_cooldown,
            },
        );
        return;
    }
    if !launched_electron {
        if let Some(prev) = previous {
            attempts.insert(account_id.to_string(), prev);
        } else {
            attempts.remove(account_id);
        }
        return;
    }
    attempts.insert(
        account_id.to_string(),
        DesktopHiddenProbeAttempt {
            attempted_at: finished_at,
            cooldown: failure_cooldown,
        },
    );
}

fn begin_desktop_hidden_probe_attempt(
    account_id: &str,
) -> Result<Option<DesktopHiddenProbeAttempt>, u64> {
    let Ok(mut attempts) = CLAUDE_DESKTOP_HIDDEN_PROBE_ATTEMPTS.lock() else {
        return Ok(None);
    };
    begin_desktop_hidden_probe_attempt_at(
        &mut attempts,
        account_id,
        Instant::now(),
        Duration::from_secs(CLAUDE_DESKTOP_HIDDEN_PROBE_COOLDOWN_SECONDS),
    )
}

fn finish_desktop_hidden_probe_attempt(
    account_id: &str,
    previous: Option<DesktopHiddenProbeAttempt>,
    succeeded: bool,
    launched_electron: bool,
) {
    let Ok(mut attempts) = CLAUDE_DESKTOP_HIDDEN_PROBE_ATTEMPTS.lock() else {
        return;
    };
    finish_desktop_hidden_probe_attempt_at(
        &mut attempts,
        account_id,
        previous,
        succeeded,
        launched_electron,
        Instant::now(),
        Duration::from_secs(CLAUDE_DESKTOP_HIDDEN_PROBE_COOLDOWN_SECONDS),
        Duration::from_secs(CLAUDE_DESKTOP_HIDDEN_PROBE_FAILURE_COOLDOWN_SECONDS),
    );
}

async fn resolve_desktop_web_profile_with_hidden_probe<F, Fut>(
    account_id: &str,
    silent_result: Result<Value, String>,
    hidden_probe: F,
) -> Result<Value, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    match silent_result {
        Ok(web_profile) if desktop_web_profile_needs_hidden_probe(&web_profile) => {
            let reason = if desktop_web_profile_has_cloudflare_challenge(&web_profile) {
                " Cloudflare challenge"
            } else {
                "lỗi không phải của Cloudflare"
            };
            match hidden_probe().await {
                Ok(probed_profile) => {
                    logger::log_info(&format!(
                        "[Claude] Làm mới ngầm gặp {}, đã cập nhật thông tin bằng cửa sổ Electron ẩn: account_id={}",
                        reason, account_id
                    ));
                    Ok(probed_profile)
                }
                Err(error) => {
                    logger::log_warn(&format!(
                        "[Claude] Cửa sổ Electron ẩn thất bại, giữ kết quả làm mới ngầm: account_id={}, error={}",
                        account_id, error
                    ));
                    Ok(web_profile)
                }
            }
        }
        Ok(web_profile) => Ok(web_profile),
        Err(error) => match hidden_probe().await {
            Ok(probed_profile) => {
                logger::log_info(&format!(
                    "[Claude] Làm mới ngầm thất bại, đã cập nhật thông tin bằng cửa sổ Electron ẩn: account_id={}",
                    account_id
                ));
                Ok(probed_profile)
            }
            Err(fallback_error) => Err(format!(
                "{}; làm mới Cookie bằng cửa sổ Electron ẩn cũng thất bại: {}",
                error, fallback_error
            )),
        },
    }
}

fn desktop_profile_snapshot_dir_is_managed(profile_dir: &Path) -> bool {
    profile_dir
        .parent()
        .and_then(|parent| parent.file_name())
        .is_some_and(|name| name.eq_ignore_ascii_case(CLAUDE_DESKTOP_PROFILES_DIR))
}

/// Persist a refreshed cookie export back into the cockpit-managed profile
/// snapshot so later silent refreshes can read cookies without launching the
/// hidden Electron probe again (which is rate-limited by a cooldown).
/// Only cockpit-owned snapshot dirs are written; real Claude Desktop
/// user-data directories used as fallback probe candidates are left untouched.
fn persist_desktop_auth_export_to_profile(
    profile_dir: &Path,
    export: &ClaudeDesktopAuthCookieExport,
) -> bool {
    if !desktop_profile_snapshot_dir_is_managed(profile_dir) {
        return false;
    }
    let path = desktop_auth_export_path(profile_dir);
    match write_desktop_cookie_probe_file(&path, export) {
        Ok(()) => true,
        Err(error) => {
            logger::log_warn(&format!(
                "[Claude] Không ghi lại được tệp Cookie sau khi làm mới: path={}, error={}",
                path.display(),
                error
            ));
            false
        }
    }
}

fn write_desktop_cookie_probe_file(
    path: &Path,
    export: &ClaudeDesktopAuthCookieExport,
) -> Result<(), String> {
    let content = serde_json::to_string_pretty(export)
        .map_err(|e| format!("Không chuyển được tệp dò Cookie Claude sang JSON: {}", e))?;
    atomic_write::write_string_atomic(path, &content)?;
    Ok(())
}

fn probe_desktop_web_profile_with_decrypted_cookies_and_launch_state(
    profile_dir: &Path,
) -> (Result<Value, String>, bool) {
    let cookie_export = match read_decrypted_desktop_cookie_export(profile_dir) {
        Ok(export) => export,
        Err(error) => return (Err(error), false),
    };
    let probe_root = match get_desktop_login_root_dir() {
        Ok(dir) => dir.join(format!("cookie_probe_{}", generate_random_url_token(18))),
        Err(error) => return (Err(error), false),
    };
    let user_data_dir = probe_root.join("profile");
    let status_file = user_data_dir.join(CLAUDE_DESKTOP_AUTH_STATUS_FILE);
    let export_file = user_data_dir.join(CLAUDE_DESKTOP_AUTH_EXPORT_FILE);
    let cookie_file = probe_root.join(CLAUDE_DESKTOP_COOKIE_EXPORT_FILE);
    if let Err(e) = fs::create_dir_all(&user_data_dir) {
        return (
            Err(format!("Không tạo được thư mục dò Cookie Claude: {}", e)),
            false,
        );
    }
    let mut launched_electron = false;
    let result = (|| {
        write_desktop_cookie_probe_file(&cookie_file, &cookie_export)?;
        let helper_pid = launch_platform_desktop_auth_helper_with_args(
            &user_data_dir,
            &status_file,
            &export_file,
            "cookie_probe",
            &[("--cookie-file", cookie_file.as_path())],
        )?;
        launched_electron = true;
        let result = wait_for_desktop_web_profile_export(&user_data_dir, Duration::from_secs(24))
            .and_then(|export| {
                if let Some(profile) = export.web_profile.as_ref() {
                    if desktop_web_usage_to_quota(profile).is_some()
                        || !desktop_web_profile_has_usage_error(profile)
                    {
                        persist_desktop_auth_export_to_profile(profile_dir, &export);
                    }
                }
                export
                    .web_profile
                    .ok_or_else(|| "Claude không trả về thông tin tài khoản".to_string())
            });
        terminate_desktop_auth_helper(Some(helper_pid));
        result
    })();
    let _ = remove_path_if_exists(&probe_root);
    (result, launched_electron)
}

fn stage_desktop_web_probe(profile_dir: &Path) -> Result<tempfile::TempDir, String> {
    let staged = tempfile::Builder::new()
        .prefix("cockpit-claude-probe-")
        .tempdir()
        .map_err(|error| format!("Không tạo được thư mục dò Claude: {error}"))?;
    for relative in ["Local State", "Preferences", "Default/Preferences"] {
        let source = profile_dir.join(relative);
        if source.is_file() {
            let destination = staged.path().join(relative);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            remove_path_if_exists(&destination)?;
            copy_readonly_snapshot_file(&source, &destination)?;
        }
    }
    for source in desktop_cookie_path_candidates(profile_dir) {
        if !source.is_file() {
            continue;
        }
        let relative = source
            .strip_prefix(profile_dir)
            .map_err(|error| error.to_string())?;
        let destination = staged.path().join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        copy_desktop_cookie_files(&source, &destination)?;
    }
    Ok(staged)
}

fn probe_desktop_web_profile_with_launch_state(profile_dir: &Path) -> (Result<Value, String>, bool) {
    if let Err(error) = ensure_desktop_profile_logged_in(profile_dir) {
        return (Err(error), false);
    }
    let mut launched_electron = false;
    let result = (|| {
        // Chromium may refresh or replace cookies on startup. Keep its writes and
        // the probe's status/export files away from the saved sign-in snapshot.
        let staged = stage_desktop_web_probe(profile_dir)?;
        let status_file = staged.path().join(CLAUDE_DESKTOP_AUTH_STATUS_FILE);
        let export_file = desktop_auth_export_path(staged.path());
        let helper_pid =
            launch_platform_desktop_auth_helper(staged.path(), &status_file, &export_file, "probe")?;
        launched_electron = true;
        let result = wait_for_desktop_web_profile_export(staged.path(), Duration::from_secs(18))
            .and_then(|export| {
                if let Some(profile) = export.web_profile.as_ref() {
                    if desktop_web_usage_to_quota(profile).is_some()
                        || !desktop_web_profile_has_usage_error(profile)
                    {
                        persist_desktop_auth_export_to_profile(profile_dir, &export);
                    }
                }
                export
                    .web_profile
                    .ok_or_else(|| "Claude không trả về thông tin tài khoản".to_string())
            });
        terminate_desktop_auth_helper(Some(helper_pid));
        result
    })();
    match result {
        Ok(profile)
            if desktop_web_usage_to_quota(&profile).is_some()
                || !desktop_web_profile_has_usage_error(&profile) =>
        {
            (Ok(profile), launched_electron)
        }
        Ok(profile) => {
            let (fallback_result, fallback_launched) =
                probe_desktop_web_profile_with_decrypted_cookies_and_launch_state(profile_dir);
            launched_electron |= fallback_launched;
            match fallback_result {
                Ok(fallback) => (Ok(fallback), launched_electron),
                Err(error) => {
                    logger::log_warn(&format!(
                        "[Claude] Làm mới Cookie trong trang thất bại, giữ thông tin ban đầu: {}",
                        error
                    ));
                    (Ok(profile), launched_electron)
                }
            }
        }
        Err(error) => {
            let (fallback_result, fallback_launched) =
                probe_desktop_web_profile_with_decrypted_cookies_and_launch_state(profile_dir);
            launched_electron |= fallback_launched;
            match fallback_result {
                Ok(fallback) => (Ok(fallback), launched_electron),
                Err(fallback_error) => (
                    Err(format!(
                        "{}; làm mới Cookie trong trang cũng thất bại: {}",
                        error, fallback_error
                    )),
                    launched_electron,
                ),
            }
        }
    }
}

fn probe_desktop_web_profile(profile_dir: &Path) -> Result<Value, String> {
    probe_desktop_web_profile_with_launch_state(profile_dir).0
}

fn read_desktop_cookie_export_for_silent_refresh(
    profile_dir: &Path,
) -> Result<ClaudeDesktopAuthCookieExport, String> {
    let mut errors = Vec::new();

    match read_decrypted_desktop_cookie_export(profile_dir) {
        Ok(export) => return Ok(export),
        Err(error) => errors.push(format!("Không giải mã được Cookies trên máy: {}", error)),
    }

    match read_desktop_auth_cookie_export(profile_dir)
        .and_then(|export| ensure_desktop_auth_export_logged_in(&export).map(|_| export))
    {
        Ok(export) => Ok(export),
        Err(error) => {
            errors.push(format!("Không đọc được Cookies đã xuất: {}", error));
            Err(format!(
                "Không đọc ngầm được Cookies của Claude: {}",
                errors.join("; ")
            ))
        }
    }
}

fn desktop_cookie_value(cookies: &[ClaudeDesktopAuthCookie], name: &str) -> Option<String> {
    cookies
        .iter()
        .find(|cookie| {
            cookie.name == name
                && !cookie.value.is_empty()
                && is_claude_cookie_domain(&cookie.domain)
        })
        .map(|cookie| cookie.value.clone())
}

fn desktop_cookie_header(cookies: &[ClaudeDesktopAuthCookie]) -> Result<String, String> {
    let value = cookies
        .iter()
        .filter(|cookie| {
            !cookie.name.is_empty()
                && !cookie.value.is_empty()
                && is_claude_cookie_domain(&cookie.domain)
        })
        .map(|cookie| format!("{}={}", cookie.name, cookie.value))
        .collect::<Vec<_>>()
        .join("; ");
    if value.is_empty() {
        Err("Cookies của Claude đang trống".to_string())
    } else {
        Ok(value)
    }
}

async fn fetch_claude_web_json_with_cookies(
    client: &reqwest::Client,
    url: &str,
    cookies: &[ClaudeDesktopAuthCookie],
    extra_headers: HeaderMap,
) -> Result<Value, String> {
    let cookie_header = desktop_cookie_header(cookies)?;
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126 Safari/537.36",
        ),
    );
    headers.insert("origin", HeaderValue::from_static("https://claude.ai"));
    headers.insert("referer", HeaderValue::from_static("https://claude.ai/"));
    headers.insert("sec-fetch-site", HeaderValue::from_static("same-origin"));
    headers.insert("sec-fetch-mode", HeaderValue::from_static("cors"));
    headers.insert("sec-fetch-dest", HeaderValue::from_static("empty"));
    headers.insert(
        "cookie",
        HeaderValue::from_str(&cookie_header)
            .map_err(|e| format!("Không tạo được header Cookie cho Claude: {}", e))?,
    );
    for (name, value) in extra_headers.iter() {
        headers.insert(name, value.clone());
    }

    let response = client
        .get(url)
        .headers(headers)
        .send()
        .await
        .map_err(|e| format!("Gọi thất bại: {}", e))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| format!("Không đọc được phản hồi: {}", e))?;
    if !status.is_success() {
        let preview: String = body.chars().take(500).collect();
        return Err(format!("HTTP {} {}", status, preview));
    }
    if body.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&body).map_err(|e| format!("JSON không hợp lệ: {}", e))
}

async fn fetch_desktop_web_profile_endpoint(
    client: &reqwest::Client,
    cookies: &[ClaudeDesktopAuthCookie],
    endpoints: &mut serde_json::Map<String, Value>,
    errors: &mut serde_json::Map<String, Value>,
    key: &str,
    url: &str,
    extra_headers: HeaderMap,
) {
    match fetch_claude_web_json_with_cookies(client, url, cookies, extra_headers).await {
        Ok(value) => {
            endpoints.insert(key.to_string(), value);
        }
        Err(error) => {
            errors.insert(key.to_string(), Value::String(error));
        }
    }
}

async fn fetch_desktop_web_profile_with_cookies(
    cookies: &[ClaudeDesktopAuthCookie],
) -> Result<Value, String> {
    ensure_desktop_auth_export_logged_in(&ClaudeDesktopAuthCookieExport {
        cookies: cookies.to_vec(),
        web_profile: None,
    })?;
    let last_active_org = desktop_cookie_value(cookies, "lastActiveOrg").unwrap_or_default();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| format!("Không tạo được kết nối HTTP cho Claude Web: {}", e))?;

    let mut endpoints = serde_json::Map::new();
    let mut errors = serde_json::Map::new();
    let mut org_headers = HeaderMap::new();
    if !last_active_org.is_empty() {
        org_headers.insert(
            "x-organization-uuid",
            HeaderValue::from_str(&last_active_org)
                .map_err(|e| format!("Không tạo được header tổ chức: {}", e))?,
        );
    }

    fetch_desktop_web_profile_endpoint(
        &client,
        cookies,
        &mut endpoints,
        &mut errors,
        "accountProfile",
        "https://claude.ai/api/account_profile",
        org_headers.clone(),
    )
    .await;
    fetch_desktop_web_profile_endpoint(
        &client,
        cookies,
        &mut endpoints,
        &mut errors,
        "account",
        "https://claude.ai/api/account",
        org_headers.clone(),
    )
    .await;

    if last_active_org.is_empty() {
        errors.insert(
            "bootstrapAppStart".to_string(),
            Value::String("missing lastActiveOrg".to_string()),
        );
        errors.insert(
            "organizationUsage".to_string(),
            Value::String("missing lastActiveOrg".to_string()),
        );
        errors.insert(
            "subscriptionDetails".to_string(),
            Value::String("missing lastActiveOrg".to_string()),
        );
        errors.insert(
            "overageSpendLimit".to_string(),
            Value::String("missing lastActiveOrg".to_string()),
        );
    } else {
        let encoded_org: String =
            form_urlencoded::byte_serialize(last_active_org.as_bytes()).collect();
        let bootstrap_url = format!(
            "https://claude.ai/api/bootstrap/{}/app_start?statsig_hashing_algorithm=djb2&growthbook_format=sdk&include_system_prompts=false",
            encoded_org
        );
        fetch_desktop_web_profile_endpoint(
            &client,
            cookies,
            &mut endpoints,
            &mut errors,
            "bootstrapAppStart",
            &bootstrap_url,
            org_headers.clone(),
        )
        .await;

        let org_base = format!("https://claude.ai/api/organizations/{}", encoded_org);
        let mut usage_headers = org_headers.clone();
        usage_headers.insert(
            "referer",
            HeaderValue::from_static("https://claude.ai/settings/usage"),
        );
        fetch_desktop_web_profile_endpoint(
            &client,
            cookies,
            &mut endpoints,
            &mut errors,
            "organizationUsage",
            &format!("{}/usage", org_base),
            usage_headers.clone(),
        )
        .await;
        fetch_desktop_web_profile_endpoint(
            &client,
            cookies,
            &mut endpoints,
            &mut errors,
            "subscriptionDetails",
            &format!("{}/subscription_details", org_base),
            usage_headers.clone(),
        )
        .await;
        fetch_desktop_web_profile_endpoint(
            &client,
            cookies,
            &mut endpoints,
            &mut errors,
            "overageSpendLimit",
            &format!("{}/overage_spend_limit", org_base),
            usage_headers,
        )
        .await;
    }

    let mut result = serde_json::Map::new();
    result.insert("version".to_string(), Value::Number(1.into()));
    result.insert(
        "fetchContext".to_string(),
        Value::String("cookie_direct".to_string()),
    );
    result.insert(
        "fetchedAt".to_string(),
        Value::String(chrono::Utc::now().to_rfc3339()),
    );
    result.insert("lastActiveOrg".to_string(), Value::String(last_active_org));
    result.insert("endpoints".to_string(), Value::Object(endpoints));
    if !errors.is_empty() {
        result.insert("errors".to_string(), Value::Object(errors));
    }
    Ok(Value::Object(result))
}

async fn fetch_desktop_web_profile_silent(profile_dir: &Path) -> Result<Value, String> {
    if !profile_dir.exists() {
        return Err(format!("Hồ sơ Claude không tồn tại: {}", profile_dir.display()));
    }
    let export = read_desktop_cookie_export_for_silent_refresh(profile_dir)?;
    fetch_desktop_web_profile_with_cookies(&export.cookies).await
}

fn is_current_desktop_account(account_id: &str) -> bool {
    crate::modules::provider_current_state::get_current_account_id("claude_desktop_account")
        .ok()
        .flatten()
        .as_deref()
        == Some(account_id)
}

fn desktop_local_profile_conflicts_with_account(
    account: &ClaudeAccount,
    profile_dir: &Path,
) -> bool {
    let Some(local_profile) = read_desktop_local_profile(profile_dir) else {
        return false;
    };
    if let Some(expected_uuid) = normalized_account_uuid(account) {
        if let Some(actual_uuid) = local_profile
            .account_uuid
            .as_deref()
            .and_then(|value| normalize_non_empty(Some(value)))
            .filter(|value| uuid::Uuid::parse_str(value).is_ok())
        {
            return !actual_uuid.eq_ignore_ascii_case(&expected_uuid);
        }
    }
    if let Some(expected_email) =
        normalized_account_email(account).filter(|email| is_real_email(email))
    {
        if let Some(actual_email) = local_profile
            .email
            .as_deref()
            .and_then(|value| normalize_non_empty(Some(value)))
            .filter(|value| is_real_email(value))
        {
            return !actual_email.eq_ignore_ascii_case(&expected_email);
        }
    }
    false
}

fn desktop_web_profile_identity(profile: &Value) -> (Option<String>, Option<String>) {
    let account_uuid = first_string_path_candidates(
        Some(profile),
        &[
            &["endpoints", "accountProfile", "account", "uuid"],
            &["endpoints", "accountProfile", "uuid"],
            &["endpoints", "account", "uuid"],
            &["endpoints", "account", "account", "uuid"],
            &["endpoints", "bootstrapAppStart", "account", "uuid"],
        ],
    )
    .filter(|value| uuid::Uuid::parse_str(value).is_ok())
    .map(|value| value.to_ascii_lowercase());
    let email = first_string_path_candidates(
        Some(profile),
        &[
            &["endpoints", "accountProfile", "account", "email"],
            &["endpoints", "accountProfile", "account", "email_address"],
            &["endpoints", "accountProfile", "email"],
            &["endpoints", "accountProfile", "email_address"],
            &["endpoints", "account", "account", "email"],
            &["endpoints", "account", "account", "email_address"],
            &["endpoints", "account", "email"],
            &["endpoints", "account", "email_address"],
            &["endpoints", "bootstrapAppStart", "account", "email"],
            &["endpoints", "bootstrapAppStart", "user", "email"],
        ],
    )
    .filter(|value| is_real_email(value))
    .map(|value| value.to_ascii_lowercase());
    (account_uuid, email)
}

fn desktop_web_profile_matches_account_for_fallback(
    account: &ClaudeAccount,
    profile: &Value,
    is_current_desktop_account: bool,
) -> bool {
    let (actual_uuid, actual_email) = desktop_web_profile_identity(profile);
    if let Some(expected_uuid) = normalized_account_uuid(account) {
        if let Some(actual_uuid) = actual_uuid {
            return actual_uuid == expected_uuid;
        }
        if let Some(expected_email) =
            normalized_account_email(account).filter(|email| is_real_email(email))
        {
            return actual_email.as_deref() == Some(expected_email.as_str());
        }
        return false;
    }
    if let Some(expected_email) =
        normalized_account_email(account).filter(|email| is_real_email(email))
    {
        return actual_email.as_deref() == Some(expected_email.as_str());
    }
    is_current_desktop_account
}

fn desktop_web_profile_is_better_for_refresh(candidate: &Value, current: &Value) -> bool {
    let candidate_has_quota = desktop_web_usage_to_quota(candidate).is_some();
    let current_has_quota = desktop_web_usage_to_quota(current).is_some();
    if candidate_has_quota && !current_has_quota {
        return true;
    }
    if !candidate_has_quota && current_has_quota {
        return false;
    }
    !desktop_web_profile_needs_hidden_probe(candidate)
        && desktop_web_profile_needs_hidden_probe(current)
}

fn desktop_profile_has_auth_export(profile_dir: &Path) -> bool {
    read_desktop_auth_cookie_export(profile_dir)
        .and_then(|export| ensure_desktop_auth_export_logged_in(&export).map(|_| export))
        .is_ok()
}

fn build_hidden_probe_candidates(
    snapshot_dir: Option<&Path>,
    preferred_dir: Option<&Path>,
    fallback_dirs: &[PathBuf],
) -> Vec<(PathBuf, bool)> {
    let mut ordered: Vec<(PathBuf, bool)> = Vec::new();
    let mut seen = HashSet::new();
    let mut push_unique = |path: &Path, require_identity_match: bool| {
        let key = fs::canonicalize(path)
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();
        let key = key.to_ascii_lowercase();
        if seen.insert(key) {
            ordered.push((path.to_path_buf(), require_identity_match));
        }
    };

    if let Some(preferred) = preferred_dir {
        let is_snapshot = snapshot_dir.is_some_and(|snap| snap == preferred);
        push_unique(preferred, !is_snapshot);
    }
    if let Some(snapshot) = snapshot_dir {
        push_unique(snapshot, false);
    }
    for dir in fallback_dirs {
        push_unique(dir, true);
    }
    ordered
}

async fn probe_desktop_web_profile_hidden_with_cooldown_candidates(
    account: &ClaudeAccount,
    is_current_desktop_account: bool,
    snapshot_dir: Option<&Path>,
    preferred_dir: Option<&Path>,
    fallback_dirs: &[PathBuf],
) -> Result<Value, String> {
    let candidates = build_hidden_probe_candidates(snapshot_dir, preferred_dir, fallback_dirs);
    if candidates.is_empty() {
        return Err("Tài khoản Claude không có thư mục hồ sơ dùng được nên không làm mới bằng cửa sổ Electron ẩn được.".to_string());
    }
    let account_id = account.id.clone();
    let previous = match begin_desktop_hidden_probe_attempt(&account_id) {
        Ok(previous) => previous,
        Err(cooldown_seconds) => {
            return Err(format!(
                "Làm mới Cookie bằng cửa sổ Electron ẩn quá dày, trong {} giây nữa sẽ không thử lại",
                cooldown_seconds
            ));
        }
    };

    let account_clone = account.clone();
    let task_result = tauri::async_runtime::spawn_blocking(move || {
        let mut launched_any = false;
        let mut errors = Vec::new();
        for (dir, require_identity_match) in candidates {
            let (probe_result, launched) = probe_desktop_web_profile_with_launch_state(&dir);
            launched_any |= launched;
            match probe_result {
                Ok(profile) => {
                    if require_identity_match
                        && !desktop_web_profile_matches_account_for_fallback(
                            &account_clone,
                            &profile,
                            is_current_desktop_account,
                        )
                    {
                        errors.push(format!(
                            "Tài khoản đang đăng nhập trong thư mục Claude Desktop ({}) khác tài khoản cần dùng",
                            dir.display()
                        ));
                        continue;
                    }
                    return (Ok(profile), launched_any);
                }
                Err(error) => {
                    errors.push(error);
                }
            }
        }
        (
            Err(errors
                .into_iter()
                .next()
                .unwrap_or_else(|| "Làm mới Cookie bằng cửa sổ Electron ẩn thất bại".to_string())),
            launched_any,
        )
    })
    .await;

    match task_result {
        Ok((result, launched_electron)) => {
            finish_desktop_hidden_probe_attempt(
                &account_id,
                previous,
                result.is_ok(),
                launched_electron,
            );
            result
        }
        Err(error) => {
            finish_desktop_hidden_probe_attempt(&account_id, previous, false, true);
            Err(format!("Việc làm mới Cookie bằng cửa sổ Electron ẩn bị lỗi: {}", error))
        }
    }
}

async fn refresh_desktop_oauth_web_profile(
    account: &mut ClaudeAccount,
) -> Result<(bool, Result<Value, String>), String> {
    let account_id = account.id.clone();
    let is_current = is_current_desktop_account(&account_id);
    let raw_profile_dir = account
        .desktop_profile_dir
        .as_deref()
        .and_then(|value| normalize_non_empty(Some(value)))
        .map(PathBuf::from);

    let (snapshot_dir, resolve_error) = match resolve_valid_desktop_profile_dir(account) {
        Ok(dir) => (Some(dir), None),
        Err(error) => {
            let export_dir = raw_profile_dir
                .as_ref()
                .filter(|dir| desktop_profile_has_auth_export(dir));
            if let Some(dir) = export_dir {
                (Some(dir.clone()), None)
            } else {
                (None, Some(error))
            }
        }
    };

    let local_profile_applied = snapshot_dir
        .as_deref()
        .map(|dir| apply_desktop_local_profile(account, dir))
        .unwrap_or(false);

    let mut silent_result = match snapshot_dir.as_deref() {
        Some(dir) => fetch_desktop_web_profile_silent(dir).await,
        None => Err(resolve_error
            .clone()
            .unwrap_or_else(|| "Tài khoản Claude thiếu bản chụp hồ sơ, hãy đăng nhập hoặc nhập lại.".to_string())),
    };

    let mut preferred_probe_dir = snapshot_dir.clone();
    let mut fallback_probe_dirs: Vec<PathBuf> = Vec::new();
    let needs_default_fallback = match &silent_result {
        Ok(profile) => desktop_web_profile_needs_hidden_probe(profile),
        Err(_) => true,
    };

    if needs_default_fallback {
        for candidate_dir in candidate_default_claude_desktop_user_data_dirs(snapshot_dir.as_deref())
        {
            if desktop_local_profile_conflicts_with_account(account, &candidate_dir) {
                continue;
            }
            if ensure_desktop_profile_logged_in(&candidate_dir).is_ok()
                || desktop_profile_has_auth_export(&candidate_dir)
            {
                fallback_probe_dirs.push(candidate_dir.clone());
            }

            if let Ok(export) = read_desktop_cookie_export_for_silent_refresh(&candidate_dir) {
                if let Ok(candidate_profile) =
                    fetch_desktop_web_profile_with_cookies(&export.cookies).await
                {
                    if !desktop_web_profile_matches_account_for_fallback(
                        account,
                        &candidate_profile,
                        is_current,
                    ) {
                        continue;
                    }
                    let should_adopt = match &silent_result {
                        Ok(current) => {
                            desktop_web_profile_is_better_for_refresh(&candidate_profile, current)
                        }
                        Err(_) => true,
                    };
                    if should_adopt {
                        logger::log_info(&format!(
                            "[Claude] Đã đọc thông tin từ thư mục Claude Desktop đang dùng: account_id={}, dir={}",
                            account_id,
                            candidate_dir.display()
                        ));
                        let done = !desktop_web_profile_needs_hidden_probe(&candidate_profile);
                        silent_result = Ok(candidate_profile);
                        preferred_probe_dir = Some(candidate_dir.clone());
                        if done {
                            break;
                        }
                    }
                }
            }
        }
    }

    if snapshot_dir.is_none() && silent_result.is_err() && fallback_probe_dirs.is_empty() {
        if let Some(error) = resolve_error {
            return Err(error);
        }
    }

    let account_snapshot = account.clone();
    let web_profile_result = resolve_desktop_web_profile_with_hidden_probe(
        &account_id,
        silent_result,
        || async move {
            probe_desktop_web_profile_hidden_with_cooldown_candidates(
                &account_snapshot,
                is_current,
                snapshot_dir.as_deref(),
                preferred_probe_dir.as_deref(),
                &fallback_probe_dirs,
            )
            .await
        },
    )
    .await;

    Ok((local_profile_applied, web_profile_result))
}

fn rewrite_desktop_cookies_with_exported_plaintext(
    profile_dir: &Path,
    export: &ClaudeDesktopAuthCookieExport,
) -> Result<(), String> {
    ensure_desktop_auth_export_logged_in(&export)?;
    let cookies_path = desktop_cookies_path(profile_dir);
    if !cookies_path.exists() {
        return Err(format!("Không có Cookies của Claude: {}", cookies_path.display()));
    }

    let conn = Connection::open_with_flags(
        &cookies_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| {
        format!(
            "Không mở được Cookies của Claude: path={}, error={}",
            cookies_path.display(),
            e
        )
    })?;
    let empty_encrypted_value: Vec<u8> = Vec::new();
    let mut updated_required_names = HashSet::new();
    let now_chromium = chromium_cookie_time_now();
    for cookie in export
        .cookies
        .iter()
        .filter(|cookie| !cookie.value.is_empty() && is_claude_cookie_domain(&cookie.domain))
    {
        let host_key = exported_cookie_host_key(cookie);
        let cookie_path = exported_cookie_path(cookie);
        let expires_utc = exported_cookie_expires_utc(cookie);
        let is_persistent = i64::from(expires_utc > 0);
        let is_secure = i64::from(cookie.secure);
        let is_httponly = i64::from(cookie.http_only);
        let samesite = exported_cookie_samesite(cookie);
        let source_type = exported_cookie_source_type(cookie);
        let updated_count = conn
            .execute(
                "update cookies set value = ?1, encrypted_value = ?2, expires_utc = ?3, \
                 is_secure = ?4, is_httponly = ?5, last_access_utc = ?6, \
                 has_expires = ?7, is_persistent = ?8, samesite = ?9, \
                 last_update_utc = ?10, source_type = ?11 \
                 where host_key = ?12 and name = ?13 and path = ?14",
                params![
                    cookie.value.as_str(),
                    empty_encrypted_value.as_slice(),
                    expires_utc,
                    is_secure,
                    is_httponly,
                    now_chromium,
                    is_persistent,
                    is_persistent,
                    samesite,
                    now_chromium,
                    source_type,
                    host_key.as_str(),
                    cookie.name.as_str(),
                    cookie_path
                ],
            )
            .map_err(|e| format!("Không ghi được cookie dạng thường của Claude: {}", e))?;
        if updated_count == 0 {
            conn.execute(
                "insert into cookies (
                    creation_utc, host_key, top_frame_site_key, name, value, encrypted_value,
                    path, expires_utc, is_secure, is_httponly, last_access_utc, has_expires,
                    is_persistent, priority, samesite, source_scheme, source_port,
                    last_update_utc, source_type, has_cross_site_ancestor
                ) values (
                    ?1, ?2, '', ?3, ?4, ?5,
                    ?6, ?7, ?8, ?9, ?10, ?11,
                    ?12, 1, ?13, 2, 443,
                    ?14, ?15, 1
                )
                on conflict(host_key, top_frame_site_key, has_cross_site_ancestor, name, path, source_scheme, source_port)
                do update set
                    value = excluded.value,
                    encrypted_value = excluded.encrypted_value,
                    expires_utc = excluded.expires_utc,
                    is_secure = excluded.is_secure,
                    is_httponly = excluded.is_httponly,
                    last_access_utc = excluded.last_access_utc,
                    has_expires = excluded.has_expires,
                    is_persistent = excluded.is_persistent,
                    samesite = excluded.samesite,
                    last_update_utc = excluded.last_update_utc,
                    source_type = excluded.source_type",
                params![
                    now_chromium,
                    host_key.as_str(),
                    cookie.name.as_str(),
                    cookie.value.as_str(),
                    empty_encrypted_value.as_slice(),
                    cookie_path,
                    expires_utc,
                    is_secure,
                    is_httponly,
                    now_chromium,
                    is_persistent,
                    is_persistent,
                    samesite,
                    now_chromium,
                    source_type
                ],
            )
            .map_err(|e| format!("Không ghi được cookie dạng thường của Claude: {}", e))?;
        }
        if CLAUDE_DESKTOP_REQUIRED_COOKIE_NAMES
            .iter()
            .any(|name| *name == cookie.name)
        {
            updated_required_names.insert(cookie.name.as_str());
        }
    }

    let missing_required_names = CLAUDE_DESKTOP_REQUIRED_COOKIE_NAMES
        .iter()
        .filter(|name| !updated_required_names.contains(**name))
        .copied()
        .collect::<Vec<_>>();
    if !missing_required_names.is_empty() {
        return Err(format!(
            "Ghi Cookies của Claude chưa đủ, còn thiếu: {}",
            missing_required_names.join(", ")
        ));
    }
    Ok(())
}

fn remove_path_if_exists(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|e| format!("Không đọc được thông tin đường dẫn: path={}, error={}", path.display(), e))?;
    if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .map_err(|e| format!("Không xoá được đường dẫn cũ: path={}, error={}", path.display(), e))
}

fn copy_path_overwrite(src: &Path, dst: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(src)
        .map_err(|e| format!("Không đọc được đường dẫn nguồn: path={}, error={}", src.display(), e))?;
    if metadata.is_dir() {
        remove_path_if_exists(dst)?;
        fs::create_dir_all(dst)
            .map_err(|e| format!("Không tạo được thư mục đích: path={}, error={}", dst.display(), e))?;
        for entry in fs::read_dir(src)
            .map_err(|e| format!("Không đọc được thư mục nguồn: path={}, error={}", src.display(), e))?
        {
            let entry = entry.map_err(|e| format!("Không đọc được mục trong thư mục: {}", e))?;
            let file_name = entry.file_name();
            if file_name == "LOCK" {
                continue;
            }
            copy_path_overwrite(&entry.path(), &dst.join(file_name))?;
        }
        return Ok(());
    }

    if metadata.is_file() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Không tạo được thư mục cha của đích: path={}, error={}", parent.display(), e)
            })?;
        }
        remove_path_if_exists(dst)?;
        crate::modules::profile_file_copy::copy_profile_file(src, dst).map_err(|e| {
            let error = format!(
                "Không chép được tệp: from={}, to={}, error={}",
                src.display(),
                dst.display(),
                e
            );
            logger::log_warn(&format!("[Claude Profile] {}", error));
            error
        })?;
    }
    Ok(())
}

fn copy_desktop_profile_snapshot(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("Không tạo được thư mục bản chụp Claude: {}", e))?;
    for item in CLAUDE_DESKTOP_PROFILE_ITEMS {
        let source = src.join(item);
        if !source.exists() {
            continue;
        }
        copy_path_overwrite(&source, &dst.join(item))?;
    }
    Ok(())
}

fn desktop_gateway_managed_config_ids() -> Result<BTreeSet<String>, String> {
    let mut ids = BTreeSet::new();
    for summary in load_index()?.accounts {
        if let Some(account) = load_account_file(&summary.id) {
            if account.auth_mode != ClaudeAuthMode::DesktopGateway {
                continue;
            }
            if let Some(id) = account.desktop_gateway_config_id {
                if uuid::Uuid::parse_str(&id).is_ok() {
                    ids.insert(id);
                }
            }
        }
    }
    Ok(ids)
}

fn remove_desktop_gateway_profile_config(target_dir: &Path) -> Result<(), String> {
    crate::modules::claude_desktop_gateway_config::remove_managed(
        &target_dir.join(CLAUDE_DESKTOP_CONFIG_LIBRARY_DIR),
        &[target_dir.join(CLAUDE_DESKTOP_CONFIG_FILE_NAME)],
        &desktop_gateway_managed_config_ids()?,
    )
}

fn write_desktop_gateway_config_library(
    account: &ClaudeAccount,
    config_library_dir: &Path,
    deployment_paths: &[PathBuf],
) -> Result<String, String> {
    let config_id = account
        .desktop_gateway_config_id
        .as_deref()
        .filter(|value| uuid::Uuid::parse_str(value).is_ok())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let mut known_ids = desktop_gateway_managed_config_ids()?;
    known_ids.insert(config_id.clone());
    crate::modules::claude_desktop_gateway_config::apply_account(
        config_library_dir,
        deployment_paths,
        &config_id,
        account,
        &known_ids,
    )?;
    Ok(config_id)
}

fn write_desktop_gateway_profile(account: &ClaudeAccount, target_dir: &Path) -> Result<(), String> {
    let config_id = write_desktop_gateway_config_library(
        account,
        &target_dir.join(CLAUDE_DESKTOP_CONFIG_LIBRARY_DIR),
        &[target_dir.join(CLAUDE_DESKTOP_CONFIG_FILE_NAME)],
    )?;
    validate_desktop_deployment_mode(&target_dir.join(CLAUDE_DESKTOP_CONFIG_FILE_NAME), "3p")?;
    validate_desktop_gateway_meta(
        &target_dir
            .join(CLAUDE_DESKTOP_CONFIG_LIBRARY_DIR)
            .join("_meta.json"),
        &config_id,
    )?;
    Ok(())
}

fn write_default_desktop_gateway_profile(account: &ClaudeAccount) -> Result<(), String> {
    let paths = get_default_claude_desktop_gateway_config_paths()?;
    let config_id = write_desktop_gateway_config_library(
        account,
        &paths.config_library_dir,
        &[
            paths.normal_config_path.clone(),
            paths.threep_config_path.clone(),
        ],
    )?;
    validate_desktop_deployment_mode(&paths.normal_config_path, "3p")?;
    validate_desktop_deployment_mode(&paths.threep_config_path, "3p")?;
    validate_desktop_gateway_meta(&paths.config_library_meta_path(), &config_id)?;
    logger::log_info(&format!(
        "[Claude Gateway] default profile applied: account_id={}, config_id={}, normal_config={}, threep_config={}, config_library={}",
        account.id,
        config_id,
        paths.normal_config_path.display(),
        paths.threep_config_path.display(),
        paths.config_library_dir.display()
    ));
    Ok(())
}

fn restore_default_desktop_gateway_official_config() -> Result<(), String> {
    let paths = get_default_claude_desktop_gateway_config_paths()?;
    crate::modules::claude_desktop_gateway_config::remove_managed(
        &paths.config_library_dir,
        &[
            paths.normal_config_path.clone(),
            paths.threep_config_path.clone(),
        ],
        &desktop_gateway_managed_config_ids()?,
    )?;
    validate_desktop_deployment_mode(&paths.normal_config_path, "1p")?;
    validate_desktop_deployment_mode(&paths.threep_config_path, "1p")?;
    Ok(())
}

pub fn restore_desktop_account_to_profile(
    account_id: &str,
    target_dir: &Path,
    backup_existing: bool,
) -> Result<(), String> {
    let account = load_account(account_id).ok_or_else(|| "Tài khoản Claude không tồn tại".to_string())?;
    if account.auth_mode != ClaudeAuthMode::DesktopOAuth {
        return Err("Tài khoản được gắn không phải tài khoản đăng nhập Claude nên không ghi được vào hồ sơ Claude.".to_string());
    }
    let snapshot_dir = account
        .desktop_profile_dir
        .as_deref()
        .and_then(|value| normalize_non_empty(Some(value)))
        .map(PathBuf::from)
        .ok_or_else(|| "Tài khoản Claude thiếu bản chụp hồ sơ".to_string())?;

    if backup_existing {
        let _backup_dir = backup_current_desktop_profile(target_dir)?;
    }
    remove_desktop_gateway_profile_config(target_dir)?;
    restore_desktop_profile_snapshot(&snapshot_dir, target_dir, account.account_uuid.as_deref())?;
    remove_desktop_gateway_profile_config(target_dir)?;

    let mut updated = account.clone();
    updated.last_used = now_ts_ms();
    save_account_and_index(updated)?;
    Ok(())
}

pub fn restore_desktop_gateway_account_to_profile(
    account_id: &str,
    target_dir: &Path,
    backup_existing: bool,
) -> Result<(), String> {
    let account = load_account(account_id).ok_or_else(|| "Tài khoản Claude không tồn tại".to_string())?;
    if account.auth_mode != ClaudeAuthMode::DesktopGateway {
        return Err("Tài khoản được gắn không phải loại Claude Gateway.".to_string());
    }
    if backup_existing {
        let _backup_dir = backup_current_desktop_profile(target_dir)?;
    }
    write_desktop_gateway_profile(&account, target_dir)?;

    let mut updated = account.clone();
    updated.last_used = now_ts_ms();
    save_account_and_index(updated)?;
    Ok(())
}

fn backup_current_desktop_profile(target_dir: &Path) -> Result<Option<PathBuf>, String> {
    if !target_dir.exists() {
        return Ok(None);
    }
    ensure_desktop_profile_ready_for_backup(target_dir)?;
    let backup_dir = crate::modules::backup_storage::behavior_backup_dir(
        "claude",
        &crate::modules::backup_storage::scope_for_path(target_dir),
        &format!("{}", now_ts_ms()),
    )?;
    if let Err(error) = copy_desktop_profile_snapshot(target_dir, &backup_dir) {
        // The files can be locked again during the backup; give a readable reason instead of the raw OS error.
        if let Some((path, locked_error)) = find_locked_desktop_profile_path(target_dir) {
            return Err(format!(
                "Claude đang chạy hoặc tệp đăng nhập đang được dùng nên chưa sao lưu được tài khoản hiện tại. Hãy thoát hẳn Claude Desktop rồi thử lại: file={}, error={}, copy_error={}",
                path.display(),
                locked_error,
                error
            ));
        }
        return Err(error);
    }
    let _ = crate::modules::backup_storage::prune_behavior_backups(
        "claude",
        &crate::modules::backup_storage::scope_for_path(target_dir),
    );
    Ok(Some(backup_dir))
}

/// Files Chromium locks exclusively, which tell best whether Claude Desktop has really quit.
///
/// Only small SQLite / LevelDB files; the snapshot copies whole folders.
const CLAUDE_DESKTOP_LOCK_SENSITIVE_PATHS: &[&str] = &[
    "Network/Cookies",
    "Network/Cookies-journal",
    "Cookies",
    "Cookies-journal",
    "Local Storage/leveldb/LOCK",
    "Session Storage/LOCK",
];

/// Probe the lock by copying exactly like the backup does: only a finished copy counts as free.
///
/// `File::open` would mislead, because Chromium allows shared reads on Windows while `CopyFileEx` fails.
fn find_locked_desktop_profile_path(target_dir: &Path) -> Option<(PathBuf, String)> {
    for (index, relative) in CLAUDE_DESKTOP_LOCK_SENSITIVE_PATHS.iter().enumerate() {
        let source = target_dir.join(relative);
        if !source.is_file() {
            continue;
        }
        let probe_path = std::env::temp_dir().join(format!(
            "cockpit-claude-profile-probe-{}-{}-{}",
            std::process::id(),
            now_ts_ms(),
            index
        ));
        let result = crate::modules::profile_file_copy::copy_profile_file(&source, &probe_path);
        let _ = fs::remove_file(&probe_path);
        if let Err(error) = result {
            return Some((source, error.to_string()));
        }
    }
    None
}

fn wait_for_desktop_profile_release(target_dir: &Path, attempts: usize, interval_ms: u64) -> bool {
    for _ in 0..attempts {
        if find_locked_desktop_profile_path(target_dir).is_none() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(interval_ms));
    }
    find_locked_desktop_profile_path(target_dir).is_none()
}

/// Make sure Claude Desktop has let go of its sign-in files before the backup.
///
/// Process detection easily misses the Store / MSIX child holding `Network\Cookies`, and the backup would abort the
/// whole switch with `os error 32`. Probe the files, end the processes found by package path if needed and probe
/// again; if still locked, tell the user to quit Claude.
fn ensure_desktop_profile_ready_for_backup(target_dir: &Path) -> Result<(), String> {
    let Some(locked) = find_locked_desktop_profile_path(target_dir) else {
        return Ok(());
    };
    logger::log_warn(&format!(
        "[Claude] Tệp đăng nhập đang được dùng khi sao lưu: file={}, error={}",
        locked.0.display(),
        locked.1
    ));

    match crate::modules::claude_instance::force_close_windows_claude_desktop_processes(8) {
        Ok(count) if count > 0 => logger::log_info(&format!(
            "[Claude] Đã đóng Claude Desktop bản Store vì còn giữ tệp đăng nhập: count={}",
            count
        )),
        Ok(_) => {}
        Err(error) => logger::log_warn(&format!(
            "[Claude] Không đóng được Claude Desktop bản Store: {}",
            error
        )),
    }

    // A closing process frees its handles within a few hundred ms; the stronger Windows fallback already ran.
    if wait_for_desktop_profile_release(target_dir, 8, 250) {
        return Ok(());
    }

    let (path, error) = find_locked_desktop_profile_path(target_dir).unwrap_or(locked);
    Err(format!(
        "Claude đang chạy hoặc tệp đăng nhập đang được dùng nên chưa sao lưu được tài khoản hiện tại. Hãy thoát hẳn Claude Desktop rồi thử lại: file={}, error={}",
        path.display(),
        error
    ))
}

fn get_desktop_auth_resource_dir() -> Option<PathBuf> {
    crate::get_app_handle()
        .and_then(|app| app.path().resource_dir().ok())
        .or_else(|| {
            std::env::current_dir()
                .ok()
                .map(|dir| dir.join("src-tauri").join("resources"))
        })
        .filter(|path| path.exists())
}

fn find_desktop_auth_helper_script() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(resource_dir) = get_desktop_auth_resource_dir() {
        candidates.push(resource_dir.join(CLAUDE_DESKTOP_AUTH_HELPER_SCRIPT));
    }
    if let Ok(current_dir) = std::env::current_dir() {
        candidates.push(current_dir.join(CLAUDE_DESKTOP_AUTH_HELPER_SCRIPT));
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut current = exe.parent();
        while let Some(dir) = current {
            candidates.push(dir.join(CLAUDE_DESKTOP_AUTH_HELPER_SCRIPT));
            current = dir.parent();
        }
    }
    candidates
        .into_iter()
        .find(|path| path.exists())
        .ok_or_else(|| {
            format!(
                "Không tìm thấy script helper đăng nhập Claude, hãy kiểm tra {} có tồn tại không.",
                CLAUDE_DESKTOP_AUTH_HELPER_SCRIPT
            )
        })
}

#[derive(Debug, Clone)]
struct ElectronRuntimeAsset {
    platform_key: &'static str,
    file_name: &'static str,
    sha256: &'static str,
    executable_relative: &'static str,
}

#[derive(Clone)]
struct ClaudeDesktopLoginProgressContext {
    app: AppHandle,
    progress_id: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ClaudeDesktopLoginProgressPayload {
    progress_id: String,
    phase: String,
    percent: Option<f64>,
    downloaded_bytes: Option<u64>,
    total_bytes: Option<u64>,
}

fn emit_desktop_login_progress(
    context: Option<&ClaudeDesktopLoginProgressContext>,
    phase: &str,
    percent: Option<f64>,
    downloaded_bytes: Option<u64>,
    total_bytes: Option<u64>,
) {
    let Some(context) = context else {
        return;
    };
    let payload = ClaudeDesktopLoginProgressPayload {
        progress_id: context.progress_id.clone(),
        phase: phase.to_string(),
        percent: percent.map(|value| value.clamp(0.0, 100.0)),
        downloaded_bytes,
        total_bytes,
    };
    let _ = context
        .app
        .emit(CLAUDE_DESKTOP_LOGIN_PROGRESS_EVENT, payload);
}

fn electron_runtime_asset_for_current_platform() -> Result<ElectronRuntimeAsset, String> {
    let arch = std::env::consts::ARCH;

    match arch {
        "x86_64" => Ok(ElectronRuntimeAsset {
            platform_key: "win32-x64",
            file_name: "electron-v42.4.0-win32-x64.zip",
            sha256: "ffc056685b4a769d7977ef3d58bdc332446d081f025ee074d77b498d2962e2cd",
            executable_relative: "electron.exe",
        }),
        "aarch64" => Ok(ElectronRuntimeAsset {
            platform_key: "win32-arm64",
            file_name: "electron-v42.4.0-win32-arm64.zip",
            sha256: "5d576f908c9e88209dfe8a17f7e84c4949288c2ef611637c301d562bc8d08d61",
            executable_relative: "electron.exe",
        }),
        _ => Err(format!(
            "Loại máy Windows này chưa hỗ trợ tự tải Electron: {}",
            arch
        )),
    }
}

fn electron_runtime_root_dir() -> Result<PathBuf, String> {
    Ok(get_data_dir()?
        .join(CLAUDE_DESKTOP_ELECTRON_RUNTIME_DIR)
        .join(CLAUDE_DESKTOP_ELECTRON_VERSION))
}

fn remove_desktop_login_component_dirs(data_dir: &Path) -> Result<(), String> {
    let runtime_root = data_dir.join(CLAUDE_DESKTOP_ELECTRON_RUNTIME_DIR);
    let login_root = data_dir.join(CLAUDE_DESKTOP_LOGIN_DIR);
    remove_path_if_exists(&runtime_root)?;
    remove_path_if_exists(&login_root)?;
    Ok(())
}

fn desktop_login_component_dir_size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if metadata.is_file() {
        return metadata.len();
    }
    if !metadata.is_dir() {
        return 0;
    }
    fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| desktop_login_component_dir_size(&entry.path()))
                .sum()
        })
        .unwrap_or(0)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ClaudeDesktopLoginComponentStorageInfo {
    pub size_bytes: u64,
}

pub fn desktop_login_component_storage_info(
) -> Result<ClaudeDesktopLoginComponentStorageInfo, String> {
    let data_dir = get_data_dir()?;
    Ok(ClaudeDesktopLoginComponentStorageInfo {
        size_bytes: desktop_login_component_dir_size(
            &data_dir.join(CLAUDE_DESKTOP_ELECTRON_RUNTIME_DIR),
        )
        .saturating_add(desktop_login_component_dir_size(
            &data_dir.join(CLAUDE_DESKTOP_LOGIN_DIR),
        )),
    })
}

pub fn uninstall_desktop_login_component() -> Result<(), String> {
    let _guard = CLAUDE_DESKTOP_ELECTRON_RUNTIME_LOCK
        .lock()
        .map_err(|_| "Khoá tải thành phần Electron bị hỏng".to_string())?;
    cancel_desktop_login(None)?;
    let data_dir = get_data_dir()?;
    remove_desktop_login_component_dirs(&data_dir)?;
    logger::log_info(&format!(
        "[Claude Auth] Đã gỡ thành phần đăng nhập trên máy và dọn hồ sơ tạm: data_dir={}",
        data_dir.display()
    ));
    Ok(())
}

fn electron_runtime_download_url(asset: &ElectronRuntimeAsset) -> String {
    format!(
        "https://github.com/electron/electron/releases/download/v{}/{}",
        CLAUDE_DESKTOP_ELECTRON_VERSION, asset.file_name
    )
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("Không đọc được tệp thành phần Electron: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 256];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("Không đọc được tệp thành phần Electron: {}", e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    Ok(hex_encode(&digest))
}

fn verify_cached_electron_zip(asset: &ElectronRuntimeAsset, zip_path: &Path) -> bool {
    if !zip_path.exists() {
        return false;
    }
    match sha256_file_hex(zip_path) {
        Ok(actual) if actual.eq_ignore_ascii_case(asset.sha256) => true,
        Ok(actual) => {
            logger::log_warn(&format!(
                "[Claude Auth] Thành phần Electron đã lưu không khớp, sẽ tải lại: path={}, expected={}, actual={}",
                zip_path.display(),
                asset.sha256,
                actual
            ));
            let _ = fs::remove_file(zip_path);
            false
        }
        Err(error) => {
            logger::log_warn(&format!(
                "[Claude Auth] Không đọc được thành phần Electron đã lưu, sẽ tải lại: path={}, error={}",
                zip_path.display(),
                error
            ));
            let _ = fs::remove_file(zip_path);
            false
        }
    }
}

fn download_electron_runtime_zip(
    asset: &ElectronRuntimeAsset,
    zip_path: &Path,
    progress: Option<&ClaudeDesktopLoginProgressContext>,
) -> Result<(), String> {
    emit_desktop_login_progress(progress, "check-cache", Some(10.0), None, None);
    if verify_cached_electron_zip(asset, zip_path) {
        emit_desktop_login_progress(progress, "cached", Some(82.0), None, None);
        return Ok(());
    }

    if let Some(parent) = zip_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục lưu thành phần Electron: {}", e))?;
    }

    let url = electron_runtime_download_url(asset);
    emit_desktop_login_progress(progress, "download-start", Some(12.0), Some(0), None);
    logger::log_info(&format!(
        "[Claude Auth] Bắt đầu tải thành phần Electron: url={}, target={}",
        url,
        zip_path.display()
    ));

    let client = reqwest::blocking::Client::builder()
        .user_agent("Cockpit-Tools")
        .timeout(Duration::from_secs(15 * 60))
        .build()
        .map_err(|e| format!("Không tạo được kết nối tải thành phần Electron: {}", e))?;
    let mut response = client
        .get(&url)
        .send()
        .map_err(|e| format!("Không tải được thành phần Electron: {}", e))?;
    if !response.status().is_success() {
        return Err(format!(
            "Không tải được thành phần Electron: HTTP {} ({})",
            response.status(),
            url
        ));
    }
    let total_bytes = response.content_length();

    let temp_path = zip_path.with_extension("zip.part");
    let mut temp_file = File::create(&temp_path)
        .map_err(|e| format!("Không tạo được tệp tạm của thành phần Electron: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 1024 * 256];
    let mut downloaded: u64 = 0;
    let mut last_progress_emit = Instant::now();
    let mut last_progress_bytes = 0u64;
    const MAX_ELECTRON_RUNTIME_DOWNLOAD_BYTES: u64 = 350 * 1024 * 1024;
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|e| format!("Không đọc được dữ liệu tải thành phần Electron: {}", e))?;
        if read == 0 {
            break;
        }
        downloaded += read as u64;
        if downloaded > MAX_ELECTRON_RUNTIME_DOWNLOAD_BYTES {
            let _ = fs::remove_file(&temp_path);
            return Err("Thành phần Electron tải về lớn hơn dự kiến, đã dừng.".to_string());
        }
        hasher.update(&buffer[..read]);
        temp_file
            .write_all(&buffer[..read])
            .map_err(|e| format!("Không ghi được tệp tạm của thành phần Electron: {}", e))?;
        let should_emit = downloaded.saturating_sub(last_progress_bytes) >= 1024 * 1024
            || last_progress_emit.elapsed() >= Duration::from_millis(500);
        if should_emit {
            let percent = total_bytes
                .filter(|total| *total > 0)
                .map(|total| 15.0 + ((downloaded as f64 / total as f64).min(1.0) * 50.0));
            emit_desktop_login_progress(
                progress,
                "downloading",
                percent,
                Some(downloaded),
                total_bytes,
            );
            last_progress_emit = Instant::now();
            last_progress_bytes = downloaded;
        }
    }
    emit_desktop_login_progress(
        progress,
        "downloaded",
        Some(65.0),
        Some(downloaded),
        total_bytes,
    );
    temp_file
        .sync_all()
        .map_err(|e| format!("Không đẩy được tệp tạm của thành phần Electron xuống ổ đĩa: {}", e))?;
    drop(temp_file);

    emit_desktop_login_progress(
        progress,
        "verify",
        Some(68.0),
        Some(downloaded),
        total_bytes,
    );
    let actual = hex_encode(&hasher.finalize());
    if !actual.eq_ignore_ascii_case(asset.sha256) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "Thành phần Electron không khớp: expected={}, actual={}",
            asset.sha256, actual
        ));
    }

    if zip_path.exists() {
        let _ = fs::remove_file(zip_path);
    }
    fs::rename(&temp_path, zip_path)
        .map_err(|e| format!("Không lưu được thành phần Electron: {}", e))?;
    logger::log_info(&format!(
        "[Claude Auth] Đã tải xong thành phần Electron: path={}, bytes={}",
        zip_path.display(),
        downloaded
    ));
    Ok(())
}

fn missing_electron_runtime_file(asset: &ElectronRuntimeAsset, runtime_dir: &Path) -> Option<PathBuf> {
    let executable = runtime_dir.join(asset.executable_relative);
    if !executable.is_file() {
        return Some(executable);
    }
    None
}

fn extract_electron_runtime_zip(
    asset: &ElectronRuntimeAsset,
    zip_path: &Path,
    runtime_dir: &Path,
    progress: Option<&ClaudeDesktopLoginProgressContext>,
) -> Result<(), String> {
    emit_desktop_login_progress(progress, "extract", Some(74.0), None, None);
    let parent = runtime_dir
        .parent()
        .ok_or_else(|| format!("Không xác định được thư mục thành phần Electron: {}", runtime_dir.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("Không tạo được thư mục thành phần Electron: {}", e))?;
    let staging_dir = parent.join(format!(
        ".{}.extracting.{}",
        asset.platform_key,
        std::process::id()
    ));
    let _ = remove_path_if_exists(&staging_dir);
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Không tạo được thư mục giải nén thành phần Electron: {}", e))?;

    let archive_file =
        File::open(zip_path).map_err(|e| format!("Không mở được gói nén thành phần Electron: {}", e))?;
    let mut archive = zip::ZipArchive::new(archive_file)
        .map_err(|e| format!("Gói nén thành phần Electron bị hỏng: {}", e))?;
    archive
        .extract(&staging_dir)
        .map_err(|e| format!("Không giải nén được thành phần Electron: {}", e))?;

    if let Some(missing) = missing_electron_runtime_file(asset, &staging_dir) {
        let _ = remove_path_if_exists(&staging_dir);
        return Err(format!(
            "Thành phần Electron sau giải nén bị thiếu tệp: {}",
            missing.display()
        ));
    }

    if runtime_dir.exists() {
        remove_path_if_exists(runtime_dir)?;
    }
    fs::rename(&staging_dir, runtime_dir)
        .map_err(|e| format!("Không lưu được thư mục giải nén thành phần Electron: {}", e))?;
    emit_desktop_login_progress(progress, "runtime-ready", Some(86.0), None, None);
    Ok(())
}

fn ensure_downloaded_electron_runtime(
    progress: Option<&ClaudeDesktopLoginProgressContext>,
) -> Result<PathBuf, String> {
    let _guard = CLAUDE_DESKTOP_ELECTRON_RUNTIME_LOCK
        .lock()
        .map_err(|_| "Khoá tải thành phần Electron bị hỏng".to_string())?;
    emit_desktop_login_progress(progress, "resolve-runtime", Some(6.0), None, None);
    let asset = electron_runtime_asset_for_current_platform()?;
    ensure_electron_runtime_in_root(&asset, &electron_runtime_root_dir()?, progress)
}

fn ensure_electron_runtime_in_root(
    asset: &ElectronRuntimeAsset,
    root: &Path,
    progress: Option<&ClaudeDesktopLoginProgressContext>,
) -> Result<PathBuf, String> {
    let runtime_dir = root.join(asset.platform_key);
    let executable = runtime_dir.join(asset.executable_relative);
    if missing_electron_runtime_file(asset, &runtime_dir).is_none() {
        logger::log_info(&format!(
            "[Claude Auth] Dùng thành phần Electron đã lưu sẵn: {}",
            executable.display()
        ));
        emit_desktop_login_progress(progress, "cached", Some(86.0), None, None);
        return Ok(executable);
    }

    let zip_path = root.join(asset.file_name);
    download_electron_runtime_zip(asset, &zip_path, progress)?;
    extract_electron_runtime_zip(asset, &zip_path, &runtime_dir, progress)?;
    logger::log_info(&format!(
        "[Claude Auth] Thành phần Electron đã sẵn sàng: {}",
        executable.display()
    ));
    Ok(executable)
}

fn find_electron_executable_for_desktop_auth(
    progress: Option<&ClaudeDesktopLoginProgressContext>,
) -> Result<PathBuf, String> {
    emit_desktop_login_progress(progress, "resolve-runtime", Some(3.0), None, None);
    if let Ok(value) = std::env::var("CLAUDE_DESKTOP_AUTH_ELECTRON") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.exists() {
                emit_desktop_login_progress(progress, "cached", Some(86.0), None, None);
                return Ok(path);
            }
        }
    }

    let mut candidates = Vec::new();
    if let Ok(current_dir) = std::env::current_dir() {
        candidates.extend(electron_node_modules_executable_candidates(&current_dir));
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut current = exe.parent();
        while let Some(dir) = current {
            candidates.extend(electron_node_modules_executable_candidates(dir));
            current = dir.parent();
        }
    }

    let checked = candidates
        .iter()
        .map(|path| {
            format!(
                "{} [{}]",
                path.display(),
                if path.exists() { "exists" } else { "missing" }
            )
        })
        .collect::<Vec<_>>()
        .join("; ");

    for path in candidates {
        if path.exists() {
            logger::log_info(&format!("[Claude Auth] Dùng Electron: {}", path.display()));
            emit_desktop_login_progress(progress, "cached", Some(86.0), None, None);
            return Ok(path);
        }
    }

    match ensure_downloaded_electron_runtime(progress) {
        Ok(path) => return Ok(path),
        Err(error) => {
            let checked_detail = if checked.is_empty() {
                "(không có đường dẫn nào trên máy)".to_string()
            } else {
                checked
            };
            return Err(format!(
                "Không tìm thấy Electron trên máy và không tự chuẩn bị được: {}. Đã kiểm tra: {}",
                error, checked_detail
            ));
        }
    }
}

fn electron_node_modules_executable_candidates(root: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let electron_pkg = root.join("node_modules").join("electron");
    let electron_bin = root.join("node_modules").join(".bin");

    candidates.push(electron_pkg.join("dist").join("electron.exe"));
    candidates.push(electron_bin.join("electron.exe"));
    candidates.push(electron_bin.join("electron.cmd"));

    candidates
}

#[cfg(test)]
fn test_electron_runtime_asset_for(os: &str, arch: &str) -> Option<ElectronRuntimeAsset> {
    match (os, arch) {
        ("windows", "x86_64") => Some(ElectronRuntimeAsset {
            platform_key: "win32-x64",
            file_name: "electron-v42.4.0-win32-x64.zip",
            sha256: "ffc056685b4a769d7977ef3d58bdc332446d081f025ee074d77b498d2962e2cd",
            executable_relative: "electron.exe",
        }),
        ("windows", "aarch64") => Some(ElectronRuntimeAsset {
            platform_key: "win32-arm64",
            file_name: "electron-v42.4.0-win32-arm64.zip",
            sha256: "5d576f908c9e88209dfe8a17f7e84c4949288c2ef611637c301d562bc8d08d61",
            executable_relative: "electron.exe",
        }),
        _ => None,
    }
}

#[cfg(test)]
mod desktop_profile_cookie_persist_tests {
    use super::*;

    #[test]
    fn persist_desktop_auth_export_writes_only_managed_profile_snapshots() {
        let root = std::env::temp_dir().join(format!(
            "cockpit-claude-cookie-export-{}",
            uuid::Uuid::new_v4()
        ));
        let managed = root.join(CLAUDE_DESKTOP_PROFILES_DIR).join("acct-1");
        let external = root.join("Claude").join("UserData");
        fs::create_dir_all(&managed).unwrap();
        fs::create_dir_all(&external).unwrap();

        let export = ClaudeDesktopAuthCookieExport {
            cookies: vec![ClaudeDesktopAuthCookie {
                name: "sessionKey".into(),
                value: "sk-ant-fixture".into(),
                domain: ".claude.ai".into(),
                path: "/".into(),
                secure: true,
                http_only: true,
                expiration_date: None,
                same_site: Some("lax".into()),
            }],
            web_profile: None,
        };

        assert!(desktop_profile_snapshot_dir_is_managed(&managed));
        assert!(!desktop_profile_snapshot_dir_is_managed(&external));
        assert!(persist_desktop_auth_export_to_profile(&managed, &export));
        assert!(desktop_auth_export_path(&managed).is_file());
        assert!(!persist_desktop_auth_export_to_profile(&external, &export));
        assert!(!desktop_auth_export_path(&external).exists());

        let _ = fs::remove_dir_all(&root);
    }
}
