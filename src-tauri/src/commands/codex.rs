use crate::models::codex::{
    CodexAccount, CodexApiModelMapping, CodexApiProviderMode, CodexAppSpeed, CodexAppSpeedConfig,
    CodexQuickConfig, CodexQuota, CodexTokens,
};
use crate::models::codex_local_access::{
    CodexLocalAccessAccountModelRule, CodexLocalAccessAccountWindowQuery,
    CodexLocalAccessAccountWindowStats, CodexLocalAccessAppendAccountsResult,
    CodexLocalAccessChatMessage, CodexLocalAccessChatResult, CodexLocalAccessClientBaseUrlHost,
    CodexLocalAccessCustomRoutingRule, CodexLocalAccessGatewayMode,
    CodexLocalAccessImageGenerationPolicy, CodexLocalAccessModelAlias,
    CodexLocalAccessModelPricing, CodexLocalAccessPortCleanupResult, CodexLocalAccessQuotaReserve,
    CodexLocalAccessRequestKind, CodexLocalAccessRoutingStrategy, CodexLocalAccessScope,
    CodexLocalAccessState, CodexLocalAccessTestFailure, CodexLocalAccessTestResult,
    CodexLocalAccessTimeoutPreset, CodexLocalAccessTimeouts, CodexLocalAccessUsageEventPage,
    CodexInstanceGatewayView,
};
use crate::modules::{
    account, cli_runtime, codex_account, codex_local_access, codex_oauth, codex_quota,
    codex_session_visibility, codex_speed, config, logger,
    process,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri::Emitter;
use tauri_plugin_opener::OpenerExt;

// The Codex commands are split into source fragments that are pulled in through include!, so module scope and command paths stay the same.
// - codex_account_commands.rs: accounts, sign-in, switching, import/export and quota.
// - codex_model_provider_commands.rs: provider settings, connection tests and usage.
// - codex_local_access_commands.rs: local API service, API keys and gateways.
include!("codex_account_commands.rs");
include!("codex_reset_automation_commands.rs");
include!("codex_path_recovery_commands.rs");
include!("codex_model_provider_commands.rs");
include!("codex_local_access_commands.rs");
include!("codex_temp_login_commands.rs");

include!("codex_recycle_bin_commands.rs");
