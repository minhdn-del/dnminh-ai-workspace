/** Platforms deleted from the app. Older layouts, tray files and backups may still name them. */
const REMOVED_PLATFORM_IDS: readonly string[] = [
  'zed', 't3code', 'github_copilot', 'windsurf', 'kiro', 'cursor', 'grok', 'codebuddy', 'codebuddy_cn', 'qoder',
  'qoder_cn', 'zcode', 'trae', 'trae_solo', 'trae_cn', 'trae_solo_cn', 'workbuddy', 'workbuddy_ai', 'minimaxcode',
];

export function isRemovedPlatform(id: string): boolean {
  return REMOVED_PLATFORM_IDS.includes(id.trim().toLowerCase().replace(/-/g, '_'));
}

const REMOVED_ACCOUNT_ID = /^(?:t3code|zcode|codebuddy|workbuddy|minimax_code)_/;
const REMOVED_ACCOUNT_FIELDS = ['clerk_client_jwt', 'clerk_session_token', 'zcode_jwt_token'];
/** Fields a Codex account may share, so they only count once Codex has been ruled out. */
const REMOVED_ACCOUNT_FIELDS_AFTER_CODEX = [
  'windsurf_api_key', 'windsurf_auth_token', 'windsurf_plan_status', 'copilot_token', 'github_login', 'github_id',
  'user_raw', 'subscription_raw', 'plan_raw', 'kiro_auth_token_raw', 'kiro_usage_raw', 'login_provider',
  'cursor_auth_raw', 'cursor_usage_raw', 'membership_type', 'trae_auth_raw', 'trae_profile_raw', 'trae_server_raw',
  'auth_user_info_raw', 'auth_credit_usage_raw', 'credits_usage_percent', 'uid', 'enterprise_id',
  'dosage_notify_code', 'principal_id',
];

/** An account file of a removed platform must not be taken for one of a remaining platform. */
export function isRemovedPlatformAccount(sample: Record<string, unknown>, notCodex = false): boolean {
  if (typeof sample.id === 'string' && REMOVED_ACCOUNT_ID.test(sample.id.trim())) return true;
  if (REMOVED_ACCOUNT_FIELDS.some((field) => field in sample)) return true;
  if (sample.auth_mode === 'api_key' && 'api_key' in sample && 'provider' in sample) return true;
  return notCodex
    && (REMOVED_ACCOUNT_FIELDS_AFTER_CODEX.some((field) => field in sample) || ('quota_raw' in sample && 'provider' in sample));
}
