/// A local import must read the given profile folder, not always the default CODEX_HOME.
#[test]
fn import_from_local_at_reads_credentials_from_the_given_profile_dir() {
    let _lock = crate::modules::test_support::env_lock()
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let env = TestEnvGuard::new("codex-local-import-profile-dir-test");

    // The credentials exist only in the instance's own profile folder.
    let instance_dir = env.home_dir.join("instances").join("codex").join("work");
    std::fs::create_dir_all(&instance_dir).expect("create instance profile dir");
    std::fs::write(
        instance_dir.join("auth.json"),
        serde_json::json!({
            "auth_mode": "apikey",
            "OPENAI_API_KEY": "sk-instance-profile-key",
        })
        .to_string(),
    )
    .expect("write instance auth.json");

    let account =
        super::import_from_local_at(&instance_dir).expect("import account from instance profile");
    assert!(account.is_api_key_auth());
    assert_eq!(
        account.openai_api_key.as_deref(),
        Some("sk-instance-profile-key")
    );

    // The default CODEX_HOME has none: the error must name that folder, which proves the parameter decides.
    let default_home_error = super::import_from_local_at(&env.codex_home())
        .expect_err("default codex home has no importable credentials");
    assert!(default_home_error.contains(&env.codex_home().display().to_string()));
}
