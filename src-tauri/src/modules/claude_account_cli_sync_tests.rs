use super::*;

fn credentials(access: &str, refresh: &str, expires_at: Option<i64>) -> Value {
    let mut value = json!({"claudeAiOauth": {"accessToken": access, "refreshToken": refresh}});
    if let Some(expiry) = expires_at {
        value["claudeAiOauth"]["expiresAt"] = json!(expiry);
    }
    value
}

#[test]
fn cli_sync_rejects_stale_cleared_and_incomplete_instance_tokens() {
    let saved = credentials("new", "new-refresh", Some(2000));
    for candidate in [
        credentials("old", "old-refresh", Some(1000)),
        credentials("", "", Some(3000)),
        credentials("old", "", Some(3000)),
        credentials("different", "different-refresh", Some(2000)),
        credentials("new", "new-refresh", Some(1000)),
        credentials("different", "different-refresh", None),
    ] {
        assert!(!should_sync_cli_oauth_credentials(Some(&saved), &candidate));
    }
}

#[test]
fn cli_sync_accepts_newer_cli_rotation_and_identical_credentials() {
    let saved = credentials("old", "old-refresh", Some(1000));
    let rotated = credentials("new", "new-refresh", Some(2000));
    assert!(should_sync_cli_oauth_credentials(Some(&saved), &rotated));
    assert!(should_sync_cli_oauth_credentials(Some(&rotated), &rotated));
    assert!(should_sync_cli_oauth_credentials(None, &rotated));
    let unknown_expiry = credentials("same", "same-refresh", None);
    assert!(should_sync_cli_oauth_credentials(
        Some(&unknown_expiry),
        &unknown_expiry
    ));
    assert!(!should_sync_cli_oauth_credentials(
        Some(&unknown_expiry),
        &credentials("different", "different-refresh", None)
    ));
}

#[test]
fn cli_sync_updates_only_oauth_fields_and_is_idempotent() {
    let saved = credentials("new", "new-refresh", Some(2000));
    let mut instance = credentials("old", "old-refresh", Some(1000));
    instance["otherCredential"] = json!({"token": "keep"});
    let merged = merge_newer_account_oauth_credentials(&saved, &instance).unwrap();
    assert_eq!(merged["claudeAiOauth"], saved["claudeAiOauth"]);
    assert_eq!(merged["otherCredential"], instance["otherCredential"]);
    assert!(merge_newer_account_oauth_credentials(&saved, &merged).is_none());
}

#[test]
fn cli_sync_does_not_replace_newer_ambiguous_or_logged_out_instances() {
    let saved = credentials("saved", "saved-refresh", Some(2000));
    for instance in [
        credentials("newer", "newer-refresh", Some(3000)),
        credentials("different", "different-refresh", Some(2000)),
        credentials("", "", Some(0)),
        json!({}),
        Value::Null,
    ] {
        assert!(merge_newer_account_oauth_credentials(&saved, &instance).is_none());
    }
    assert!(
        merge_newer_account_oauth_credentials(&credentials("saved", "", Some(3000)), &saved)
            .is_none()
    );
}

#[test]
fn cli_sync_requires_matching_account_and_organization() {
    let config = json!({"oauthAccount": {
        "accountUuid": "account-a", "emailAddress": "a@example.com", "organizationUuid": "org-a"
    }});
    let saved = derive_account_from_snapshots(
        credentials("saved", "saved-refresh", Some(2000)),
        config.clone(),
        None,
    )
    .unwrap();
    assert!(cli_config_matches_account(&saved, &config));
    let mut changed = config.clone();
    changed["oauthAccount"]["accountUuid"] = json!("account-b");
    assert!(!cli_config_matches_account(&saved, &changed));
    let mut changed = config;
    changed["oauthAccount"]["organizationUuid"] = json!("org-b");
    assert!(!cli_config_matches_account(&saved, &changed));
    assert!(!cli_config_matches_account(&saved, &json!({})));
}

#[test]
fn cli_sync_targets_only_bound_cli_instances_and_deduplicates_paths() {
    let store: crate::models::InstanceStore = serde_json::from_value(json!({
        "instances": [
            {"id": "cli-a", "name": "A", "userDataDir": "/a", "extraArgs": "",
             "bindAccountId": "a", "launchMode": "cli", "createdAt": 0},
            {"id": "cli-duplicate", "name": "Duplicate", "userDataDir": "/a", "extraArgs": "",
             "bindAccountId": "a", "launchMode": "cli", "createdAt": 0},
            {"id": "cli-b", "name": "B", "userDataDir": "/b", "extraArgs": "",
             "bindAccountId": "b", "launchMode": "cli", "createdAt": 0},
            {"id": "desktop-a", "name": "Desktop", "userDataDir": "/desktop", "extraArgs": "",
             "bindAccountId": "a", "launchMode": "app", "createdAt": 0}
        ],
        "defaultSettings": {"bindAccountId": "a", "launchMode": "cli"}
    }))
    .unwrap();
    let dirs = bound_cli_config_dirs(&store, "a", Some(PathBuf::from("/default")));
    assert_eq!(
        dirs,
        BTreeSet::from([PathBuf::from("/a"), PathBuf::from("/default")])
    );
}

#[test]
fn cli_sync_before_quota_refresh_adopts_rotation_only_from_still_bound_identity() {
    let _lock = crate::modules::test_support::env_lock().lock().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let previous = std::env::var_os("COCKPIT_TOOLS_TEST_DATA_DIR");
    struct RestoreEnv(Option<std::ffi::OsString>);
    impl Drop for RestoreEnv {
        fn drop(&mut self) {
            match &self.0 {
                Some(previous) => std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", previous),
                None => std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR"),
            }
        }
    }
    let _restore = RestoreEnv(previous);
    std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", temp.path());
    let dir = temp.path().join("cli");
    fs::create_dir(&dir).unwrap();
    let config_path = dir.join(CLAUDE_CODE_CONFIG_FILE);
    let config = json!({"oauthAccount":{
        "accountUuid":"quota-cli","emailAddress":"quota@example.com","organizationUuid":"org-a"
    }});
    fs::write(&config_path, config.to_string()).unwrap();
    let old = credentials("old", "old-refresh", Some(1000));
    let account = save_account_and_index(derive_account_from_snapshots(old.clone(), config.clone(), None).unwrap()).unwrap();
    let store: crate::models::InstanceStore = serde_json::from_value(json!({"instances":[{
        "id":"cli","name":"CLI","userDataDir":dir,"extraArgs":"","bindAccountId":account.id,
        "launchMode":"cli","createdAt":0
    }]})).unwrap();
    crate::modules::claude_instance::save_instance_store(&store).unwrap();
    let rotated = credentials("new", "new-refresh", Some(now_ts_ms() + 3_600_000));
    let mut other_org = config.clone();
    other_org["oauthAccount"]["organizationUuid"] = json!("org-b");
    assert!(sync_cli_account_from_config_dir(
        &account.id,
        &dir,
        CliCredentialSource::BoundInstance(None),
        |_| {
            fs::write(&config_path, other_org.to_string()).unwrap();
            Ok(rotated.clone())
        },
    )
    .unwrap()
    .is_none());
    assert_eq!(load_account(&account.id).unwrap().claude_credentials_raw, Some(old));
    fs::write(&config_path, config.to_string()).unwrap();
    let adopted = sync_cli_account_from_config_dir(
        &account.id,
        &dir,
        CliCredentialSource::BoundInstance(None),
        |_| Ok(rotated.clone()),
    )
    .unwrap()
    .unwrap();
    let saved = load_account(&account.id).unwrap().claude_credentials_raw.unwrap();
    assert_eq!(credentials_refresh_token(&saved), credentials_refresh_token(&rotated));
    assert!(!token_is_expired(adopted.claude_credentials_raw.as_ref().unwrap()));

    let mut store = crate::modules::claude_instance::load_instance_store().unwrap();
    store.instances.clear();
    crate::modules::claude_instance::save_instance_store(&store).unwrap();
    let rotated_again = credentials("newer", "newer-refresh", Some(now_ts_ms() + 7_200_000));
    // An unbound default CLI signed in to another account is never read. One
    // holding this same account is covered by the tests further down.
    let mut stranger = config.clone();
    stranger["oauthAccount"]["accountUuid"] = json!("someone-else");
    fs::write(&config_path, stranger.to_string()).unwrap();
    let unbound = read_cli_oauth_before_refresh_blocking(&account.id, Some(dir.clone()), |_| {
        panic!("an unbound default CLI must not be read before refresh")
    })
    .unwrap();
    assert_eq!(unbound.claude_credentials_raw, Some(rotated.clone()));

    store.default_settings.bind_account_id = Some(account.id.clone());
    store.default_settings.launch_mode = crate::models::InstanceLaunchMode::App;
    crate::modules::claude_instance::save_instance_store(&store).unwrap();
    let app_mode = read_cli_oauth_before_refresh_blocking(&account.id, Some(dir.clone()), |_| {
        panic!("a default instance in app mode must not be read before refresh")
    })
    .unwrap();
    assert_eq!(app_mode.claude_credentials_raw, Some(rotated.clone()));

    store.default_settings.launch_mode = crate::models::InstanceLaunchMode::Cli;
    crate::modules::claude_instance::save_instance_store(&store).unwrap();
    fs::write(&config_path, other_org.to_string()).unwrap();
    let unchanged = read_cli_oauth_before_refresh_blocking(&account.id, Some(dir.clone()), |_| {
        panic!("a different organization must be rejected before reading credentials")
    })
    .unwrap();
    assert_eq!(unchanged.claude_credentials_raw, Some(rotated));
    fs::write(&config_path, config.to_string()).unwrap();
    let adopted = read_cli_oauth_before_refresh_blocking(&account.id, Some(dir), |_| {
        Ok(rotated_again.clone())
    })
    .unwrap();
    assert_eq!(adopted.claude_credentials_raw, Some(rotated_again));
}

#[test]
fn cli_sync_queue_coalesces_requests_and_allows_retry_after_completion() {
    let mut queue = CliCredentialSyncQueue::default();
    assert!(queue.enqueue("a"));
    assert!(!queue.enqueue("a"));
    assert!(!queue.enqueue("a"));
    assert!(queue.enqueue("b"));
    assert!(queue.finish_pass("a"));
    assert!(!queue.finish_pass("a"));
    assert!(!queue.finish_pass("b"));
    assert!(queue.accounts.is_empty());
    assert!(queue.enqueue("a"));
}

#[test]
fn oauth_result_merges_user_edits_and_rejects_reauthorization_or_deleted_accounts() {
    let _lock = crate::modules::test_support::env_lock().lock().unwrap();
    let dir = std::env::temp_dir().join(format!("claude-oauth-cas-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    let previous = std::env::var_os("COCKPIT_TOOLS_TEST_DATA_DIR");
    std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", &dir);
    let config =
        json!({"oauthAccount": {"accountUuid": "cas-account", "emailAddress": "cas@example.com"}});
    let original = derive_account_from_snapshots(
        credentials("original", "refresh-1", Some(1000)),
        config,
        None,
    )
    .unwrap();
    let original = save_account_and_index(original).unwrap();
    update_account_tags(&original.id, vec!["keep-new-tag".to_string()]).unwrap();
    update_account_note(&original.id, Some("keep-new-note")).unwrap();
    let rotated = credentials("rotated", "refresh-2", Some(2000));
    let saved = update_oauth_account_if_current(
        &original.id,
        &original.claude_credentials_raw,
        |current| {
            current.claude_credentials_raw = Some(rotated.clone());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(saved.tags, Some(vec!["keep-new-tag".to_string()]));
    assert_eq!(saved.account_note.as_deref(), Some("keep-new-note"));
    assert_eq!(saved.claude_credentials_raw, Some(rotated.clone()));

    // An older refresh or stale CLI snapshot completes after rotation.
    let result =
        update_oauth_account_if_current(&original.id, &original.claude_credentials_raw, |_| {
            panic!("stale OAuth result must not be applied")
        })
        .unwrap();
    assert_eq!(result.claude_credentials_raw, Some(rotated.clone()));

    // Usage requested with the old login cannot overwrite a new login/status.
    let mut reauthorized = saved.clone();
    reauthorized.claude_credentials_raw = Some(credentials("reauth", "refresh-3", Some(3000)));
    reauthorized.status = Some("new-login".to_string());
    let reauthorized = save_account_and_index(reauthorized).unwrap();
    let mut old_usage = saved;
    old_usage.claude_usage_raw = Some(json!({"stale": true}));
    let result = save_oauth_quota_result(&old_usage).unwrap();
    assert_eq!(
        result.claude_credentials_raw,
        reauthorized.claude_credentials_raw
    );
    assert_eq!(result.status.as_deref(), Some("new-login"));
    assert!(result.claude_usage_raw.is_none());

    remove_account(&original.id).unwrap();
    assert!(save_oauth_quota_result(&old_usage).is_err());
    assert!(!account_file_path(&original.id).unwrap().exists());
    assert!(!load_index()
        .unwrap()
        .accounts
        .iter()
        .any(|account| account.id == original.id));
    if let Some(value) = previous {
        std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", value);
    } else {
        std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quota_refresh_guard_deduplicates_and_releases_on_cancellation() {
    let id = format!("refresh-guard-{}", uuid::Uuid::new_v4());
    let first = ClaudeQuotaRefreshGuard::acquire(&id).unwrap();
    assert!(ClaudeQuotaRefreshGuard::acquire(&id).is_none());
    assert!(ClaudeQuotaRefreshGuard::acquire("another-account").is_some());
    drop(first);
    assert!(ClaudeQuotaRefreshGuard::acquire(&id).is_some());
}

/// Points the app's data folder at a temporary one until dropped.
struct TestDataDir(Option<std::ffi::OsString>);

impl TestDataDir {
    fn set(path: &Path) -> Self {
        let previous = std::env::var_os("COCKPIT_TOOLS_TEST_DATA_DIR");
        std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", path);
        Self(previous)
    }
}

impl Drop for TestDataDir {
    fn drop(&mut self) {
        match &self.0 {
            Some(previous) => std::env::set_var("COCKPIT_TOOLS_TEST_DATA_DIR", previous),
            None => std::env::remove_var("COCKPIT_TOOLS_TEST_DATA_DIR"),
        }
    }
}

fn shared_login_config() -> Value {
    json!({"oauthAccount": {
        "accountUuid": "shared-login", "emailAddress": "shared@example.com", "organizationUuid": "org-a"
    }})
}

fn no_bound_instances() {
    let store: crate::models::InstanceStore =
        serde_json::from_value(json!({"instances": []})).unwrap();
    crate::modules::claude_instance::save_instance_store(&store).unwrap();
}

#[test]
fn a_cli_directory_holds_an_account_only_by_the_same_account_id() {
    let config = shared_login_config();
    let account = derive_account_from_snapshots(
        credentials("saved", "saved-refresh", Some(2000)),
        config.clone(),
        None,
    )
    .unwrap();
    assert!(cli_config_holds_account(&account, &config));
    let mut upper = config.clone();
    upper["oauthAccount"]["accountUuid"] = json!("SHARED-LOGIN");
    assert!(cli_config_holds_account(&account, &upper));
    let mut stranger = config.clone();
    stranger["oauthAccount"]["accountUuid"] = json!("someone-else");
    assert!(!cli_config_holds_account(&account, &stranger));
    let mut other_org = config.clone();
    other_org["oauthAccount"]["organizationUuid"] = json!("org-b");
    assert!(!cli_config_holds_account(&account, &other_org));
    // The same email passes for a bound instance, but not for a directory nobody bound.
    let mut email_only = config;
    email_only["oauthAccount"]
        .as_object_mut()
        .unwrap()
        .remove("accountUuid");
    assert!(cli_config_matches_account(&account, &email_only));
    assert!(!cli_config_holds_account(&account, &email_only));
    assert!(!cli_config_holds_account(&account, &json!({})));
}

#[test]
fn the_default_cli_holding_the_same_account_is_adopted_before_a_refresh() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let _data = TestDataDir::set(temp.path());
    let dir = temp.path().join("home-claude");
    fs::create_dir(&dir).unwrap();
    let config_path = dir.join(CLAUDE_CODE_CONFIG_FILE);
    let config = shared_login_config();
    fs::write(&config_path, config.to_string()).unwrap();
    let old = credentials("old", "old-refresh", Some(1000));
    let account = save_account_and_index(
        derive_account_from_snapshots(old, config.clone(), None).unwrap(),
    )
    .unwrap();
    // Nothing is bound: the directory counts only because of the account it holds.
    no_bound_instances();

    // The terminal refreshed first. Its newer login is taken over instead of
    // spending a refresh token that no longer works.
    let rotated = credentials("new", "new-refresh", Some(now_ts_ms() + 3_600_000));
    let adopted =
        read_cli_oauth_before_refresh_blocking(&account.id, Some(dir.clone()), |_| {
            Ok(rotated.clone())
        })
        .unwrap();
    assert_eq!(adopted.claude_credentials_raw, Some(rotated.clone()));
    assert_eq!(
        load_account(&account.id).unwrap().claude_credentials_raw,
        Some(rotated.clone())
    );

    // The terminal now belongs to somebody else: it is not even read.
    let mut stranger = config;
    stranger["oauthAccount"]["accountUuid"] = json!("someone-else");
    fs::write(&config_path, stranger.to_string()).unwrap();
    let untouched =
        read_cli_oauth_before_refresh_blocking(&account.id, Some(dir.clone()), |_| {
            panic!("a default CLI of another account must not be read")
        })
        .unwrap();
    assert_eq!(untouched.claude_credentials_raw, Some(rotated));
}

// The macOS build keeps this login in the Keychain, which a test must not touch.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_refresh_in_the_store_reaches_the_default_cli_holding_the_same_account() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let temp = tempfile::tempdir().unwrap();
    let _data = TestDataDir::set(temp.path());
    let dir = temp.path().join("home-claude");
    fs::create_dir(&dir).unwrap();
    let config_path = dir.join(CLAUDE_CODE_CONFIG_FILE);
    let credentials_path = dir.join(CLAUDE_CODE_CREDENTIALS_FILE);
    let config = shared_login_config();
    fs::write(&config_path, config.to_string()).unwrap();
    // What "switch account" leaves behind: one login in both places.
    let copied = credentials("old", "old-refresh", Some(1000));
    let mut local = copied.clone();
    local["otherCredential"] = json!({"token": "keep"});
    fs::write(&credentials_path, local.to_string()).unwrap();
    let account = save_account_and_index(
        derive_account_from_snapshots(copied, config.clone(), None).unwrap(),
    )
    .unwrap();
    no_bound_instances();
    let read_local = || read_config_file(&credentials_path).unwrap().unwrap();

    // The app refreshed first. The rotation is written out, and only the OAuth part.
    let rotated = credentials("new", "new-refresh", Some(now_ts_ms() + 3_600_000));
    update_oauth_account_if_current(&account.id, &account.claude_credentials_raw, |current| {
        current.claude_credentials_raw = Some(rotated.clone());
        Ok(())
    })
    .unwrap();
    sync_account_oauth_to_cli_dirs(&account.id, Some(dir.clone())).unwrap();
    let written = read_local();
    assert_eq!(written["claudeAiOauth"], rotated["claudeAiOauth"]);
    assert_eq!(written["otherCredential"], local["otherCredential"]);

    // A leftover token that cannot renew itself is not a login to bring back.
    let leftover = json!({"claudeAiOauth": {"accessToken": "stale", "expiresAt": 1000}});
    fs::write(&credentials_path, leftover.to_string()).unwrap();
    sync_account_oauth_to_cli_dirs(&account.id, Some(dir.clone())).unwrap();
    assert_eq!(read_local(), leftover);

    // Another account in that directory is left alone.
    fs::write(&credentials_path, local.to_string()).unwrap();
    let mut stranger = config;
    stranger["oauthAccount"]["accountUuid"] = json!("someone-else");
    fs::write(&config_path, stranger.to_string()).unwrap();
    sync_account_oauth_to_cli_dirs(&account.id, Some(dir)).unwrap();
    assert_eq!(read_local(), local);
}

#[test]
fn a_token_is_renewed_once_under_five_minutes_remain() {
    let now = 1_000_000_000;
    let lasting = |ms: i64| credentials("access", "refresh", Some(now + ms));
    assert!(!token_expires_within_buffer(&lasting(5 * 60 * 1000 + 1), now));
    assert!(token_expires_within_buffer(&lasting(5 * 60 * 1000), now));
    assert!(token_expires_within_buffer(&lasting(60_000), now));
    assert!(token_expires_within_buffer(&lasting(-1), now));
    // No expiry named: the token is used as it is.
    assert!(!token_expires_within_buffer(
        &credentials("access", "refresh", None),
        now
    ));
}

#[test]
fn the_agent_hub_gets_a_token_or_a_reason_the_user_can_act_on() {
    let now = 1_000_000_000;
    assert_eq!(
        agent_hub_usable_token(&credentials("access", "refresh", Some(now + 1)), now),
        Ok("access".to_string())
    );
    assert_eq!(
        agent_hub_usable_token(&credentials("access", "", None), now),
        Ok("access".to_string())
    );
    // A setup token that ran out cannot be renewed, and an empty login has nothing to send.
    for unusable in [
        credentials("access", "", Some(now)),
        credentials("", "", Some(now + 1)),
        json!({}),
    ] {
        assert_eq!(
            agent_hub_usable_token(&unusable, now),
            Err(AgentHubLoginError::NeedsLogin)
        );
    }
    assert_eq!(
        agent_hub_refresh_failure("HTTP 400 Bad Request {\"error\":\"invalid_grant\"}"),
        AgentHubLoginError::NeedsLogin
    );
    assert_eq!(
        agent_hub_refresh_failure("HTTP 401 Unauthorized"),
        AgentHubLoginError::NeedsLogin
    );
    assert_eq!(
        agent_hub_refresh_failure("HTTP 503 Service Unavailable"),
        AgentHubLoginError::Retry
    );
    assert_eq!(
        agent_hub_refresh_failure("error sending request"),
        AgentHubLoginError::Retry
    );
    // Every reason says where to go next.
    for error in [
        AgentHubLoginError::Gone,
        AgentHubLoginError::NeedsLogin,
        AgentHubLoginError::Retry,
    ] {
        assert!(error.message().contains("trang tài khoản Claude"));
    }
}

#[test]
fn the_agent_hub_offers_only_logins_claude_code_accepts_with_the_default_first() {
    let account = |uuid: &str, refresh: &str| {
        derive_account_from_snapshots(
            credentials("access", refresh, Some(2000)),
            json!({"oauthAccount": {"accountUuid": uuid, "emailAddress": format!("{uuid}@example.com")}}),
            None,
        )
        .unwrap()
    };
    let oauth_a = account("a", "refresh-a");
    let oauth_b = account("b", "refresh-b");
    let setup = account("s", "");
    assert_eq!(setup.auth_mode, ClaudeAuthMode::SetupToken);
    let mut api_key = account("k", "refresh-k");
    api_key.auth_mode = ClaudeAuthMode::ApiKey;
    let mut desktop = account("d", "refresh-d");
    desktop.auth_mode = ClaudeAuthMode::DesktopOAuth;
    let mut gateway = account("g", "refresh-g");
    gateway.auth_mode = ClaudeAuthMode::DesktopGateway;
    let mut refused = account("x", "refresh-x");
    refused.quota_error = Some(ClaudeQuotaErrorInfo {
        code: Some("refresh_failed".to_string()),
        message: String::new(),
        timestamp: 0,
    });
    let store = [
        api_key.clone(),
        setup.clone(),
        refused.clone(),
        desktop,
        oauth_a.clone(),
        gateway,
        oauth_b.clone(),
    ];
    let ids = |rows: &[AgentHubClaudeAccount]| {
        rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>()
    };

    // Nothing marked current: the first OAuth login that still works leads,
    // and an API key or a Desktop login is never offered.
    let rows = agent_hub_account_rows(&store, None);
    assert_eq!(
        ids(&rows),
        vec![
            oauth_a.id.clone(),
            oauth_b.id.clone(),
            setup.id.clone(),
            refused.id.clone()
        ]
    );
    assert!(rows.iter().all(|row| !row.current));

    // The account the app marks as current comes first.
    let rows = agent_hub_account_rows(&store, Some(refused.id.as_str()));
    assert_eq!(
        ids(&rows),
        vec![
            refused.id.clone(),
            oauth_a.id.clone(),
            oauth_b.id.clone(),
            setup.id.clone()
        ]
    );
    assert!(rows[0].current && rows[1..].iter().all(|row| !row.current));

    // A current account of a kind that is not offered marks nothing.
    let rows = agent_hub_account_rows(&store, Some(api_key.id.as_str()));
    assert_eq!(rows[0].id, oauth_a.id);
    assert!(rows.iter().all(|row| !row.current));
    // An empty store leaves the computer's own login as the only choice.
    assert!(agent_hub_account_rows(&[], None).is_empty());

    // Only what may be shown leaves the store.
    assert_eq!(
        serde_json::to_value(&rows[0]).unwrap(),
        json!({"id": oauth_a.id, "email": "a@example.com", "plan": null, "current": false})
    );
}
