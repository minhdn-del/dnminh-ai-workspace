// Accounts of different platforms with the same email stay apart, tested with a temporary library.
// Accounts of the removed Grok provider may still be on disk, and an OAuth sign-in must not overwrite them.
const REMOVED_PROVIDER_ID: &str = "codex_grok_isolation";

fn seed_isolation_provider(mixed: bool) -> CodexAccount {
    let mut account = CodexAccount::new_api_key(
        REMOVED_PROVIDER_ID.into(),
        "shared@example.com".into(),
        String::new(),
        CodexApiProviderMode::Custom,
        Some("https://removed.example.invalid/v1".into()),
        Some("grok".into()),
        Some("Grok".into()),
        vec!["grok-4.6".into()],
    );
    if mixed {
        account.auth_mode = crate::models::codex::CodexAuthMode::OAuth;
        account.tokens = make_codex_tokens(
            "shared@example.com",
            "acc-shared",
            "org-shared",
            "old",
            "rt-old",
        );
        account.account_id = Some("acc-shared".into());
        account.organization_id = Some("org-shared".into());
    }
    save_account(&account).unwrap();
    save_account_index(&build_test_account_index(&account)).unwrap();
    account
}

#[test]
fn identity_isolation_oauth_and_access_import_leave_removed_provider_unchanged() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    for mixed in [false, true] {
        let _env = TestEnvGuard::new("identity-isolation-import");
        let provider = seed_isolation_provider(mixed);
        let before = serde_json::to_value(load_account(&provider.id).unwrap()).unwrap();
        let tokens = make_codex_tokens(
            "shared@example.com",
            "acc-shared",
            "org-shared",
            "new",
            "rt-new",
        );
        // The access-token-only import runs first, so an account created by OAuth cannot hide a fault of that path.
        let imported = upsert_account_from_access_token_with_hints(
            tokens.access_token.clone(),
            CodexAccessTokenImportHints {
                email: Some("shared@example.com".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let authorized = upsert_account(tokens).unwrap();
        assert_eq!(imported.id, authorized.id);
        assert_eq!(
            authorized.id,
            build_account_storage_id("shared@example.com", Some("acc-shared"), Some("org-shared"),)
        );
        assert_ne!(authorized.id, provider.id);
        assert_eq!(
            serde_json::to_value(load_account(&provider.id).unwrap()).unwrap(),
            before
        );
        assert_eq!(load_account_index().accounts.len(), 2);
    }
}

#[test]
fn identity_isolation_reauth_of_mixed_record_preserves_original() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let _env = TestEnvGuard::new("identity-isolation-reauth");
    let provider = seed_isolation_provider(true);
    let before = serde_json::to_value(load_account(&provider.id).unwrap()).unwrap();
    let account = upsert_account_for_reauth(
        make_codex_tokens(
            "shared@example.com",
            "acc-shared",
            "org-shared",
            "reauth",
            "rt-new",
        ),
        &provider.id,
    )
    .unwrap();
    assert_ne!(account.id, provider.id);
    assert_eq!(
        serde_json::to_value(load_account(&provider.id).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        load_account_index().current_account_id.as_deref(),
        Some(provider.id.as_str())
    );
    assert_eq!(load_account_index().accounts.len(), 2);
}

#[test]
fn identity_isolation_all_email_fallbacks_exclude_provider_records() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let _env = TestEnvGuard::new("identity-isolation-fallbacks");
    let mut provider = seed_isolation_provider(false);
    // Reserved id, plain API key, and a reserved id that history turned into OAuth.
    for kind in 0..3 {
        provider.id = if kind == 1 {
            "other-provider".into()
        } else {
            REMOVED_PROVIDER_ID.into()
        };
        provider.auth_mode = if kind < 2 {
            crate::models::codex::CodexAuthMode::Apikey
        } else {
            crate::models::codex::CodexAuthMode::OAuth
        };
        for identity in [false, true] {
            provider.account_id = identity.then(|| "acc-shared".into());
            provider.organization_id = identity.then(|| "org-shared".into());
            save_account(&provider).unwrap();
            let index = build_test_account_index(&provider);
            for (account_id, org) in [
                (None, None),
                (Some("acc-shared"), None),
                (Some("acc-shared"), Some("org-shared")),
            ] {
                assert_eq!(
                    super::find_existing_account_id(&index, "SHARED@example.com", account_id, org,),
                    None,
                    "kind={kind}, identity={identity}"
                );
            }
        }
    }
}

#[test]
fn identity_isolation_removed_provider_does_not_make_legacy_oauth_ambiguous() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let _env = TestEnvGuard::new("identity-isolation-legacy");
    seed_isolation_provider(false);
    let legacy = CodexAccount::new(
        "legacy-oauth".into(),
        "shared@example.com".into(),
        make_codex_tokens("shared@example.com", "", "", "legacy", "rt-old"),
    );
    save_account(&legacy).unwrap();
    let mut index = super::read_saved_account_index().unwrap().unwrap();
    index
        .accounts
        .extend(build_test_account_index(&legacy).accounts);
    save_account_index(&index).unwrap();
    let account = upsert_account(make_codex_tokens(
        "shared@example.com",
        "acc-shared",
        "org-shared",
        "new",
        "rt-new",
    ))
    .unwrap();
    assert_eq!(account.id, legacy.id);
    assert_eq!(load_account_index().accounts.len(), 2);
}
