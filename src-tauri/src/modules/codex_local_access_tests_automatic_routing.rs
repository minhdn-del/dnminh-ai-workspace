// Automatic mixed routing: several candidates per model, mapping forks, excluded accounts, explicit routes.
fn automatic_routing_account(id: &str, wire_api: &str, models: &[&str]) -> CodexAccount {
    let mut account = CodexAccount::new_api_key(
        id.to_string(),
        format!("{id}@example.com"),
        format!("sk-{id}"),
        CodexApiProviderMode::Custom,
        Some("https://example.com/v1".to_string()),
        None,
        None,
        models.iter().map(|model| model.to_string()).collect(),
    );
    account.api_wire_api = Some(wire_api.to_string());
    account
}

fn automatic_routing_collection() -> CodexLocalAccessCollection {
    test_local_access_collection(Vec::new())
}

#[test]
fn automatic_routing_keeps_overlapping_candidates_and_scopes_native_models() {
    let collection = automatic_routing_collection();
    let accounts: HashMap<String, CodexAccount> = [
        automatic_routing_account("native", "responses", &["shared", "native-only"]),
        automatic_routing_account("chat-a", "chat_completions", &["shared", "vendor/model"]),
        automatic_routing_account("chat-b", "chat_completions", &["SHARED"]),
    ]
    .into_iter()
    .map(|account| (account.id.clone(), account))
    .collect();

    let routing = super::automatic_api_service_model_routing_value(
        &collection,
        &["native".into(), "chat-a".into(), "chat-b".into()],
        &accounts,
    );

    assert_eq!(routing["automatic"], json!(true));
    assert_eq!(routing["nativeModels"], json!(["shared", "native-only"]));
    let routes = routing["routes"].as_array().expect("routes array");
    assert_eq!(routes.len(), 2);
    assert_eq!(routes[0]["models"][0]["clientModel"], json!("shared"));
    assert_eq!(routes[1]["models"][0]["clientModel"], json!("SHARED"));

    let scoped =
        super::automatic_api_service_model_routing_value(&collection, &["chat-a".into()], &accounts);
    assert_eq!(scoped["nativeModels"], json!([]));
    assert_eq!(scoped["routes"].as_array().map(Vec::len), Some(1));
}

#[test]
fn automatic_routing_keeps_responses_native_when_only_vision_capabilities_exist() {
    let collection = automatic_routing_collection();
    let mut account = automatic_routing_account("responses", "responses", &["gpt-6-luna"]);
    account.api_model_vision_support = HashMap::from([("gpt-6-luna".to_string(), true)]);
    let accounts = HashMap::from([(account.id.clone(), account)]);

    let routing = super::automatic_api_service_model_routing_value(
        &collection,
        &["responses".into()],
        &accounts,
    );

    assert_eq!(routing["routes"], json!([]));
    assert_eq!(routing["nativeModels"], json!(["gpt-6-luna"]));
}

#[test]
fn automatic_routing_uses_responses_gateway_for_explicit_vision_target() {
    let collection = automatic_routing_collection();
    let mut account =
        automatic_routing_account("responses", "responses", &["text-model", "vision-model"]);
    account.api_vision_routing_model = Some("vision-model".to_string());
    let accounts = HashMap::from([(account.id.clone(), account)]);

    let routing = super::automatic_api_service_model_routing_value(
        &collection,
        &["responses".into()],
        &accounts,
    );

    assert_eq!(routing["nativeModels"], json!([]));
    assert_eq!(routing["routes"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        routing["routes"][0]["providerGateway"]["visionRoutingModel"],
        json!("vision-model")
    );
}

#[test]
fn automatic_routing_preserves_mapping_fork_and_model_exclusions() {
    let mut collection = automatic_routing_collection();
    // The account's list alone decides what is visible; the mapping only gives the upstream name.
    let mut account = automatic_routing_account("chat", "chat_completions", &["shared"]);
    account.api_model_mappings = vec![crate::models::codex::CodexApiModelMapping {
        client_model: "shared".into(),
        upstream_model: "vendor/real".into(),
    }];
    collection.model_aliases = vec![crate::models::codex_local_access::CodexLocalAccessModelAlias {
        source_model: "shared".into(),
        alias: "short".into(),
        fork: true,
    }];
    let accounts = HashMap::from([(account.id.clone(), account)]);

    let routing =
        super::automatic_api_service_model_routing_value(&collection, &["chat".into()], &accounts);
    assert_eq!(
        routing["routes"][0]["models"],
        json!([
            {"clientModel": "shared", "upstreamModel": "vendor/real"},
            {"clientModel": "short", "upstreamModel": "vendor/real"},
        ])
    );
    assert_eq!(
        routing["routes"][0]["providerGateway"]["upstreamModels"],
        json!(["vendor/real"])
    );

    collection.excluded_models = vec!["short".into()];
    collection.account_model_rules = vec![CodexLocalAccessAccountModelRule {
        account_id: "chat".into(),
        excluded_models: vec!["vendor/*".into()],
    }];
    let filtered =
        super::automatic_api_service_model_routing_value(&collection, &["chat".into()], &accounts);
    assert_eq!(filtered["routes"], json!([]));
}

#[test]
fn automatic_routing_is_runtime_only_and_preserves_explicit_instance_routes() {
    let collection = automatic_routing_collection();
    let accounts = HashMap::from([(
        "chat".to_string(),
        automatic_routing_account("chat", "chat_completions", &["deepseek-chat"]),
    )]);
    let explicit = json!({"accountIds": ["chat"], "modelRouting": {"routes": []}});
    let internal = json!({"accountIds": ["chat"], "internal": true});
    let mut values = vec![
        json!({"accountIds": ["chat"]}),
        explicit.clone(),
        internal.clone(),
    ];
    let saved = serde_json::to_value(&collection).expect("serialize collection");

    super::apply_automatic_api_service_model_routing(&mut values, &collection, &accounts);

    assert_eq!(values[0]["responsesWebsockets"], json!(false));
    assert_eq!(values[0]["modelRouting"]["automatic"], json!(true));
    assert_eq!(values[0]["modelRouting"]["nativeModels"], json!([]));
    assert_eq!(values[1], explicit);
    // An internal key goes to one account: native routing only, no provider candidates.
    assert_eq!(values[2]["modelRouting"]["routes"], json!([]));
    assert_eq!(values[2]["modelRouting"]["automatic"], json!(true));
    assert_eq!(values[2]["internal"], json!(true));
    assert_eq!(
        serde_json::to_value(&collection).expect("serialize collection"),
        saved
    );
}

/// The picker shows only GPT models of the official set; older ones can still be routed.
#[test]
fn automatic_routing_excludes_retired_builtin_models() {
    // Tests the pure function only: another test may have turned model management on.
    let trimmed = super::automatic_api_service_visible_model_ids_with_explicit_catalog(vec![
        "gpt-6-astra".into(),
        "gpt-6.1-terra".into(),
        "gpt-6-sol".into(),
        "gpt-6-luna".into(),
        "gpt-5.6-sol".into(),
        "gpt-5.4".into(),
        "gpt-5.4-mini".into(),
        "gpt-5.3-codex".into(),
        "gpt-5.3-codex-spark".into(),
        "gpt-image-2.5".into(),
        "codex-auto-review".into(),
        "gpt-reserve".into(),
        "deepseek-flash".into(),
        "deepseek-v4-pro".into(),
    ], &[]);
    assert_eq!(
        trimmed,
        vec![
            "gpt-6-astra",
            "gpt-6.1-terra",
            "gpt-6-sol",
            "gpt-6-luna",
            "gpt-5.6-sol",
            "gpt-image-2.5",
            "codex-auto-review",
            "gpt-reserve",
            "deepseek-flash",
            "deepseek-v4-pro"
        ]
    );

    let routable = super::api_service_routable_codex_model_ids();
    for history_model in ["gpt-5.4", "gpt-5.4-mini", "gpt-5.3-codex", "gpt-5.3-codex-spark"] {
        assert!(
            !routable.iter().any(|model| model.eq_ignore_ascii_case(history_model)),
            "old model {history_model} must not be added by built-in routing: {routable:?}"
        );
        assert!(
            !trimmed
                .iter()
                .any(|model| model.eq_ignore_ascii_case(history_model)),
            "old model {history_model} must not appear in the client list"
        );
    }
}

#[test]
fn automatic_routing_accepts_catalog_models_without_opening_unknown_gpt_names() {
    let future_id = "gpt-6.99-sol";
    let future_name = "GPT-6.99 Sol";
    let mut catalog = crate::modules::codex_model_catalog::snapshot().as_ref().clone();
    let mut future = catalog["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|model| model["slug"] == "gpt-6.1-sol")
        .unwrap()
        .clone();
    future["slug"] = json!(future_id);
    future["display_name"] = json!(future_name);
    future["visibility"] = json!("list");
    future["supported_in_api"] = json!(true);
    future["use_responses_lite"] = json!(true);
    catalog["models"].as_array_mut().unwrap().push(future);

    crate::modules::codex_model_catalog::with_test_catalog(catalog, || {
        let visible = super::automatic_api_service_visible_model_ids(vec![
            future_id.into(),
            "gpt-6.99-unlisted".into(),
            "gpt-5.4".into(),
            "deepseek-v4-pro".into(),
        ]);
        assert_eq!(visible, vec![future_id, "deepseek-v4-pro"]);
        assert!(super::api_service_routable_codex_model_ids()
            .iter()
            .any(|model| model == future_id));
        assert!(super::local_gateway_visible_gpt_model_definitions()
            .contains(&(future_id.into(), future_name.into())));
        let rendered = super::codex_protocol::build_codex_client_models_response(
            &[future_id.into()],
        );
        assert_eq!(rendered["models"][0]["display_name"], future_name);
        assert_eq!(rendered["models"][0]["context_window"],
            crate::modules::codex_model_catalog::snapshot()["models"]
                .as_array().unwrap().iter()
                .find(|model| model["slug"] == future_id).unwrap()["context_window"]);
    });
}

#[test]
fn configured_api_key_models_receive_catalog_thinking_without_changing_mapping() {
    let future_id = "gpt-6.99-sol";
    let mut catalog = crate::modules::codex_model_catalog::snapshot().as_ref().clone();
    let mut future = catalog["models"].as_array().unwrap().iter()
        .find(|model| model["slug"] == "gpt-6.1-sol").unwrap().clone();
    future["slug"] = json!(future_id);
    future["supported_reasoning_levels"] = json!([
        {"effort": "low", "description": "Low"},
        {"effort": "ultra", "description": "Ultra"}
    ]);
    catalog["models"].as_array_mut().unwrap().push(future);
    crate::modules::codex_model_catalog::with_test_catalog(catalog, || {
        let mut collection = automatic_routing_collection();
        collection.model_aliases = vec![super::CodexLocalAccessModelAlias {
            source_model: future_id.into(),
            alias: "my-model".into(),
            fork: false,
        }];
        let account = automatic_routing_account("upstream", "responses", &[future_id]);
        let values = super::sidecar_codex_key_model_values(&account, &collection);
        assert_eq!(values[0]["name"], future_id);
        assert_eq!(values[0]["alias"], "my-model");
        // The native gateway exposes reasoning through /models, not the
        // retired Go sidecar's `thinking` configuration field.
        let rendered = super::codex_protocol::build_codex_client_models_response(&[future_id.into()]);
        let levels = rendered["models"][0]["supported_reasoning_levels"].as_array().unwrap()
            .iter().map(|level| level["effort"].clone()).collect::<Vec<_>>();
        assert_eq!(levels, vec![json!("low"), json!("ultra")]);
    });
}

fn deepseek_routing_account(vision: &[(&str, bool)]) -> CodexAccount {
    let mut account = CodexAccount::new_api_key(
        "deepseek-account".to_string(),
        "deepseek@example.com".to_string(),
        "sk-deepseek".to_string(),
        CodexApiProviderMode::Custom,
        Some("https://api.deepseek.com".to_string()),
        Some("deepseek".to_string()),
        Some("DeepSeek".to_string()),
        vec!["deepseek-flash".to_string(), "deepseek-v4-pro".to_string()],
    );
    account.api_wire_api = Some("responses".to_string());
    account.api_model_mappings = super::codex_account::default_deepseek_api_model_mappings();
    account.api_model_vision_support = vision
        .iter()
        .map(|(model, supports)| ((*model).to_string(), *supports))
        .collect();
    account
}

#[test]
fn third_party_deepseek_models_keep_reasoning_levels() {
    let account = automatic_routing_account("relay", "chat_completions", &["deepseek-v4-pro"]);
    let template = super::account_model_template(&account, "deepseek-v4-pro").unwrap();
    let levels: Vec<_> = template["supported_reasoning_levels"].as_array().unwrap().iter().map(|level| level["effort"].as_str().unwrap()).collect();
    assert_eq!(levels, ["low", "high", "max"]);
    assert!(super::account_model_template(&account, "other-model").is_none());
    let future = super::account_model_template(&account, "vendor/deepseek-v5-pro").unwrap();
    assert_eq!(future["supported_reasoning_levels"].as_array().unwrap().len(), 3);
}

#[test]
fn deepseek_future_relay_models_keep_reasoning_in_mixed_catalog() {
    let slots = super::allocate_provider_model_slots(&["vendor/deepseek-v5-pro".into(), "other-model".into()]);
    let catalog: serde_json::Value = serde_json::from_str(&super::build_provider_model_catalog_json(&slots).unwrap()).unwrap();
    let slot = slots.iter().find(|slot| slot.upstream_model == "vendor/deepseek-v5-pro").unwrap();
    assert_eq!(slot.client_model, "vendor/deepseek-v5-pro");
    assert!(slots.iter().any(|slot| {
        slot.upstream_model == "other-model" && slot.client_model == "gpt-5.6-terra"
    }));
    let model = catalog["models"].as_array().unwrap().iter().find(|model| model["slug"] == slot.client_model).unwrap();
    let efforts: Vec<_> = model["supported_reasoning_levels"].as_array().unwrap().iter().map(|level| level["effort"].as_str().unwrap()).collect();
    assert_eq!(efforts, ["low", "high", "max"]);
}

/// A DeepSeek account behaves as in the DeepSeek gateway mode: only its own models are listed,
/// and requests with images go to the vision model.
#[test]
fn automatic_routing_matches_deepseek_gateway_rules() {
    let collection = automatic_routing_collection();
    let account = deepseek_routing_account(&[
        ("deepseek-flash", true),
        ("deepseek-v4-pro", false),
    ]);
    let account_id = account.id.clone();
    let accounts = HashMap::from([(account_id.clone(), account)]);

    let routing = super::automatic_api_service_model_routing_value(
        &collection,
        &[account_id.clone()],
        &accounts,
    );

    // Only the two models of the account's list stay; shell aliases of the mapping are not listed.
    assert_eq!(routing["nativeModels"], json!([]));
    let routes = routing["routes"].as_array().expect("routes");
    assert_eq!(routes.len(), 1, "accounts with vision must use the provider route: {routing}");
    assert_eq!(
        routes[0]["models"],
        json!([
            {
                "clientModel": "deepseek-flash",
                "upstreamModel": "deepseek-flash",
                "displayName": "DeepSeek-V4.1-Flash",
                "reasoningLevels": [
                    {"effort": "low", "description": "Fast responses with lighter reasoning"},
                    {"effort": "high", "description": "Extra high reasoning depth for complex problems"},
                    {"effort": "max", "description": "Maximum reasoning depth for the hardest problems"},
                ],
                "defaultReasoningLevel": "max",
            },
            {
                "clientModel": "deepseek-v4-pro",
                "upstreamModel": "deepseek-v4-pro",
                "displayName": "DeepSeek-V4-Pro",
                "reasoningLevels": [
                    {"effort": "low", "description": "Fast responses with lighter reasoning"},
                    {"effort": "high", "description": "Extra high reasoning depth for complex problems"},
                    {"effort": "max", "description": "Maximum reasoning depth for the hardest problems"},
                ],
                "defaultReasoningLevel": "max",
            },
        ])
    );
    // Keeps the official display name.
    assert_eq!(
        super::codex_account::provider_model_display_name("deepseek-flash"),
        "DeepSeek-V4.1-Flash"
    );
    assert_eq!(
        super::codex_account::provider_model_display_name("deepseek-v4-pro"),
        "DeepSeek-V4-Pro"
    );
    assert_eq!(
        super::codex_account::provider_model_display_name("deepseek-v4-flash-vision-exp"),
        "DeepSeek-V4-Flash-Vision-Exp"
    );
    // As in the DeepSeek gateway mode, images for a text model go to the vision model.
    assert_eq!(
        routes[0]["providerGateway"]["visionRoutingModel"],
        json!("deepseek-flash")
    );
    assert_eq!(
        routes[0]["providerGateway"]["upstreamModels"],
        json!(["deepseek-flash", "deepseek-v4-pro"])
    );
}

/// In the client catalog the DeepSeek text model must accept images too, since the gateway reroutes them.
#[test]
fn automatic_routing_marks_deepseek_models_image_capable() {
    let collection = automatic_routing_collection();
    let account = deepseek_routing_account(&[
        ("deepseek-flash", true),
        ("deepseek-v4-pro", false),
    ]);
    let account_id = account.id.clone();
    let accounts = vec![account];
    let api_key = super::ResolvedLocalApiKey {
        id: "legacy".to_string(),
        label: "Default".to_string(),
        provider_gateway: None,
        inherit_account_pool: true,
        account_ids: Vec::new(),
        model_prefix: None,
        allowed_models: Vec::new(),
        excluded_models: Vec::new(),
        token_limit: None,
        token_used: 0,
    };
    let mut collection_with_account = collection.clone();
    collection_with_account.account_ids = vec![account_id];

    let models = super::automatic_api_service_profile_extra_models(
        &collection_with_account,
        &api_key,
        &accounts,
    );

    assert_eq!(
        models,
        vec![
            ("deepseek-flash".to_string(), true),
            ("deepseek-v4-pro".to_string(), true)
        ],
        "with a vision fallback model, both models declare image input (same as the DeepSeek gateway mode)"
    );
}

#[test]
fn automatic_routing_pool_catalog_is_union_without_phantom_oauth_models() {
    let mut mapped = automatic_routing_account("mapped", "chat_completions", &["mapped-model"]);
    mapped.api_model_mappings = vec![crate::models::codex::CodexApiModelMapping {
        client_model: "mapped-model".into(),
        upstream_model: "vendor/real".into(),
    }];
    let accounts = vec![
        automatic_routing_account("chat", "chat_completions", &["shared", "deepseek-chat"]),
        automatic_routing_account("native", "responses", &["SHARED", "custom"]),
        mapped,
    ];

    let models = super::automatic_api_service_pool_model_ids(&accounts, vec!["gpt-only".into()]);

    // Only client names are visible; upstream names (vendor/real) are not.
    assert_eq!(models, vec!["shared", "deepseek-chat", "custom", "mapped-model"]);
}

/// Without an account for official GPT models neither the official set nor the quota fallback is shown.
#[test]
fn automatic_routing_hides_official_gpt_and_reserve_without_gpt_capability() {
    let fallback = vec![
        "gpt-6-astra".to_string(),
        "gpt-5.6-sol".to_string(),
        "gpt-reserve".to_string(),
        "gpt-image-2.5".to_string(),
        "codex-auto-review".to_string(),
    ];

    // Empty pool: no official set and no gpt-reserve; image and internal entries stay.
    let empty_pool = super::automatic_api_service_pool_model_ids(&[], fallback.clone());
    assert!(
        !empty_pool
            .iter()
            .any(|model| model.eq_ignore_ascii_case("gpt-reserve")),
        "an empty account pool must not show the quota fallback entry: {empty_pool:?}"
    );
    assert!(
        !empty_pool
            .iter()
            .any(|model| model.eq_ignore_ascii_case("gpt-5.6-sol")),
        "an empty account pool must not show the official set: {empty_pool:?}"
    );
    assert!(
        empty_pool
            .iter()
            .any(|model| model.eq_ignore_ascii_case("gpt-image-2.5")),
        "the image model and internal entries are still kept: {empty_pool:?}"
    );
}

#[test]
fn gpt_pool_capability_ignores_other_vendor_api_key_accounts() {
    // A plain API key (DeepSeek) does not provide official GPT.
    let deepseek = automatic_routing_account("deepseek", "responses", &["deepseek-flash"]);
    // Neither do API key accounts of other providers.
    let qwen = automatic_routing_account("qwen", "responses", &["qwen-max"]);

    assert!(
        !super::pool_provides_gpt_models(&[deepseek.clone(), qwen.clone()]),
        "a pool with only DeepSeek and Qwen must not count as having official GPT"
    );

    // An official OAuth account still provides official GPT.
    let official = CodexAccount::new(
        "official".to_string(),
        "official@example.com".to_string(),
        CodexTokens {
            id_token: "id-token".to_string(),
            access_token: "access-token".to_string(),
            refresh_token: None,
        },
    );
    assert!(super::pool_provides_gpt_models(&[official]));
}

/// Image accounts serve no chat models: a pool of DeepSeek / Qwen with an OAuth image account
/// must not count as able to serve official GPT.
#[test]
fn conversation_pool_excludes_image_generation_only_accounts() {
    let mut collection = automatic_routing_collection();
    collection.account_ids = vec!["deepseek".to_string(), "qwen".to_string()];
    collection.image_generation_account_ids = vec!["gpt-image".to_string()];

    assert_eq!(
        super::conversation_sidecar_account_ids(&collection),
        vec!["deepseek", "qwen"],
        "image accounts must stay out of the chat account scope"
    );
    // The sidecar list still needs the image accounts, or they get no credentials.
    assert!(
        super::effective_sidecar_account_ids(&collection)
            .iter()
            .any(|account_id| account_id == "gpt-image"),
        "image accounts must stay in the sidecar account list"
    );

    // The account scope of each API key belongs to the chat accounts.
    let mut scoped_key = build_local_access_api_key(Some("Scoped"));
    scoped_key.inherit_account_pool = Some(false);
    scoped_key.account_ids = vec!["key-only".to_string()];
    collection.api_keys = vec![scoped_key];
    assert!(
        super::conversation_sidecar_account_ids(&collection)
            .iter()
            .any(|account_id| account_id == "key-only"),
        "a custom API key pool belongs to the chat account scope"
    );

    // An account in both pools counts as a chat account.
    collection.account_ids.push("gpt-image".to_string());
    assert!(
        super::conversation_sidecar_account_ids(&collection)
            .iter()
            .any(|account_id| account_id == "gpt-image"),
        "an account in the chat pool must not be dropped for also being in the image pool"
    );
}

/// A GPT relay account (client and upstream name both GPT) counts as official GPT;
/// a DeepSeek slot (client GPT, upstream deepseek-*) does not.
#[test]
fn gpt_relay_api_key_accounts_provide_gpt_models() {
    let relay = automatic_routing_account(
        "gpt-relay",
        "responses",
        &["gpt-5.5", "gpt-5.6-luna", "gpt-image-2", "custom-model"],
    );
    assert!(
        super::pool_provides_gpt_models(std::slice::from_ref(&relay)),
        "a third-party GPT relay account provides official GPT"
    );

    // Upstream names with a vendor prefix count as GPT too.
    let namespaced = automatic_routing_account("namespaced", "chat_completions", &["openai/gpt-5.5"]);
    assert!(super::pool_provides_gpt_models(std::slice::from_ref(&namespaced)));

    // Empty catalog with Responses passthrough keeps the official names.
    let passthrough = automatic_routing_account("passthrough", "responses", &[]);
    assert!(super::pool_provides_gpt_models(std::slice::from_ref(&passthrough)));

    // DeepSeek shell: the client sees gpt-5.5 while upstream is deepseek-flash, so it is not GPT.
    let mut shell = automatic_routing_account("deepseek-shell", "responses", &["gpt-5.5"]);
    shell.api_model_mappings = vec![crate::models::codex::CodexApiModelMapping {
        client_model: "gpt-5.5".into(),
        upstream_model: "deepseek-flash".into(),
    }];
    assert!(
        !super::pool_provides_gpt_models(std::slice::from_ref(&shell)),
        "DeepSeek catalog shells must not count as official GPT"
    );
}

/// GPT models of the account's own list are added to the profile catalog; slot aliases stay hidden.
#[test]
fn profile_extra_models_include_account_owned_gpt_models() {
    let mut collection = automatic_routing_collection();
    let mut relay = automatic_routing_account(
        "gpt-relay",
        "responses",
        &["gpt-5.5", "gpt-5.6-luna", "gpt-4o", "custom-model"],
    );
    relay.api_provider_id = Some("custom".to_string());
    let mut shell = automatic_routing_account("deepseek-shell", "responses", &["gpt-5.6-sol"]);
    shell.api_model_mappings = vec![crate::models::codex::CodexApiModelMapping {
        client_model: "gpt-5.6-sol".into(),
        upstream_model: "deepseek-v4-pro".into(),
    }];
    let accounts = vec![relay, shell];
    collection.account_ids = accounts.iter().map(|account| account.id.clone()).collect();
    let api_key = super::ResolvedLocalApiKey {
        id: "default".to_string(),
        label: "Default".to_string(),
        provider_gateway: None,
        inherit_account_pool: true,
        account_ids: collection.account_ids.clone(),
        model_prefix: None,
        allowed_models: Vec::new(),
        excluded_models: Vec::new(),
        token_limit: None,
        token_used: 0,
    };

    let models = super::automatic_api_service_profile_extra_models(&collection, &api_key, &accounts)
        .into_iter()
        .map(|(model, _)| model)
        .collect::<Vec<_>>();

    assert!(models.iter().any(|model| model == "gpt-5.5"));
    assert!(models.iter().any(|model| model == "gpt-5.6-luna"));
    assert!(models.iter().any(|model| model == "custom-model"));
    assert!(
        !models.iter().any(|model| model == "gpt-4o"),
        "GPT names outside the official set are hidden: {models:?}"
    );
    assert!(
        !models.iter().any(|model| model == "gpt-5.6-sol"),
        "shell aliases must not enter the catalog: {models:?}"
    );
}

#[test]
fn managed_catalog_save_preserves_scoped_image_input_and_explicit_disable() {
    let _lock = crate::modules::test_support::env_lock().lock().unwrap_or_else(|error| error.into_inner());
    let _env = LocalAccessTestDataGuard::new("catalog-scoped-vision-save");
    let profile = tempfile::tempdir().unwrap();
    let mut account = CodexAccount::new_api_key(
        "vision-scoped".into(), "fixture@example.invalid".into(), "fixture-upstream-key".into(),
        CodexApiProviderMode::Custom, Some("https://example.invalid/v1".into()), None, None,
        vec!["custom-input-model".into()],
    );
    account.api_wire_api = Some("responses".into());
    let mut collection = test_local_access_collection(vec![account.id.clone()]);
    collection.gateway_mode = CodexLocalAccessGatewayMode::Native;
    collection.api_keys = vec![serde_json::from_value(serde_json::json!({
        "id":"vision-key", "key":"fixture-scoped-key", "label":"Vision",
        "inheritAccountPool":false, "accountIds":[account.id], "modelPrefix":"team"
    })).unwrap()];
    super::save_collection_to_disk(&collection).unwrap();
    let provider = super::CODEX_LOCAL_ACCESS_RUNTIME_PROVIDER_ID;
    fs::write(profile.path().join("config.toml"), format!(
        "model_provider = '{provider}'\n[model_providers.{provider}]\nbase_url = '{}'\nwire_api = 'responses'\nexperimental_bearer_token = 'fixture-scoped-key'\n",
        super::build_collection_base_url(&collection),
    )).unwrap();
    let model = crate::models::codex::CodexExperimentalModelDefinition {
        model_id: "team/custom-input-model".into(), display_name: "My custom model".into(),
        reasoning_efforts: None, default_reasoning_effort: None,
        ultra_reasoning_effort: None,
        context_window: None, auto_compact_token_limit: None,
    };
    let path = profile.path().join("cockpit-model-catalog.json");
    for vision in [true, false] {
        account.api_model_vision_support.insert("custom-input-model".into(), vision);
        crate::modules::codex_account::save_account(&account).unwrap();
        crate::modules::codex_account::save_model_catalog_for_base_dir_preserving_context(
            profile.path(), true, vec![model.clone()], Some(model.model_id.clone()),
        ).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let served = super::native_catalog(&collection, collection.api_keys.first(), &[account.clone()]).unwrap();
        let get_model = |catalog: &serde_json::Value| catalog["models"].as_array().unwrap()
            .iter().find(|entry| entry["slug"].as_str() == Some(model.model_id.as_str())).unwrap().clone();
        let disk = get_model(&saved);
        assert_eq!(disk["display_name"], "My custom model");
        assert_eq!(disk["input_modalities"], get_model(&served)["input_modalities"]);
        assert_eq!(disk["input_modalities"], if vision { serde_json::json!(["text", "image"]) } else { serde_json::json!(["text"]) });
        assert_eq!(disk["supports_image_detail_original"], false);
        assert!(!crate::modules::codex_managed_model_catalog_version::managed_catalog_needs_rebuild(&path));
    }
}
