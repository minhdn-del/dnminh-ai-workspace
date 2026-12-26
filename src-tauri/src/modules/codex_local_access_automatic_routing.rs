// Runtime-only API Service routing. Instance gateways keep their explicit routing configuration.

/// The GPT / Codex namespace keeps the official set, configured models and internal entries.
/// Other namespaces such as DeepSeek stay as they are.
fn automatic_api_service_visible_model_ids(models: Vec<String>) -> Vec<String> {
    automatic_api_service_visible_model_ids_with_explicit_catalog(
        models,
        api_service_experimental_model_catalog()
            .as_deref()
            .unwrap_or(&[]),
    )
}

fn automatic_api_service_visible_model_ids_with_explicit_catalog(
    models: Vec<String>,
    explicit_models: &[String],
) -> Vec<String> {
    models
        .into_iter()
        .filter(|model| {
            let key = model.trim().to_ascii_lowercase();
            if key.is_empty() {
                return false;
            }
            if !key.starts_with("gpt-") && !key.starts_with("codex-") {
                return true;
            }
            explicit_models
                .iter()
                .any(|model| model.trim().eq_ignore_ascii_case(&key))
                || key == CODEX_GPT_RESERVE_MODEL_ID
                || key == CODEX_AUTO_REVIEW_MODEL_ID
                || key.starts_with("gpt-image")
                || is_local_gateway_visible_gpt_model(&key)
        })
        .collect()
}

/// Model slots of an account: client name → upstream name.
///
/// Like the DeepSeek gateway mode: the account's list (`api_model_catalog` or the provider default) is what the client
/// sees and the mapping only gives the upstream name. Without a list the mapping table is used.
fn automatic_api_service_account_model_slots(account: &CodexAccount) -> Vec<(String, String)> {
    let catalog = provider_gateway_models_for_account(account);
    if catalog.is_empty() {
        return account
            .api_model_mappings
            .iter()
            .map(|mapping| (mapping.client_model.clone(), mapping.upstream_model.clone()))
            .collect();
    }
    catalog
        .into_iter()
        .map(|model| {
            let upstream = account
                .api_model_mappings
                .iter()
                .find(|mapping| {
                    mapping
                        .client_model
                        .trim()
                        .eq_ignore_ascii_case(model.trim())
                })
                .map(|mapping| mapping.upstream_model.clone())
                .unwrap_or_else(|| model.clone());
            (model, upstream)
        })
        .collect()
}

/// Whether an account needs provider routing instead of the native pool.
///
/// Chat Completions accounts need the gateway for the protocol. Responses accounts need it only when the configured
/// image model matches an upstream candidate, or for the known DeepSeek rule. The vision table alone does not decide.
fn automatic_api_service_provider_route_eligible<Models: AsRef<[String]>>(
    account: &CodexAccount,
    upstream_models: impl FnOnce() -> Models,
) -> bool {
    if !account.is_api_key_auth() {
        return false;
    }
    if matches!(provider_gateway_wire_api_for_account(account).as_str(), "chat_completions" | "anthropic") {
        return true;
    }
    if account
        .api_vision_routing_model
        .as_deref()
        .is_some_and(|model| !model.trim().is_empty())
    {
        return automatic_api_service_vision_routing_model(account, upstream_models().as_ref()).is_some();
    }
    is_official_deepseek_account(account)
        && automatic_api_service_vision_routing_model(account, upstream_models().as_ref()).is_some()
}

/// Whether automatic routing has a vision model to fall back to.
///
/// Same as `providerGatewayVisionRoutingModel` in the sidecar: an explicit vision route first,
/// otherwise exactly one upstream candidate must support images.
fn automatic_api_service_vision_routing_model(
    account: &CodexAccount,
    upstream_models: &[String],
) -> Option<String> {
    let upstream_models = normalize_model_rule_list(upstream_models.to_vec());
    if let Some(explicit) = account
        .api_vision_routing_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let matched = upstream_models
            .iter()
            .find(|model| model.eq_ignore_ascii_case(explicit))?;
        return Some(matched.clone());
    }
    let mut vision_model: Option<&String> = None;
    for model in &upstream_models {
        if !automatic_api_service_account_model_vision(account, model) {
            continue;
        }
        if vision_model.is_some_and(|current| !current.eq_ignore_ascii_case(model)) {
            return None;
        }
        vision_model = Some(model);
    }
    vision_model.cloned()
}

/// Vision support of one model: the user's switch, then models.json, then the official DeepSeek default.
fn automatic_api_service_account_model_vision(account: &CodexAccount, model: &str) -> bool {
    let key = model.trim();
    if let Some(value) = account
        .api_model_vision_support
        .iter()
        .find(|(name, _)| name.trim().eq_ignore_ascii_case(key))
        .map(|(_, value)| *value)
    {
        return value;
    }
    if codex_account::model_defaults_to_vision_input(key) {
        return true;
    }
    is_official_deepseek_account(account)
        && codex_account::deepseek_model_effective_vision(account, key)
}

/// Vision support of one model in the provider gateway: its own switch, then the gateway default.
fn provider_gateway_model_vision(gateway: &CodexLocalAccessProviderGateway, model: &str) -> bool {
    gateway
        .model_capabilities
        .iter()
        .find(|(name, _)| name.trim().eq_ignore_ascii_case(model.trim()))
        .map(|(_, capability)| capability.supports_vision)
        .unwrap_or(gateway.supports_vision)
}

/// Whether the provider gateway has a vision model to fall back to.
///
/// Same as `providerGatewayVisionRoutingModel` in the sidecar: an explicit vision route first,
/// otherwise exactly one upstream candidate must support images.
fn provider_gateway_has_vision_support(gateway: &CodexLocalAccessProviderGateway) -> bool {
    let upstream_models = normalize_model_rule_list(gateway.upstream_models.clone());
    if let Some(explicit) = gateway
        .vision_routing_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let matched = if upstream_models.is_empty() {
            Some(explicit.to_string())
        } else {
            upstream_models
                .iter()
                .find(|model| model.eq_ignore_ascii_case(explicit))
                .cloned()
        };
        return matched.is_some_and(|model| provider_gateway_model_vision(gateway, &model));
    }
    upstream_models
        .iter()
        .filter(|model| provider_gateway_model_vision(gateway, model))
        .count()
        == 1
}

/// Whether a name belongs to GPT / Codex; relays may add a `vendor/` prefix, so check the last part.
fn is_gpt_or_codex_namespace_model(model: &str) -> bool {
    let key = model.trim().to_ascii_lowercase();
    let segment = key.rsplit('/').next().unwrap_or_default().trim();
    segment.starts_with("gpt-") || segment.starts_with("codex-")
}

/// Whether an account offers official GPT / Codex chat models.
///
/// - OAuth subscription or official identity: yes
/// - API key: only slots whose upstream is GPT / Codex too. A DeepSeek slot (client `gpt-5.6-luna`, upstream
///   `deepseek-flash`) does not count, a GPT relay does. An empty catalog with Responses passthrough uses the official names.
fn account_provides_gpt_models(account: &CodexAccount) -> bool {
    if !account.is_api_key_auth() {
        return true;
    }
    let slots = automatic_api_service_account_model_slots(account);
    if slots.is_empty() {
        return provider_gateway_wire_api_for_account(account) == "responses";
    }
    slots
        .into_iter()
        .any(|(_, upstream)| is_gpt_or_codex_namespace_model(&upstream))
}

/// Whether any account in the pool can serve official GPT / Codex models.
fn pool_provides_gpt_models(accounts: &[CodexAccount]) -> bool {
    accounts.iter().any(account_provides_gpt_models)
}

/// Whether the model is in the official GPT set. For display only; hidden internal models are not affected.
fn is_local_gateway_visible_gpt_model(model: &str) -> bool {
    crate::modules::codex_model_catalog::is_recommended_model(model)
}

fn automatic_api_service_pool_model_ids(
    accounts: &[CodexAccount],
    fallback: Vec<String>,
) -> Vec<String> {
    // Without an account for official GPT / Codex models the official list is not shown: visible models come only from
    // the pool. The quota fallback `gpt-reserve` is hidden too, because only OAuth accounts can serve it.
    let fallback = if pool_provides_gpt_models(accounts) {
        fallback
    } else {
        fallback
            .into_iter()
            .filter(|model| {
                !is_local_gateway_visible_gpt_model(model)
                    && !model
                        .trim()
                        .eq_ignore_ascii_case(CODEX_GPT_RESERVE_MODEL_ID)
            })
            .collect::<Vec<_>>()
    };
    // Keep the existing empty-pool catalog so configuration remains possible before adding accounts.
    if accounts.is_empty() {
        return fallback;
    }
    let mut models = Vec::new();
    for account in accounts {
        if !account.is_api_key_auth() {
            models.extend(fallback.iter().cloned());
            continue;
        }
        let slots = automatic_api_service_account_model_slots(account);
        if slots.is_empty() {
            if provider_gateway_wire_api_for_account(account) == "responses" {
                models.extend(fallback.iter().cloned());
            }
            continue;
        }
        // Clients ask for the client name; the upstream name is used for forwarding only and stays hidden.
        models.extend(slots.into_iter().map(|(client, _)| client));
    }
    automatic_api_service_visible_model_ids(normalize_model_rule_list(models))
}

fn automatic_api_service_route_namespace(account_id: &str) -> String {
    sidecar_stable_id("api", &[account_id]).replace(':', "-")
}

fn automatic_api_service_route_models(
    collection: &CodexLocalAccessCollection,
    account: &CodexAccount,
    fallback_models: &[String],
) -> Vec<Value> {
    let mut slots = automatic_api_service_account_model_slots(account);
    if slots.is_empty()
        && (!account.is_api_key_auth()
            || provider_gateway_wire_api_for_account(account) == "responses")
    {
        slots = fallback_models
            .iter()
            .map(|model| (model.clone(), model.clone()))
            .collect();
    }
    let account_excluded = collection
        .account_model_rules
        .iter()
        .find(|rule| rule.account_id == account.id)
        .map(|rule| rule.excluded_models.as_slice())
        .unwrap_or_default();
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    for (client, upstream) in slots {
        let client = client.trim();
        let upstream = upstream.trim();
        if client.is_empty()
            || upstream.is_empty()
            || model_matches_any_rule(client, account_excluded)
            || model_matches_any_rule(upstream, account_excluded)
        {
            continue;
        }
        for alias in apply_model_aliases_to_ids(vec![client.to_string()], &collection.model_aliases)
        {
            if !model_matches_any_rule(&alias, &collection.excluded_models)
                && !model_matches_any_rule(&alias, account_excluded)
                && seen.insert(alias.to_ascii_lowercase())
            {
                // Name and efforts follow the official template of the account (such as models.json of DeepSeek),
                // so they are the same as in the DeepSeek gateway mode.
                let template = account_model_template(account, &alias)
                    .or_else(|| account_model_template(account, upstream));
                let display_name = codex_account::provider_model_display_name(&alias);
                let mut entry = json!({
                    "clientModel": alias,
                    "upstreamModel": upstream,
                });
                if display_name.trim() != alias.trim() {
                    entry["displayName"] = json!(display_name);
                }
                if let Some(template) = template {
                    if let Some(levels) = template.get("supported_reasoning_levels") {
                        entry["reasoningLevels"] = levels.clone();
                    }
                    if let Some(default_level) = template.get("default_reasoning_level") {
                        entry["defaultReasoningLevel"] = default_level.clone();
                    }
                }
                models.push(entry);
            }
        }
    }
    models
}

fn bailian_token_plan_model_template(account: &CodexAccount, upstream: &str) -> Option<Value> {
    if !account.is_api_key_auth() || !upstream.eq_ignore_ascii_case("qwen3.8-max") {
        return None;
    }
    let base = Url::parse(account.api_base_url.as_deref()?.trim()).ok()?;
    if !matches!(
        base.host_str(),
        Some("token-plan.cn-beijing.maas.aliyuncs.com" | "token-plan.ap-southeast-1.maas.aliyuncs.com")
    ) || provider_gateway_wire_api_for_account(account) != "responses"
    {
        return None;
    }

    // Match the official Codex metadata for Bailian Token Plan.
    let context_window = 983_616;
    Some(json!({
        "supports_parallel_tool_calls": false,
        "default_reasoning_level": "xhigh",
        "supported_reasoning_levels": [
            {"effort":"low","description":"Low"},
            {"effort":"medium","description":"Medium"},
            {"effort":"xhigh","description":"Extra high"}
        ],
        "context_window": context_window,
        "max_context_window": context_window,
        "effective_context_window_percent": 95,
        "auto_compact_token_limit": codex_protocol::derived_auto_compact_token_limit(context_window)
    }))
}

fn account_model_template(account: &CodexAccount, model: &str) -> Option<Value> {
    let model = model.trim();
    if let Some(catalog) = remote_catalog_for_account(account) {
        return catalog["models"].as_array()?.iter()
            .find(|entry| entry["slug"].as_str() == Some(model)).cloned();
    }
    if let Some(template) = bailian_token_plan_model_template(account, model) {
        return Some(template);
    }
    if !is_official_deepseek_account(account) {
        if let Some(template) = codex_protocol::deepseek_model_template(model) {
            return Some(template);
        }
    }
    if !model.is_empty() && account.api_wire_api.as_deref() == Some("anthropic") {
        let mut catalog = codex_protocol::build_codex_client_models_response(&[model.to_string()]);
        let mut template = catalog["models"].as_array_mut()?.pop()?;
        crate::modules::codex_native_api::anthropic::customize_model_template(model, &mut template);
        return Some(template);
    }
    if model.is_empty() || !is_official_deepseek_account(account) {
        return None;
    }
    let catalog = codex_account::deepseek_official_catalog_json_for_account(account).ok()?;
    let catalog: Value = serde_json::from_str(&catalog).ok()?;
    catalog
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| {
            entry
                .get("slug")
                .and_then(Value::as_str)
                .is_some_and(|slug| slug.eq_ignore_ascii_case(model))
        })
        .cloned()
}

fn automatic_api_service_model_routing_value(
    collection: &CodexLocalAccessCollection,
    account_ids: &[String],
    accounts: &HashMap<String, CodexAccount>,
) -> Value {
    let mut fallback = api_service_supported_codex_model_ids();
    if !fallback
        .iter()
        .any(|model| model.eq_ignore_ascii_case(CODEX_GPT_RESERVE_MODEL_ID))
    {
        fallback.push(CODEX_GPT_RESERVE_MODEL_ID.to_string());
    }
    let mut native_models = Vec::new();
    let mut seen_native = HashSet::new();
    let mut routes = Vec::new();
    for account_id in normalize_account_id_list(account_ids.to_vec()) {
        let Some(account) = accounts.get(&account_id) else {
            continue;
        };
        let models = automatic_api_service_route_models(collection, account, &fallback);
        let upstream_models = normalize_model_rule_list(
            models
                .iter()
                .filter_map(|model| model["upstreamModel"].as_str().map(str::to_string))
                .collect(),
        );
        if !automatic_api_service_provider_route_eligible(account, || &upstream_models) {
            for model in models {
                let client = model["clientModel"].as_str().unwrap_or_default();
                if seen_native.insert(client.to_ascii_lowercase()) {
                    native_models.push(client.to_string());
                }
            }
            continue;
        }
        if models.is_empty() {
            continue;
        }
        let Ok(mut gateway) = provider_gateway_for_account(account) else {
            continue;
        };
        let Some(base_url) = resolve_sidecar_upstream_base_url(account, collection) else {
            continue;
        };
        gateway.base_url = base_url;
        // Explicit mappings can contain upstream names absent from the discovered catalog.
        gateway.upstream_models = upstream_models;
        gateway.upstream_model = gateway.upstream_models.first().cloned().unwrap_or_default();
        // Like the DeepSeek gateway mode: a text model that receives an image is routed to the vision model.
        gateway.vision_routing_model =
            automatic_api_service_vision_routing_model(account, &gateway.upstream_models);
        routes.push(json!({
            "id": format!("auto-{}", account.id),
            "namespace": automatic_api_service_route_namespace(&account.id),
            "providerAccountId": account.id,
            "providerGateway": gateway,
            "models": models,
        }));
    }
    let native_models = automatic_api_service_visible_model_ids(native_models);
    json!({
        "automatic": true,
        "nativeModels": native_models,
        // Older models that can still be routed but do not appear in the client's picker.
        "routableModels": api_service_routable_codex_model_ids(),
        "defaultRoute": "oauth",
        "failurePolicy": "strict",
        "routes": routes,
    })
}

fn apply_automatic_api_service_model_routing(
    values: &mut [Value],
    collection: &CodexLocalAccessCollection,
    accounts: &HashMap<String, CodexAccount>,
) {
    for value in values {
        if value.get("internal").and_then(Value::as_bool) == Some(true) {
            // Internal requests go to a given account, so they use native routing only: older models still work and
            // nothing is passed to another account.
            let routable = api_service_routable_codex_model_ids();
            value["modelRouting"] = json!({
                "automatic": true,
                "nativeModels": routable,
                "routableModels": routable,
                "defaultRoute": "oauth",
                "failurePolicy": "strict",
                "routes": [],
            });
            continue;
        }
        if value
            .get("providerGateway")
            .is_some_and(|gateway| !gateway.is_null())
            || value
                .get("modelRouting")
                .is_some_and(|routing| !routing.is_null())
        {
            continue;
        }
        let account_ids = value
            .get("accountIds")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let routing = automatic_api_service_model_routing_value(collection, &account_ids, accounts);
        if routing["routes"]
            .as_array()
            .is_some_and(|routes| !routes.is_empty())
        {
            value["responsesWebsockets"] = Value::Bool(false);
        }
        value["modelRouting"] = routing;
    }
}

/// Model ids (client names) an account brings along.
///
/// The caller adds the official list, so the fallback list is empty here and native accounts do not add it twice.
fn automatic_api_service_account_model_entries(
    collection: &CodexLocalAccessCollection,
    account: &CodexAccount,
) -> Vec<(String, bool)> {
    let slots = automatic_api_service_account_model_slots(account);
    let upstream_models = slots
        .iter()
        .map(|(_, upstream)| upstream.clone())
        .collect::<Vec<_>>();
    // With provider routing and a vision fallback the client may send images to every model of the route.
    // This describes the image ability and does not decide about provider routing.
    let routed_vision = automatic_api_service_provider_route_eligible(account, || &upstream_models)
        && automatic_api_service_vision_routing_model(account, &upstream_models).is_some();
    automatic_api_service_route_models(collection, account, &[])
        .into_iter()
        .filter_map(|model| {
            let client_model = model
                .get("clientModel")
                .and_then(Value::as_str)?
                .to_string();
            let upstream = model.get("upstreamModel").and_then(Value::as_str)?;
            let image_capable = routed_vision || native_account_model_vision(account, upstream);
            Some((client_model, image_capable))
        })
        .collect()
}

/// Models to add to the client catalog of an API service profile.
///
/// The client's picker reads that catalog, so models of the pool accounts (such as DeepSeek) must be in it.
/// The caller handles the official list.
fn automatic_api_service_profile_extra_models(
    collection: &CodexLocalAccessCollection,
    api_key: &ResolvedLocalApiKey,
    accounts: &[CodexAccount],
) -> Vec<(String, bool)> {
    let scoped_ids = scoped_collection_account_ids(collection, api_key);
    let mut models = Vec::new();
    // Client names whose upstream really is GPT / Codex come from the account's own list (GPT relays) and are shown.
    // Slot aliases with another upstream are not, or a DeepSeek-only pool would show GPT models.
    let mut gpt_backed_models: HashSet<String> = HashSet::new();
    for account in accounts {
        if !scoped_ids.iter().any(|id| id == &account.id)
            || !is_local_access_eligible_account(account)
        {
            continue;
        }
        if account.is_api_key_auth() {
            for (client, upstream) in automatic_api_service_account_model_slots(account) {
                if is_gpt_or_codex_namespace_model(&upstream) {
                    gpt_backed_models.insert(client.trim().to_ascii_lowercase());
                }
            }
        }
        // Native OAuth mappings are added below after validating the actual
        // account route, including the separate official authorization catalog.
        if collection.gateway_mode != CodexLocalAccessGatewayMode::Native
            || !native_is_oauth_authorization_account(account)
            || account.api_model_mappings.is_empty()
        {
            models.extend(automatic_api_service_account_model_entries(collection, account));
        }
    }
    // The provider gateway models of this API key can be picked too.
    if let Some(gateway) = api_key.provider_gateway.as_ref() {
        let routed_vision = provider_gateway_has_vision_support(gateway);
        for upstream in &gateway.upstream_models {
            let image_capable = routed_vision || provider_gateway_model_vision(gateway, upstream);
            for model in apply_model_aliases_to_ids(vec![upstream.clone()], &collection.model_aliases) {
                if is_gpt_or_codex_namespace_model(&model) {
                    gpt_backed_models.insert(model.trim().to_ascii_lowercase());
                }
                models.push((model, image_capable));
            }
        }
    }
    // Only two kinds of GPT / Codex names stay: the official set, and entries whose upstream really is GPT / Codex
    // (relays). Slot aliases such as `gpt-5.4-mini` of DeepSeek can still be routed but are not listed.
    let mut seen = HashSet::new();
    models.retain(|(model, _)| {
        let key = model.trim().to_ascii_lowercase();
        let gpt_namespace = is_gpt_or_codex_namespace_model(model);
        !model.trim().is_empty()
            && (!gpt_namespace
                || (gpt_backed_models.contains(&key)
                    && (is_local_gateway_visible_gpt_model(model)
                        || codex_account::is_retired_gpt55_model(model))))
            && !model_matches_any_rule(model, &collection.excluded_models)
            && (api_key.allowed_models.is_empty()
                || model_matches_any_rule(model, &api_key.allowed_models))
            && !model_matches_any_rule(model, &api_key.excluded_models)
            && seen.insert(key)
    });
    if collection.gateway_mode == CodexLocalAccessGatewayMode::Native {
        let key = collection.api_keys.iter().find(|key| key.id == api_key.id);
        for account in accounts.iter().filter(|account| {
            scoped_ids.contains(&account.id)
                && native_is_oauth_authorization_account(account)
                && !account.api_model_mappings.is_empty()
        }) {
            let overlay = collection.official_account_bindings.get(&account.id).map(|registration| {
                crate::modules::chatgpt_plan::official_runtime_overlay(account.clone(), registration)
            });
            let account = overlay.as_ref().unwrap_or(account);
            for mapping in &account.api_model_mappings {
                let model = &mapping.client_model;
                let fingerprint = model.to_ascii_lowercase();
                if seen.contains(&fingerprint) {
                    continue;
                }
                let exposed = api_key.model_prefix.as_deref().filter(|prefix| !prefix.is_empty())
                    .map(|prefix| format!("{}/{model}", prefix.trim_end_matches('/')))
                    .unwrap_or_else(|| model.clone());
                let Ok(public) = native_model_for_key(collection, key, &exposed) else { continue };
                let Ok(plan) = native_model_route_plan(collection, key, &public) else { continue };
                if !plan.provider && native_model_visible(collection, key, &plan, account) {
                    seen.insert(fingerprint);
                    let vision = codex_protocol::known_codex_model_template(&mapping.upstream_model)
                        .and_then(|template| template["input_modalities"].as_array().map(|items| {
                            items.iter().any(|item| item.as_str() == Some("image"))
                        }))
                        .unwrap_or(account.api_supports_vision);
                    models.push((exposed, vision));
                }
            }
        }
    }
    models
}

fn is_official_gpt_or_reserve_catalog_model(model_id: &str) -> bool {
    let key = model_id.trim();
    if key.is_empty() {
        return false;
    }
    key.eq_ignore_ascii_case(CODEX_GPT_RESERVE_MODEL_ID) || is_local_gateway_visible_gpt_model(key)
}

pub(crate) fn overlay_rendered_pool_models_on_experimental_catalog(
    profile_dir: &Path,
    mut models: Vec<crate::models::codex::CodexExperimentalModelDefinition>,
) -> Vec<crate::models::codex::CodexExperimentalModelDefinition> {
    let Ok(Some(collection)) = load_collection_from_disk() else {
        return models;
    };
    let attachment = inspect_local_access_profile_attachment(profile_dir, Some(&collection));
    if !attachment.attached {
        return models;
    }
    let Some(resolved_key) = resolve_collection_api_key(&collection, &collection.api_key) else {
        return models;
    };
    let accounts = crate::modules::codex_account::list_accounts_checked().unwrap_or_default();
    // Judge by the chat accounts only; an OAuth account used just for images serves no chat models.
    let pool_accounts: Vec<_> = conversation_sidecar_account_ids(&collection)
        .into_iter()
        .filter_map(|account_id| {
            accounts
                .iter()
                .find(|account| account.id == account_id)
                .cloned()
        })
        .filter(|account| {
            is_local_access_eligible_account(account)
        })
        .collect();
    if !pool_provides_gpt_models(&pool_accounts) {
        models.retain(|model| !is_official_gpt_or_reserve_catalog_model(&model.model_id));
    }
    let mut seen = models
        .iter()
        .map(|model| model.model_id.to_ascii_lowercase())
        .collect::<HashSet<_>>();
    for (model_id, _) in
        automatic_api_service_profile_extra_models(&collection, &resolved_key, &accounts)
    {
        if !seen.insert(model_id.to_ascii_lowercase()) {
            continue;
        }
        models.push(crate::models::codex::CodexExperimentalModelDefinition {
            display_name: crate::modules::codex_account::provider_model_display_name(&model_id),
            model_id,
            reasoning_efforts: None,
            default_reasoning_effort: None,
            ultra_reasoning_effort: None,
            context_window: None,
            auto_compact_token_limit: None,
        });
    }
    models
}
