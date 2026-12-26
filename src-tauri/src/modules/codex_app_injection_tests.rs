use super::{
    aggregate_api_service_balances, app_server_auth_file_snapshot, auth_diagnostic_error_signal,
    auth_diagnostic_observation, build_launch_args, cdp_auth_signal, cdp_body_preview,
    cdp_console_auth_signal, deepseek_balance_endpoint, deepseek_balance_injection_script,
    deepseek_model_injection_script, has_login_route_markers, injection_badge_kind_for_model,
    injection_script, is_auth_diagnostic_url, is_codex_app_target, is_official_login_route,
    is_safe_cdp_websocket_url, normalize_injection_model_slug,
    refresh_request_token_from_cdp_response, remote_debugging_port_from_command_line,
    sanitize_cdp_headers, selected_model_from_cdp_response, should_capture_cdp_response_body,
    supports_bind_account, AuthPageSnapshot, CdpTarget,
    DeepSeekBalanceSnapshot, InjectionBadgeKind, InjectionBalanceLine,
    QuotaPlanSummary, QuotaResponse, AUTH_DIAGNOSTIC_SCRIPT,
};
use crate::models::codex::{CodexAccount, CodexApiProviderMode, CodexTokens};
use crate::modules::codex_account::{
    compare_official_oauth_identity, CodexOfficialOAuthIdentity, CodexOfficialOAuthIdentityMatch,
};
use serde_json::json;

fn api_service_script(
    quota: &QuotaResponse,
    balance: &[InjectionBalanceLine],
    kind: InjectionBadgeKind,
    fallback: Option<&str>,
) -> String {
    injection_script(
        "Provider",
        quota,
        "vi",
        false,
        None,
        balance,
        kind,
        fallback,
        &json!({}),
        None,
    )
}

#[test]
fn disabled_keeps_launch_args() {
    let args = vec!["--foo".to_string(), "bar".to_string()];
    let plan = build_launch_args(&args, false).expect("plan");
    assert_eq!(plan.args, args);
    assert_eq!(plan.port, None);
}

#[test]
fn enabled_replaces_debug_flags_with_loopback_port() {
    let args = vec![
        "--remote-debugging-port=9333".to_string(),
        "--remote-debugging-address".to_string(),
        "0.0.0.0".to_string(),
        "--foo".to_string(),
    ];
    let plan = build_launch_args(&args, true).expect("plan");
    assert!(plan.port.is_some());
    assert!(!plan.args.iter().any(|value| value.contains("9333")));
    assert!(plan
        .args
        .iter()
        .any(|value| value == "--remote-debugging-address=127.0.0.1"));
}

#[test]
fn only_api_service_binding_supports_quota_injection() {
    assert!(supports_bind_account(Some("__api_service__")));
    assert!(!supports_bind_account(Some("api-key-account")));
    assert!(!supports_bind_account(Some(
        "__provider_gateway__:custom-provider"
    )));
    assert!(!supports_bind_account(None));
}

#[test]
fn deepseek_script_controls_official_picker_and_returns_pending_model() {
    let payload = json!({
        "selectedModel": "deepseek-v4-flash",
        "defaultReasoningEffort": "max",
        "reasoningLevels": ["low", "high", "max"],
        "models": [
            { "id": "deepseek-v4-flash", "name": "DeepSeek-V4-Flash", "vision": true },
            { "id": "deepseek-v4-pro", "name": "DeepSeek-V4-Pro", "vision": false }
        ],
        "shells": { "gpt-5.5": "deepseek-v4-flash", "gpt-5.4": "deepseek-v4-pro" }
    });
    let script = deepseek_model_injection_script("vi", &payload, None);
    assert!(script.contains("deepseek-v4-flash"));
    assert!(script.contains("deepseek-v4-pro"));
    assert!(script.contains("gpt-5.5"));
    assert!(script.contains("gpt-5.4"));
    assert!(script.contains("item.model = official"));
    assert!(script.contains("list-models-for-host"));
    assert!(script.contains("model/list"));
    assert!(script.contains("deepseek-official-picker"));
    assert!(script.contains("\"defaultReasoningEffort\":\"max\""));
    assert!(script.contains("item.default_reasoning_level = defaultReasoningEffort"));
    assert!(script.contains("supported_reasoning_levels = levels"));
    assert!(script.contains("supportedReasoningEfforts = levels"));
    assert!(script.contains("applyVisionMetadata"));
    assert!(script.contains("item.input_modalities = modalities"));
    assert!(script.contains("item.supports_image_detail_original = false"));
    assert!(script.contains("\"vision\":true"));
    // Recognise model lists strictly, or other `data` arrays such as queues and threads would be rewritten.
    assert!(script.contains("typeof item.slug !== \"string\""));
    assert!(script.contains("typeof item.display_name === \"string\""));
    // Only an explicit model switch changes the default; the model field of a message does not.
    assert!(script.contains("const switchMethods"));
    assert!(script.contains("if (reportable) reportSelected(params.model)"));
    // Do not use the removed flashId/proId again, the script would throw on every run.
    assert!(!script.contains("flashId"));
    assert!(!script.contains("proId"));
    assert!(!script.contains("[\"low\", \"medium\", \"high\", \"xhigh\"]"));
    assert!(script.contains("staleBar"));
    assert!(!script.contains("data-cockpit-deepseek-model"));
    assert!(script.contains("pendingSelectedModel"));
    let parsed = selected_model_from_cdp_response(&json!({
        "result": { "result": { "value": { "selectedModel": "deepseek-v4-pro" } } }
    }));
    assert_eq!(parsed.as_deref(), Some("deepseek-v4-pro"));
}

#[test]
fn deepseek_balance_endpoint_requires_official_host() {
    let mut account = CodexAccount::new_api_key(
        "codex_apikey_deepseek".to_string(),
        "deepseek@example.com".to_string(),
        "sk-deepseek".to_string(),
        CodexApiProviderMode::Custom,
        Some("https://api.deepseek.com/v1".to_string()),
        Some("deepseek".to_string()),
        Some("DeepSeek".to_string()),
        vec!["deepseek-flash".to_string()],
    );
    assert_eq!(
        deepseek_balance_endpoint(&account).as_deref(),
        Some("https://api.deepseek.com/user/balance")
    );

    // Relays have no official balance API; do not guess one from the provider id.
    account.api_base_url = Some("https://relay.example.com/v1".to_string());
    assert!(deepseek_balance_endpoint(&account).is_none());

    account.api_base_url = None;
    assert!(deepseek_balance_endpoint(&account).is_none());
}

#[test]
fn api_service_balances_count_unique_contributors_per_currency() {
    let snapshot = |currency: Option<&str>, total_balance| DeepSeekBalanceSnapshot {
        currency: currency.map(str::to_string),
        total_balance,
        ..Default::default()
    };
    let lines = aggregate_api_service_balances([
        ("cny-a".into(), snapshot(Some("CNY"), Some(12.5))),
        ("cny-a".into(), snapshot(Some("CNY"), Some(12.5))),
        ("cny-b".into(), snapshot(Some("CNY"), Some(0.0))),
        ("usd-a".into(), snapshot(Some("USD"), Some(4.0))),
        ("unknown".into(), snapshot(None, Some(3.0))),
        ("failed".into(), snapshot(Some("CNY"), None)),
        ("invalid".into(), snapshot(Some("CNY"), Some(f64::NAN))),
        (
            "infinite".into(),
            snapshot(Some("CNY"), Some(f64::INFINITY)),
        ),
    ])
    .expect("valid balances remain visible when another account fails");
    assert_eq!(
        lines,
        vec![
            InjectionBalanceLine {
                currency: None,
                total_balance: 3.0,
                account_count: 1,
            },
            InjectionBalanceLine {
                currency: Some("CNY".into()),
                total_balance: 12.5,
                account_count: 2,
            },
            InjectionBalanceLine {
                currency: Some("USD".into()),
                total_balance: 4.0,
                account_count: 1,
            },
        ]
    );
}

#[test]
fn api_service_balances_keep_last_snapshot_when_no_amount_is_available() {
    assert!(aggregate_api_service_balances([]).is_none());
    assert!(aggregate_api_service_balances([
        ("missing".into(), DeepSeekBalanceSnapshot::default()),
        (
            "invalid".into(),
            DeepSeekBalanceSnapshot {
                total_balance: Some(f64::NAN),
                ..Default::default()
            },
        ),
    ])
    .is_none());
}

#[test]
fn deepseek_balance_script_renders_balance_badge_and_details() {
    let snapshot = DeepSeekBalanceSnapshot {
        is_available: true,
        currency: Some("CNY".to_string()),
        total_balance: Some(110.0),
        granted_balance: Some(10.0),
        topped_up_balance: Some(100.0),
    };
    let script = deepseek_balance_injection_script("vi", Some(&snapshot), false, None);

    assert!(script.contains("window.__cockpitDeepSeekBalance"));
    assert!(script.contains("data-cockpit-deepseek-balance"));
    assert!(script.contains("data-cockpit-deepseek-balance-details"));
    assert!(script.contains("data-cockpit-deepseek-balance-refresh"));
    assert!(script.contains("const balanceLabel = \"Số dư\""));
    assert!(script.contains("const totalBalanceLabel = \"Tổng số dư\""));
    assert!(script.contains("const grantedBalanceLabel = \"Số dư tặng\""));
    assert!(script.contains("const toppedUpBalanceLabel = \"Số dư nạp\""));
    assert!(script.contains("\"totalBalance\":110.0"));
    // Balance and API service quota have separate hosts and names. The balance script only removes leftover quota nodes.
    assert!(script.contains("const staleQuotaRoot = window.__cockpitCodexInjection"));
    assert!(script.contains("document.querySelectorAll('[data-cockpit-quota-footer]"));
    assert!(!script.contains("host.setAttribute('data-cockpit-quota-footer'"));
    assert!(script.contains("root.refreshRequestToken"));
    assert!(script.contains("hostHeartbeatTimeoutMs = 8000"));
    // Both must measure the free space between the native controls and give way when it is too small.
    assert!(script.contains("badgeLayout.place(root, host, footer, permissions)"));
    assert!(script.contains("host.style.left = placement.left + 'px'"));
    assert!(script.contains("details.style.left = badgeAnchorLeft + 'px'"));
}

#[test]
fn deepseek_balance_script_hides_badge_without_data() {
    let script = deepseek_balance_injection_script("en", None, false, None);

    assert!(script.contains("const balance = null"));
    assert!(script.contains("root.hasBalance = Boolean(balance)"));
    assert!(script.contains("if (!permissions || !footer || !balance)"));
}

#[test]
fn parses_remote_debugging_port_from_running_process_command_line() {
    assert_eq!(
            remote_debugging_port_from_command_line(
                "/Applications/ChatGPT.app/Contents/MacOS/ChatGPT --remote-debugging-address=127.0.0.1 --remote-debugging-port=64404"
            ),
            Some(64404)
        );
    assert_eq!(
        remote_debugging_port_from_command_line(
            r#"C:\Program Files\ChatGPT\ChatGPT.exe --remote-debugging-port "9333""#
        ),
        Some(9333)
    );
}

#[test]
fn rejects_missing_or_invalid_remote_debugging_port() {
    assert_eq!(
        remote_debugging_port_from_command_line("ChatGPT --remote-debugging-address=127.0.0.1"),
        None
    );
    assert_eq!(
        remote_debugging_port_from_command_line("ChatGPT --remote-debugging-port=0"),
        None
    );
    assert_eq!(
        remote_debugging_port_from_command_line("ChatGPT --remote-debugging-port=70000"),
        None
    );
}

#[test]
fn custom_script_renders_weekly_and_optional_five_hour_fields() {
    let script = api_service_script(
        &QuotaResponse {
            remote: None,
            weekly_remaining_percent: Some(1387),
            five_hour_remaining_percent: Some(100),
            account_count: Some(14),
            available_account_count: Some(12),
            abnormal_account_count: Some(2),
            cooldown_account_count: Some(0),
            provider_quotas: vec![],
            plans: vec![QuotaPlanSummary {
                plan: "PLUS".to_string(),
                official: false,
                count: 14,
                weekly_remaining_percent: Some(1387),
                five_hour_remaining_percent: Some(100),
            }],
        },
        &[],
        InjectionBadgeKind::CodexQuota,
        None,
    );
    assert!(script.contains("const accountPoolLabel = \"Tài khoản\""));
    assert!(script.contains("const accountCount = 14"));
    assert!(script.contains("const weeklyLabel = \"Tuần\""));
    assert!(script.contains("const fiveHourLabel = \"5 giờ\""));
    assert!(script.contains("const balanceLines = []"));
    assert!(script.contains("data-cockpit-quota-footer"));
    // The badge goes into the real gap between permissions and model and does not change the input height.
    assert!(script.contains("badgeLayout.place(root, host, footer, permissions)"));
    assert!(script.contains("document.body.appendChild(host)"));
    assert!(!script.contains("card.insertAdjacentElement('afterend', host)"));
    assert!(script.contains("usageMetrics.visibleCard(root.card)"));
    assert!(script.contains("justify-content:center"));
    assert!(script.contains("height:28px"));
    assert!(script.contains("padding:0 6px"));
    assert!(!script.contains("--cockpit-quota-fill-width"));
    assert!(script.contains("syncMetrics(host, fields, count)"));
    assert!(script.contains("mutation.target.closest?.(ownSelector)"));
    assert!(script.contains("new ResizeObserver"));
    assert!(script.contains("window.addEventListener('resize'"));
    assert!(script.contains("requestAnimationFrame"));
    assert!(script.contains("root.render()"));
    assert!(script.contains("data-cockpit-quota-open"));
    assert!(script.contains("document.createElement('button')"));
    assert!(script.contains("data-cockpit-quota-metric"));
    assert!(script.contains("gap:4px"));
    assert!(!script.contains("cockpit-usage-separator"));
    assert!(script.contains("data-cockpit-quota-details"));
    assert!(script.contains("data-cockpit-quota-close"));
    assert!(script.contains("const plans = [{\"plan\":\"PLUS\",\"count\":14"));
    assert!(script.contains("const availableText = \"Tốt 12/14\""));
    assert!(script.contains("const issueText = \"Lỗi 2 · Chờ 0\""));
    assert!(script.contains("var(--color-token-main-surface-primary"));
    assert!(script.contains("var(--color-token-text-secondary"));
    assert!(script.contains("root.quotaDetailsOpen"));
    assert!(script.contains("details.__cockpitDialogHtml !== html"));
    assert!(!script.contains("modal-overlay"));
    assert!(!script.contains("common.shared.refreshQuota"));
    assert!(script.contains("root.refreshRequestToken"));
    assert!(script.contains("root.hostHeartbeatAt = Date.now()"));
    assert!(script.contains("root.watchdogTimer"));
    assert!(script.contains("hostHeartbeatTimeoutMs = 8000"));
    assert!(script.contains("root.refreshRequestToken = null"));
    assert!(!script.contains("footer.appendChild(host)"));
    assert!(!script.contains("grid-row:3"));
    assert!(!script.contains("data-cockpit-fast-mode"));
    assert!(!script.contains("Debugger"));
}

#[test]
fn api_service_details_keep_actions_errors_and_scroll_inside_viewport() {
    let script = api_service_script(
        &QuotaResponse::empty_pool(),
        &[],
        InjectionBadgeKind::CodexQuota,
        None,
    );
    let summary = script
        .split_once("const fields = [];")
        .expect("summary metrics start")
        .1
        .split_once("let placement = null;")
        .expect("summary metrics end before placement")
        .0;
    assert!(!summary.contains("data-cockpit-quota-refresh"));
    assert!(script.contains("details.querySelector('[data-cockpit-quota-refresh]')"));
    assert!(script.contains("max-height:min(700px,85dvh,calc(100dvh - 32px))"));
    assert!(script.contains(".panel{flex:1;min-height:0;overflow-y:auto"));
    assert!(script.contains(".request-scroll{flex:1;min-height:0;overflow:auto"));
    assert!(script.contains(".request-table th{position:sticky;top:0"));
    assert!(script.contains("window.innerWidth - 24"));
    assert!(script.contains("window.innerHeight - height - 12"));
    assert!(script.contains("data-cockpit-quota-error"));
    assert!(script.contains("usageLabels[root.refreshError] || label('refreshFailed')"));
    assert!(script.contains("if (root.refreshing) root.refreshError = null"));
    assert!(script.contains("event.key === 'Escape' && root.quotaDetailsOpen"));
    assert!(
        script.contains("root.lastTrigger = document.querySelector('[data-cockpit-quota-footer]')")
    );
    assert!(script.contains("root.lastTrigger.focus()"));
    assert!(
        script.contains("window.addEventListener('pointerdown', root.outsidePointerHandler, true)")
    );
    assert!(script.contains("root.hostAvailable === false"));
    assert!(script.contains("label('hostUnavailable')"));
}

#[test]
fn api_service_injection_embeds_usage_records_and_refresh_error() {
    let usage = json!({"thread-1": {"threadId": "thread-1", "events": []}});
    let script = injection_script(
        "Provider",
        &QuotaResponse::empty_pool(),
        "vi",
        false,
        None,
        &[],
        InjectionBadgeKind::CodexQuota,
        None,
        &usage,
        Some("refreshPartial"),
    );
    assert!(script.contains(&format!("const usageState = {}", usage)));
    assert!(script.contains("const refreshError = \"refreshPartial\""));
    assert!(script.contains("root.usageState = usageState"));
    assert!(script.contains("data?.threadId === root.threadId"));
    assert!(!script.contains("usageMetrics.snapshot(data.events"));
    assert!(script.contains("measured.tokensPerSecond"));
    assert!(script.contains("measured?.totalInputTokens"));
    assert!(script.contains("measured?.totalCachedTokens"));
    assert!(script.contains("data.outputSpeed.binding === binding.binding"));
    assert!(!script.contains("latestTokensPerSecond"));
    assert!(!script.contains("speedSelectionBarrierAt"));
    assert!(script.contains("if (root.threadId !== nextThreadId)"));
    assert!(!script.contains("root.threadId !== nextThreadId || root.card !== card"));
    assert!(script.contains("root.card = card"));
    assert!(script.contains("data.outputSpeed?.threadId === root.threadId"));
    assert!(script.contains("rate === null ? missingLabel"));
    assert!(script.contains("unit: 'tok/s'"));
    assert!(!script.contains("usageLabels.waiting"));
    assert!(script.contains("badgeLayout.place(root, host, footer, permissions)"));
    assert!(script.contains("usageDialog.render"));
    assert!(script.contains("session?.model"));
    assert!(script.contains("response.session?.threadId === s.threadId"));
    assert!(script.contains("recentAccount"));
    assert!(script.contains("threadId: root.threadId || null"));
}

#[test]
fn native_usage_selection_keeps_explicit_unknown_and_rejects_invalid_values() {
    let event = |selection| json!({"result":{"result":{"value":{"usageSelection":selection}}}});
    let selected = super::usage_selection_from_cdp_response(&event(
        json!({"model":"gpt-6.1-sol","serviceTier":"fast"}),
    ))
    .unwrap();
    assert_eq!(selected.model.as_deref(), Some("gpt-6.1-sol"));
    assert_eq!(selected.service_tier.as_deref(), Some("priority"));
    let unknown =
        super::usage_selection_from_cdp_response(&event(json!({"model":null,"serviceTier":null})))
            .unwrap();
    assert!(unknown.model.is_none() && unknown.service_tier.is_none());
    assert!(super::usage_selection_from_cdp_response(&json!({})).is_none());
    for invalid in ["model\nwith-control".to_string(), "m".repeat(257)] {
        let selected = super::usage_selection_from_cdp_response(&event(
            json!({"model":invalid,"serviceTier":"high"}),
        ))
        .unwrap();
        assert!(selected.model.is_none() && selected.service_tier.is_none());
    }
}

#[test]
fn api_service_injection_shows_balance_line_in_details() {
    let script = api_service_script(
        &QuotaResponse {
            account_count: Some(2),
            ..QuotaResponse::default()
        },
        &[InjectionBalanceLine {
            currency: Some("CNY".to_string()),
            total_balance: 62.36,
            account_count: 2,
        }],
        InjectionBadgeKind::CodexQuota,
        None,
    );

    assert!(script.contains(
        "const balanceLines = [{\"currency\":\"CNY\",\"totalBalance\":62.36,\"accountCount\":2}]"
    ));
    assert!(script.contains("const balanceLabel = \"Số dư\""));
    assert!(script.contains("if (kind === 'deepseek')"));
    assert!(script.contains("formatMoney(line.totalBalance,line.currency)"));
    assert!(script.contains("resource-table"));
    assert!(script.contains("\"provider\":\"Nhà cung cấp\""));
    // Known currencies keep their symbol, unknown ones their code; never convert them to one currency.
    assert!(script.contains("CNY: '¥', RMB: '¥', USD: '$', EUR: '€'"));
    assert!(script.contains("value.toFixed(2) + (currency ? ' ' + currency : '')"));
    // The balance appears only in the dialog, without a badge host of its own.
    assert!(script.contains("const staleBalanceRoot = window.__cockpitDeepSeekBalance"));
    assert!(script.contains("document.querySelectorAll('[data-cockpit-deepseek-balance]"));
    assert!(!script.contains("host.setAttribute('data-cockpit-deepseek-balance'"));
    assert!(!script.contains("data-cockpit-deepseek-balance-refresh"));
}

#[test]
fn api_service_injection_badge_follows_selected_model() {
    let balance = [InjectionBalanceLine {
        currency: Some("CNY".to_string()),
        total_balance: 13.47,
        account_count: 1,
    }];
    let gpt_script = api_service_script(
        &QuotaResponse {
            weekly_remaining_percent: Some(61),
            five_hour_remaining_percent: Some(100),
            account_count: Some(2),
            ..QuotaResponse::default()
        },
        &balance,
        InjectionBadgeKind::CodexQuota,
        Some("gpt-5.4"),
    );
    assert!(gpt_script.contains("const hostBadgeKind = \"codex\""));
    assert!(gpt_script.contains("const fallbackModel = \"gpt-5.4\""));
    assert!(gpt_script.contains("if (badgeKind === 'deepseek')"));
    assert!(gpt_script.contains("readVisibleModel"));
    assert!(gpt_script.contains("classifyModel"));
    // The GPT bar shows two quotas and the session figures; the number of accounts is only in the details.
    let summary = gpt_script
        .split("const fields = [];")
        .nth(1)
        .unwrap()
        .split("const nextHtml")
        .next()
        .unwrap();
    assert!(!summary.contains("accountCount"));
    assert!(gpt_script.contains("usageLabels.speedHint"));
    assert!(gpt_script.contains("usageLabels.cacheShort"));
    assert!(gpt_script
        .contains("metricField('five-hour', fiveHourLabel, Math.round(fiveHourPercent) + '%'"));
    assert!(
        gpt_script.contains("metricField('weekly', weeklyLabel, Math.round(weeklyPercent) + '%'")
    );
    assert!(gpt_script.contains("quotaContent(root,input)"));
    assert!(!gpt_script.contains("quotaRows"));

    let deepseek_script = api_service_script(
        &QuotaResponse::default(),
        &balance,
        InjectionBadgeKind::DeepSeekBalance,
        Some("deepseek-v4-pro"),
    );
    assert!(deepseek_script.contains("const hostBadgeKind = \"deepseek\""));
    assert!(deepseek_script.contains("const fallbackModel = \"deepseek-v4-pro\""));
    // DeepSeek keeps its balance summary and details and shares the session usage dialog.
    assert!(deepseek_script.contains("const accountBalanceLabel = \"Số dư tài khoản\""));
    assert!(deepseek_script.contains("const totalBalanceLabel = \"Tổng số dư\""));
    assert!(deepseek_script.contains("formatMoney(line.totalBalance, line.currency)"));
    assert!(deepseek_script.contains("if (kind === 'deepseek')"));
    assert!(deepseek_script.contains("resource-table"));
}

#[test]
fn api_service_injection_missing_label_is_translated_once() {
    let script = api_service_script(
        &QuotaResponse::default(),
        &[],
        InjectionBadgeKind::CodexQuota,
        None,
    );
    // Without a translation i18n returns the key name, so the status line must use real text.
    assert!(script.contains("const missingLabel = \"—\""));
    assert!(!script.contains("settings.general.codexAppUiInjectionMissingLabel"));
    // Windows with data are drawn one by one; without any, show a clear placeholder.
    assert!(!script.contains("quotaParts"));
    assert!(script.contains("if (Number.isFinite(fiveHourPercent)) {"));
    assert!(script.contains("if (Number.isFinite(weeklyPercent)) {"));
    assert!(script.contains("if (!fields.length)"));
    assert!(script.contains("\"cacheShort\":\"Bộ nhớ đệm\""));
    assert!(script.contains("\"session\":\"Cuộc trò chuyện này\""));
    assert!(!script.contains("common.codexUsage.cacheShort"));
}

#[test]
fn api_service_injection_ignores_picker_placeholder_text() {
    let script = api_service_script(
        &QuotaResponse::default(),
        &[],
        InjectionBadgeKind::DeepSeekBalance,
        Some("deepseek-v4-pro"),
    );
    // Without a model name (placeholder, still rendering) keep the badge type given by the host
    // instead of falling back to the GPT quota.
    assert!(script.contains("if (!slug) return null;"));
    assert!(script.contains("const badgeKind = classifyModel(selectedModel) || hostBadgeKind;"));
    assert!(!script.contains("if (!slug) return hostBadgeKind;"));
    // The model name comes from the picker button and the current row of the open dialog.
    assert!(!script.contains("[data-model-picker-model-row]"));
    assert!(script.contains("openTriggers.includes(modelTrigger)"));
    assert!(script.contains("modelTrigger?.getAttribute('aria-controls')"));
    assert!(script.contains("ViewToggleModelLabel_"));
    assert!(script.contains("if (visibleModel) {"));
    assert!(script.contains("root.visibleModel = visibleModel;"));
    // After a long time without a model name let the host decide, so the badge does not stay on an old model.
    assert!(script.contains("const modelStickyMs = 15000;"));
    assert!(script.contains("let observedModelThisRender = null;"));
    assert!(script.contains("selectedModel: observedModelThisRender"));
}

#[test]
fn injection_badge_kind_maps_model_slug() {
    assert_eq!(
        injection_badge_kind_for_model(Some("deepseek-v4-pro")),
        InjectionBadgeKind::DeepSeekBalance
    );
    assert_eq!(
        injection_badge_kind_for_model(Some("qwen-max")),
        InjectionBadgeKind::CodexQuota
    );
    assert_eq!(
        injection_badge_kind_for_model(Some("gpt-5.4")),
        InjectionBadgeKind::CodexQuota
    );
    assert_eq!(
        injection_badge_kind_for_model(None),
        InjectionBadgeKind::CodexQuota
    );
    assert_eq!(
        normalize_injection_model_slug("DeepSeek V4 Pro").as_deref(),
        Some("deepseek-v4-pro")
    );
    assert_eq!(
        selected_model_from_cdp_response(&json!({
            "result": { "result": { "value": { "selectedModel": "gpt-5.4" } } }
        }))
        .as_deref(),
        Some("gpt-5.4")
    );
}

#[test]
fn five_hour_only_quota_is_not_relabelled_as_weekly() {
    let script = api_service_script(
        &QuotaResponse {
            weekly_remaining_percent: None,
            five_hour_remaining_percent: Some(63),
            account_count: Some(2),
            ..QuotaResponse::default()
        },
        &[],
        InjectionBadgeKind::CodexQuota,
        None,
    );
    assert!(script.contains("const weeklyPercent = null"));
    assert!(script.contains("const fiveHourPercent = 63"));
}

#[test]
fn empty_pool_quota_displays_unknown_windows_and_keeps_account_detail_counts() {
    let quota = QuotaResponse::empty_pool();
    assert_eq!(quota.account_count, Some(0));

    let script = api_service_script(&quota, &[], InjectionBadgeKind::CodexQuota, None);
    assert!(script.contains("const accountCount = 0"));
    assert!(script.contains("const fiveHourPercent = null"));
    assert!(script.contains("const weeklyPercent = null"));
    // The quota bar shows unknown while the details keep the real account figures.
    let summary = script
        .split("const fields = [];")
        .nth(1)
        .unwrap()
        .split("const nextHtml")
        .next()
        .unwrap();
    assert!(summary.contains("Number.isFinite(fiveHourPercent)"));
    assert!(summary.contains("Number.isFinite(weeklyPercent)"));
    assert!(!summary.contains("accountCount"));
    assert!(script.contains("const availableText = \"Tốt 0/0\""));
}

#[test]
fn empty_pool_response_clears_zero_placeholders_and_preserves_real_exhaustion() {
    let quota: QuotaResponse = serde_json::from_value(json!({
        "accountCount": 0, "fiveHourRemainingPercent": 0, "weeklyRemainingPercent": 0,
        "fiveHourCapacityPercent": 0, "weeklyCapacityPercent": 0,
    })).unwrap();
    let quota = quota.normalize_empty_pool();

    assert_eq!(quota.account_count, Some(0));
    assert_eq!(quota.five_hour_remaining_percent, None);
    assert_eq!(quota.weekly_remaining_percent, None);
    let exhausted: QuotaResponse = serde_json::from_value(json!({
        "accountCount": 1, "fiveHourRemainingPercent": 0, "weeklyRemainingPercent": 0,
    })).unwrap();
    let script = api_service_script(
        &exhausted.normalize_empty_pool(), &[], InjectionBadgeKind::CodexQuota, None,
    );
    assert!(script.contains("const fiveHourPercent = 0"));
    assert!(script.contains("const weeklyPercent = 0"));
    let provider_only: QuotaResponse = serde_json::from_value(json!({
        "accountCount": 0,
        "providerQuotas": [{"name": "Fixture relay", "remaining": 94, "total": 100, "unit": "%", "unlimited": false, "status": "ready"}],
    })).unwrap();
    assert_eq!(provider_only.normalize_empty_pool().provider_quotas[0].name, "Fixture relay");
}

#[test]
fn quota_capacity_fields_remain_optional_but_do_not_drive_display_colors() {
    let legacy: QuotaResponse = serde_json::from_value(json!({
        "fiveHourRemainingPercent": 295, "accountCount": 4, "plans": [],
    }))
    .unwrap();
    let legacy_script = api_service_script(&legacy, &[], InjectionBadgeKind::CodexQuota, None);
    assert!(legacy_script.contains("const fiveHourPercent = 295"));
    assert!(!legacy_script.contains("quotaRatio"));
    let current: QuotaResponse = serde_json::from_value(json!({
        "fiveHourRemainingPercent": 295, "fiveHourCapacityPercent": 300,
        "weeklyRemainingPercent": 240, "weeklyCapacityPercent": 300,
        "accountCount": 4, "plans": [],
    }))
    .unwrap();
    let current_script =
        api_service_script(&current, &[], InjectionBadgeKind::CodexQuota, None);
    assert!(current_script.contains("const fiveHourPercent = 295"));
    assert!(current_script.contains("const weeklyPercent = 240"));
    assert!(!current_script.contains("quotaRatio"));
}

#[test]
fn cdp_response_extracts_refresh_request_token() {
    let response = json!({
        "id": 1,
        "result": {
            "result": {
                "type": "object",
                "value": {"refreshRequestToken": "request-123"}
            }
        }
    });
    assert_eq!(
        refresh_request_token_from_cdp_response(&response).as_deref(),
        Some("request-123")
    );
    assert!(refresh_request_token_from_cdp_response(&json!({"id": 1})).is_none());
}

#[test]
fn auth_diagnostic_cdp_websocket_must_be_loopback_and_same_port() {
    assert!(is_safe_cdp_websocket_url(
        "ws://127.0.0.1:9333/devtools/page/1",
        9333
    ));
    assert!(is_safe_cdp_websocket_url(
        "ws://[::1]:9333/devtools/page/1",
        9333
    ));
    assert!(!is_safe_cdp_websocket_url(
        "ws://192.168.1.2:9333/devtools/page/1",
        9333
    ));
    assert!(!is_safe_cdp_websocket_url(
        "ws://127.0.0.1:9444/devtools/page/1",
        9333
    ));
}

#[test]
fn auth_diagnostic_observation_only_reports_safe_page_state() {
    let target = CdpTarget {
        target_id: "page-1".to_string(),
        target_type: "page".to_string(),
        url: "app://-/index.html".to_string(),
        websocket_url: Some("ws://127.0.0.1:9333/devtools/page/1".to_string()),
    };
    let snapshot = AuthPageSnapshot {
        route: "/login".to_string(),
        title: "ChatGPT".to_string(),
        ready_state: "complete".to_string(),
        ..AuthPageSnapshot::default()
    };
    let observed = auth_diagnostic_observation(&[target], Some(snapshot));

    assert!(observed.cdp_available);
    assert_eq!(observed.target_count, 1);
    assert_eq!(observed.route, "/login");
    assert!(observed.login_signal());
}

#[test]
fn auth_diagnostic_requires_route_or_complete_login_ui_signal() {
    assert!(!AUTH_DIAGNOSTIC_SCRIPT.contains("innerText"));
    assert!(!AUTH_DIAGNOSTIC_SCRIPT.contains("loginText"));
    assert!(is_official_login_route("/login"));
    assert!(is_official_login_route("/login/"));
    assert!(!is_official_login_route("/auth/login"));
    assert!(!is_official_login_route("/index.html"));
    assert!(has_login_route_markers(&[
        "login_title".to_string(),
        "login_primary_action".to_string(),
    ]));
    assert!(!has_login_route_markers(&["login_title".to_string()]));
    let target = CdpTarget {
        target_id: "page-1".to_string(),
        target_type: "page".to_string(),
        url: "app://-/index.html".to_string(),
        websocket_url: Some("ws://127.0.0.1:9333/devtools/page/1".to_string()),
    };
    let normal_page = AuthPageSnapshot {
        route: "/index.html".to_string(),
        title: "Sign in to ChatGPT".to_string(),
        ready_state: "complete".to_string(),
        ..AuthPageSnapshot::default()
    };
    let observed = auth_diagnostic_observation(&[target], Some(normal_page));
    assert!(!observed.login_signal());

    let login_page = AuthPageSnapshot {
        route: "/index.html".to_string(),
        login_ui_signal: true,
        login_ui_markers: vec![
            "login_title".to_string(),
            "login_primary_action".to_string(),
        ],
        ..AuthPageSnapshot::default()
    };
    let observed = auth_diagnostic_observation(&[], Some(login_page));
    assert!(observed.login_signal());
    assert!(observed.login_ui_signal);
}

#[test]
fn auth_diagnostic_ignores_non_codex_targets() {
    let codex_target = CdpTarget {
        target_id: "codex".to_string(),
        target_type: "page".to_string(),
        url: "app://-/index.html".to_string(),
        websocket_url: None,
    };
    let external_target = CdpTarget {
        target_id: "external".to_string(),
        target_type: "page".to_string(),
        url: "https://chatgpt.com/auth/login".to_string(),
        websocket_url: None,
    };
    assert!(is_codex_app_target(&codex_target));
    assert!(!is_codex_app_target(&external_target));
}

#[test]
fn auth_diagnostic_profile_identity_uses_account_id_before_email() {
    let mut account = CodexAccount::new(
        "local-account".to_string(),
        "expected@example.com".to_string(),
        CodexTokens {
            id_token: String::new(),
            access_token: String::new(),
            refresh_token: None,
        },
    );
    account.account_id = Some("chatgpt-account".to_string());
    account.user_id = Some("chatgpt-user".to_string());

    let matching = CodexOfficialOAuthIdentity {
        email: "different@example.com".to_string(),
        user_id: Some("chatgpt-user".to_string()),
        account_id: Some("chatgpt-account".to_string()),
        organization_id: None,
    };
    assert_eq!(
        compare_official_oauth_identity(&matching, &account),
        CodexOfficialOAuthIdentityMatch::Matched
    );

    let mismatched = CodexOfficialOAuthIdentity {
        account_id: Some("other-account".to_string()),
        ..matching.clone()
    };
    assert_eq!(
        compare_official_oauth_identity(&mismatched, &account),
        CodexOfficialOAuthIdentityMatch::Mismatched
    );

    let incomplete = CodexOfficialOAuthIdentity {
        email: "expected@example.com".to_string(),
        user_id: None,
        account_id: None,
        organization_id: None,
    };
    assert_eq!(
        compare_official_oauth_identity(&incomplete, &account),
        CodexOfficialOAuthIdentityMatch::Unknown
    );
}

#[test]
fn auth_network_diagnostics_redact_credentials_and_queries() {
    assert_eq!(
        super::sanitize_cdp_url(
            "https://auth.openai.com/oauth/token?client_secret=secret&code=oauth-code"
        ),
        "https://auth.openai.com/oauth/token?<redacted-query>"
    );
    let headers = sanitize_cdp_headers(Some(&json!({
        "authorization": "Bearer secret",
        "cookie": "session=secret",
        "x-api-key": "secret-api-key",
        "session_token": "secret-session-token",
        "x-request-id": "request-1"
    })));
    assert_eq!(headers["authorization"], "<redacted>");
    assert_eq!(headers["cookie"], "<redacted>");
    assert_eq!(headers["x-api-key"], "<redacted>");
    assert_eq!(headers["session_token"], "<redacted>");
    assert_eq!(headers["x-request-id"], "request-1");
}

#[test]
fn auth_network_diagnostics_extract_redacted_json_error_body() {
    let body = json!({
        "error": "refresh_token_reused",
        "access_token": "eyJsecret",
        "message": "reauth required"
    });
    let response = json!({
        "result": {"body": serde_json::to_string(&body).expect("body")}
    });
    let preview = cdp_body_preview(&response).expect("preview");
    assert!(preview.contains("refresh_token_reused"));
    assert!(preview.contains("<redacted>"));
    assert!(!preview.contains("eyJsecret"));
}

#[test]
fn auth_network_diagnostics_matches_official_relogin_signals() {
    let invalid_refresh = json!({
        "result": {"body": r#"{"error":{"code":"invalid_refresh_token","message":"Invalid refresh token."}}"#}
    });
    assert_eq!(
        cdp_auth_signal(&invalid_refresh),
        Some("invalid_refresh_token")
    );

    let auth_error = json!({
        "result": {"body": r#"{"data":{"reason":"cloudRequirements","errorCode":"Auth"}}"#}
    });
    assert_eq!(cdp_auth_signal(&auth_error), Some("auth_error_code"));

    let relogin = json!({
        "result": {"body": r#"{"data":{"reason":"cloudConfigBundle","action":"relogin"}}"#}
    });
    assert_eq!(cdp_auth_signal(&relogin), Some("relogin_action"));

    let normal = json!({
        "result": {"body": r#"{"data":{"reason":"cloudRequirements"}}"#}
    });
    assert_eq!(cdp_auth_signal(&normal), None);
}

#[test]
fn auth_network_diagnostics_marks_relevant_endpoints() {
    assert!(is_auth_diagnostic_url(
        "https://chatgpt.com/backend-api/cloudRequirements"
    ));
    assert!(is_auth_diagnostic_url(
        "https://auth.openai.com/oauth/token"
    ));
    assert!(!is_auth_diagnostic_url("https://example.com/assets/app.js"));
}

#[test]
fn auth_network_diagnostics_captures_auth_body_even_for_success_status() {
    assert!(should_capture_cdp_response_body(
        "https://chatgpt.com/backend-api/cloudRequirements",
        200
    ));
    assert!(should_capture_cdp_response_body(
        "https://chatgpt.com/backend-api/conversations",
        401
    ));
    assert!(!should_capture_cdp_response_body(
        "https://chatgpt.com/backend-api/conversations",
        200
    ));
}

#[test]
fn auth_diagnostic_extracts_only_known_official_error_signals() {
    assert_eq!(
        auth_diagnostic_error_signal("401 Unauthorized: invalid_refresh_token"),
        Some("invalid_refresh_token")
    );
    assert_eq!(
        auth_diagnostic_error_signal("Invalid refresh token."),
        Some("invalid_refresh_token")
    );
    assert_eq!(
        auth_diagnostic_error_signal("auth_status_result nullReason=auth_token_missing"),
        Some("auth_token_missing")
    );
    assert_eq!(
        auth_diagnostic_error_signal("no_token_attached"),
        Some("no_token_attached")
    );
    assert_eq!(
        auth_diagnostic_error_signal("requiresOpenaiAuth=true"),
        Some("requiresOpenaiAuth")
    );
    assert_eq!(auth_diagnostic_error_signal("ordinary 401 response"), None);
    assert_eq!(auth_diagnostic_error_signal("ERR_SSL_PROTOCOL_ERROR"), None);
}

#[test]
fn auth_diagnostic_reads_console_argument_values_without_logging_them() {
    let params = json!({
        "args": [
            {"type": "string", "value": "app_server_connection.auth_status_result"},
            {"type": "string", "value": "code=invalid_refresh_token"}
        ]
    });
    assert_eq!(
        cdp_console_auth_signal(&params),
        Some("invalid_refresh_token")
    );

    let nested = json!({
        "args": [{"type": "object", "description": "{\"requiresOpenaiAuth\":true}"}]
    });
    assert_eq!(cdp_console_auth_signal(&nested), Some("requiresOpenaiAuth"));
    assert_eq!(
        cdp_console_auth_signal(&json!({"args": [{"value": "Bearer eyJsecret"}]})),
        None
    );
}

#[test]
fn app_server_auth_snapshot_never_contains_auth_contents() {
    let directory = std::env::temp_dir().join(format!(
        "cockpit-codex-app-server-diagnostic-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("create diagnostic directory");
    std::fs::write(
        directory.join("auth.json"),
        r#"{"access_token":"secret-access","refresh_token":"secret-refresh"}"#,
    )
    .expect("write diagnostic auth");

    let snapshot = app_server_auth_file_snapshot(&directory);
    assert!(snapshot.starts_with("exists=true,size="));
    assert!(snapshot.contains("sha256="));
    assert!(!snapshot.contains("secret-access"));
    assert!(!snapshot.contains("secret-refresh"));
    let _ = std::fs::remove_dir_all(directory);
}

#[test]
fn device_restriction_cdp_requires_official_auth_endpoint_and_explicit_error() {
    let response = json!({"result":{"body":r#"{"error":{"message":"Device limit reached"}}"#}});
    assert!(super::official_device_limit_response("https://chatgpt.com/backend-api/accounts/check/v4", &response));
    for url in ["https://example.org/backend-api/accounts/check/v4", "https://chatgpt.com.evil.test/backend-api/accounts/check/v4",
        "http://chatgpt.com/backend-api/accounts/check/v4", "https://chatgpt.com/backend-api/conversation"] {
        assert!(!super::official_device_limit_response(url, &response));
    }
    assert!(!super::official_device_limit_response("https://chatgpt.com/backend-api/accounts/check/v4", &json!({"result":{"body":"unauthorized"}})));
}

#[test]
fn device_restriction_does_not_assign_another_login_to_the_profile_account() {
    let known = super::ProfileOAuthIdentityObservation::Matched {
        account_id: "local-a".into(),
        observed: CodexOfficialOAuthIdentity { email: "fixture@example.test".into(), user_id: None,
            account_id: Some("remote-a".into()), organization_id: None },
    };
    assert_eq!(super::confirmed_device_limit_subject(&known, &known, Some("remote-a")), Some("local-a".into()));
    assert_eq!(super::confirmed_device_limit_subject(&known, &known, None), None);
    assert_eq!(super::confirmed_device_limit_subject(&known, &known, Some("remote-b")), None);
    let unknown = super::ProfileOAuthIdentityObservation::Unknown { account_id: None, reason: "test" };
    assert_eq!(super::confirmed_device_limit_subject(&known, &unknown, Some("remote-a")), None);
}
