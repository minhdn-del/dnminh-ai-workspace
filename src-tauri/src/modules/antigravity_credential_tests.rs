use super::{build_antigravity_credential_payload, write_antigravity_credential_payload};

#[test]
fn desktop_import_prefers_the_system_credential_and_uses_only_its_own_fallback() {
    use super::read_desktop_credential;

    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join(super::DESKTOP_FALLBACK_FILE);
    let token_json = |refresh| serde_json::json!({"token": {"refresh_token": refresh}}).to_string();
    assert!(read_desktop_credential(&fallback, || Ok(None)).unwrap().is_none());
    std::fs::write(&fallback, token_json("desktop-file")).unwrap();
    let system = super::parse_antigravity_system_credential(&token_json("desktop-system")).unwrap();
    assert_eq!(
        read_desktop_credential(&fallback, || Ok(Some(system))).unwrap().unwrap().refresh_token,
        "desktop-system"
    );
    assert_eq!(
        read_desktop_credential(&fallback, || Ok(None)).unwrap().unwrap().refresh_token,
        "desktop-file"
    );
    assert_eq!(
        read_desktop_credential(&fallback, || Err("locked".into())).unwrap_err(),
        "locked"
    );
}

#[test]
fn windows_credential_errors_distinguish_store_capacity_and_blob_limit() {
    use super::{validate_windows_credential_size, windows_credential_write_error};
    assert!(validate_windows_credential_size(2560).is_ok());
    assert_eq!(
        validate_windows_credential_size(2561).unwrap_err(),
        "ANTIGRAVITY_WINDOWS_CREDENTIAL_TOO_LARGE"
    );
    assert_eq!(
        windows_credential_write_error(std::io::Error::from_raw_os_error(8)),
        "ANTIGRAVITY_WINDOWS_CREDENTIAL_STORE_CAPACITY"
    );
    assert!(windows_credential_write_error(std::io::Error::from_raw_os_error(1783))
        .contains("1783"));
    assert!(windows_credential_write_error(std::io::Error::from_raw_os_error(5)).contains("5"));
}

fn account_with_id_token(id_token: Option<&str>) -> crate::models::Account {
    let mut token = crate::models::TokenData::new(
        "fixture-access".into(),
        "fixture-refresh".into(),
        3600,
        Some("fixture@example.com".into()),
        None,
        None,
    );
    token.expiry_timestamp = 1_800_000_000;
    token.id_token = id_token.map(str::to_owned);
    crate::models::Account::new(
        "fixture-account".into(),
        "fixture@example.com".into(),
        token,
    )
}

#[test]
fn standalone_payload_preserves_top_level_id_token_and_native_token_shape() {
    let payload =
        build_antigravity_credential_payload(&account_with_id_token(Some("fixture-id"))).unwrap();
    let value: serde_json::Value = serde_json::from_str(&payload).unwrap();
    assert_eq!(value["auth_method"], "consumer");
    assert_eq!(value["id_token"], "fixture-id");
    assert_eq!(value["token"]["access_token"], "fixture-access");
    assert_eq!(value["token"]["refresh_token"], "fixture-refresh");
    assert_eq!(value["token"]["token_type"], "Bearer");
    let expiry =
        chrono::DateTime::parse_from_rfc3339(value["token"]["expiry"].as_str().unwrap()).unwrap();
    assert_eq!(expiry.timestamp(), 1_800_000_000);

    let without_id = build_antigravity_credential_payload(&account_with_id_token(None)).unwrap();
    let without_id: serde_json::Value = serde_json::from_str(&without_id).unwrap();
    assert!(without_id.get("id_token").is_none());
}

#[test]
fn standalone_fallback_replaces_old_account_with_the_same_system_payload() {
    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join(".gemini/jetski-standalone-oauth-token");
    std::fs::create_dir_all(fallback.parent().unwrap()).unwrap();
    std::fs::write(&fallback, "old-account").unwrap();
    let unrelated_cli = dir.path().join(".gemini/oauth_creds.json");
    std::fs::write(&unrelated_cli, "unrelated-cli").unwrap();
    let payload =
        build_antigravity_credential_payload(&account_with_id_token(Some("fixture-id"))).unwrap();
    let mut system_payload = String::new();
    write_antigravity_credential_payload(&payload, &fallback, None, |value| {
        system_payload = value.to_string();
        Ok(())
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&fallback).unwrap(), system_payload);
    assert_eq!(system_payload, payload);
    assert_eq!(
        std::fs::read_to_string(&unrelated_cli).unwrap(),
        "unrelated-cli"
    );
    assert!(!fallback.with_extension("bak").exists());
}

#[test]
fn system_write_failure_keeps_the_previous_standalone_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join("jetski-standalone-oauth-token");
    std::fs::write(&fallback, "old-account").unwrap();
    let error = write_antigravity_credential_payload("new-account", &fallback, None, |_| {
        Err("system write failed".into())
    })
    .unwrap_err();
    assert_eq!(error, "system write failed");
    assert_eq!(std::fs::read_to_string(&fallback).unwrap(), "old-account");
}

#[test]
fn fallback_write_failure_reports_partial_switch_instead_of_success() {
    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join("jetski-standalone-oauth-token");
    std::fs::create_dir(&fallback).unwrap();
    let mut system_written = false;
    let error = write_antigravity_credential_payload("fixture-secret", &fallback, None, |_| {
        system_written = true;
        Ok(())
    })
    .unwrap_err();
    assert!(system_written);
    assert!(error.contains("Đã ghi thông tin đăng nhập vào hệ thống"));
    assert!(error.contains("hãy đổi tài khoản lại"));
    assert!(!error.contains("fixture-secret"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn desktop_switch_syncs_only_an_initialized_agy_session() {
    let dir = tempfile::tempdir().unwrap();
    let gemini = dir.path().join(".gemini");
    let fallback = gemini.join("jetski-standalone-oauth-token");
    let cli_dir = gemini.join("antigravity-cli");
    let payload = "fixture-payload";

    let cli_session = super::initialized_cli_session_path(&gemini).unwrap();
    assert!(cli_session.is_none());
    write_antigravity_credential_payload(payload, &fallback, cli_session.as_deref(), |_| Ok(()))
        .unwrap();
    assert!(!cli_dir.exists());

    std::fs::create_dir(&cli_dir).unwrap();
    let cli_session = super::initialized_cli_session_path(&gemini)
        .unwrap()
        .unwrap();
    assert_eq!(cli_session, cli_dir.join("antigravity-oauth-token"));
    std::fs::write(&cli_session, "old-session").unwrap();
    write_antigravity_credential_payload(payload, &fallback, Some(&cli_session), |system| {
        assert_eq!(system, payload);
        Ok(())
    })
    .unwrap();
    assert_eq!(std::fs::read_to_string(&cli_session).unwrap(), payload);
    assert_eq!(std::fs::read_to_string(&fallback).unwrap(), payload);
}

#[test]
fn explicit_cli_switch_creates_the_session_file_before_first_launch() {
    let dir = tempfile::tempdir().unwrap();
    let gemini = dir.path().join(".gemini");
    let fallback = gemini.join("jetski-standalone-oauth-token");
    let cli_session = super::cli_session_path(&gemini.join("antigravity-cli"));
    assert!(!cli_session.exists());
    write_antigravity_credential_payload("fixture-payload", &fallback, Some(&cli_session), |_| {
        Ok(())
    })
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(&cli_session).unwrap(),
        "fixture-payload"
    );
    assert_eq!(
        std::fs::read_to_string(&fallback).unwrap(),
        "fixture-payload"
    );
}

#[test]
fn agy_write_failure_reports_partial_switch() {
    let dir = tempfile::tempdir().unwrap();
    let fallback = dir.path().join("jetski-standalone-oauth-token");
    let cli_session = dir.path().join("antigravity-oauth-token");
    std::fs::create_dir(&cli_session).unwrap();
    let error = write_antigravity_credential_payload(
        "fixture-secret",
        &fallback,
        Some(&cli_session),
        |_| Ok(()),
    )
    .unwrap_err();
    assert!(error.starts_with("ANTIGRAVITY_SWITCH_STATE_SAVE_FAILED: agy: "));
    assert!(!error.contains("fixture-secret"));
    assert_eq!(
        std::fs::read_to_string(&fallback).unwrap(),
        "fixture-secret"
    );
}

