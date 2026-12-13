use super::*;
use std::time::Duration;

/// The instance selector and API activation must obey the same protection as
/// the account overview. These entry points reject instead of silently stopping
/// work when activity cannot be read; the existing account switch offers a wait.
pub(crate) async fn require_target_idle_for_switch(target: &CodexInstanceStartTarget) -> Result<(), String> {
    let check = async {
        match profile_runtime_switch_block_reason(target.user_data_dir.clone()).await {
            None => Ok(()),
            Some("desktop_busy" | "cli_busy") => Err("CODEX_SWITCH_SESSION_BUSY".to_string()),
            Some(_) => Err("CODEX_SWITCH_ACTIVITY_UNKNOWN".to_string()),
        }
    };
    tokio::time::timeout(Duration::from_secs(8), check).await
        .unwrap_or_else(|_| Err("CODEX_SWITCH_ACTIVITY_UNKNOWN".to_string()))
}

/// Settings describe the next launch, not every process currently using this
/// profile. Always observe both desktop and independent CLI consumers before
/// changing shared credentials or stopping their routing gateways.
pub(crate) async fn profile_runtime_switch_block_reason(home: PathBuf) -> Option<&'static str> {
    use cli_resume::CliActivity;
    use modules::codex_app_injection::DesktopActivity;

    let profile = home.clone();
    let roots = tauri::async_runtime::spawn_blocking(move || {
        modules::process::managed_codex_desktop_pids(profile.to_string_lossy().as_ref())
    }).await;
    let Ok(Ok(roots)) = roots else {
        return Some("desktop_activity_unknown");
    };
    let (desktop, cli) = tokio::join!(
        modules::codex_app_injection::observed_desktop_activity(roots.clone()),
        cli_resume::profile_cli_activity(home, roots),
    );
    crate::commands::codex::switch_safety::combine_profile_block_reasons(
        match desktop {
            DesktopActivity::Idle => None,
            DesktopActivity::Busy => Some("desktop_busy"),
            DesktopActivity::Unknown => Some("desktop_activity_unknown"),
        },
        match cli {
            CliActivity::Idle => None,
            CliActivity::Busy => Some("cli_busy"),
            CliActivity::Unknown => Some("cli_activity_unknown"),
        },
    )
}

pub(super) fn provider_binding_for_switch(bind_account_id: &str) -> Option<String> {
    modules::codex_account::load_account(bind_account_id)
        .filter(modules::codex_local_access::account_requires_provider_gateway)
        .and_then(|account| modules::codex_instance::provider_gateway_bind_account_id(&account.id))
}

pub(crate) async fn prepare_desktop_state_after_switch(
    instance_id: String,
    data_dir: PathBuf,
    previous_provider: Option<String>,
) -> bool {
    let result = tauri::async_runtime::spawn_blocking(move || {
        use modules::codex_session_visibility;

        if let Some(previous) = previous_provider {
            if codex_session_visibility::read_target_provider(&data_dir)? != previous {
                return codex_session_visibility::repair_session_visibility_for_instance(
                    &instance_id, &instance_id, &data_dir, true,
                    modules::config::get_user_config().codex_automatic_session_repair,
                ).map(|summary| summary.local_project_recovery_deferred);
            }
        }
        codex_session_visibility::prepare_desktop_project_state_after_switch(
            &instance_id, &data_dir,
        )
        .map(|_| false)
        .map_err(|error| format!("instance_id={instance_id}, error={error}"))
    })
    .await;
    match result {
        Ok(Ok(deferred)) => deferred,
        Ok(Err(error)) => {
            modules::logger::log_warn(&format!("[Codex Switch] desktop state preparation deferred: {error}"));
            true
        }
        Err(error) => {
            modules::logger::log_warn(&format!("[Codex Switch] desktop state preparation task failed: {error}"));
            true
        }
    }
}

#[tauri::command]
pub async fn codex_switch_instance_account(
    instance_id: String,
    bind_account_id: String,
    app_speed: Option<CodexAppSpeed>,
) -> Result<bool, String> {
    let target = resolve_codex_instance_start_target(&instance_id)?;
    let profile = &target.user_data_dir;
    let _lease = modules::codex_account::try_acquire_profile_mutation_lease(profile, "instance-switch")?;
    require_target_idle_for_switch(&target).await?;
    let previous_provider = modules::codex_session_visibility::read_target_provider(profile).ok();
    let bind_account_id = effective_provider_bind_account_id(&bind_account_id);
    let binding = provider_binding_for_switch(&bind_account_id)
        .unwrap_or_else(|| bind_account_id.into_owned());
    validate_instance_model_routing(Some(&binding), &target.launch_mode, target.model_routing.as_ref())?;

    if let Some(oauth_id) = modules::codex_account::oauth_account_id_for_runtime_binding(Some(&binding)) {
        modules::codex_account::prepare_account_for_instance_launch_preflight(&oauth_id)
            .await
            .map_err(|error| modules::codex_account::format_account_switch_error(&oauth_id, error))?;
    }
    // Preparation can take time. Never authorize a stop with a stale idle probe.
    require_target_idle_for_switch(&target).await?;
    modules::codex_app_injection::stop_for_profile(profile);
    if launch_mode_uses_desktop_runtime(&target.launch_mode) {
        let is_default = target.is_default;
        let profile = profile.to_string_lossy().into_owned();
        stop_runtime_for_start(StartRuntimeState::NeedsStop, move || {
            if is_default {
                modules::process::close_codex_default(20)
            } else {
                modules::process::close_codex_instances(&[profile], 20)
            }
        })
        .await?;
    }
    modules::codex_account::preserve_profile_oauth_before_replacement(
        profile,
        target.bind_account_id.as_deref(),
    )
    .await?;
    restore_mixed_model_gateway_when_disabled(profile, None).await?;
    inject_preflighted_bound_account_to_profile(profile, &binding).await?;
    if target.is_default {
        modules::codex_instance::update_default_pid(None)?;
    } else {
        modules::codex_instance::update_instance_pid(&instance_id, None)?;
    }
    let gateway_account_id = modules::codex_instance::parse_provider_gateway_bind_account_id(&binding);
    codex_update_instance(
        instance_id.clone(), None, None, None, Some(Some(binding)), None,
        Some(false), None, app_speed, None, Some(true),
    )
    .await?;
    if let Some(account_id) = gateway_account_id {
        modules::codex_cli_daemon::after_provider_gateway_profile_write(profile, &account_id);
    }
    if launch_mode_uses_desktop_runtime(&target.launch_mode) {
        return Ok(prepare_desktop_state_after_switch(instance_id, target.user_data_dir, previous_provider).await);
    }
    Ok(false)
}
