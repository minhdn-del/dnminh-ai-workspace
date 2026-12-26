import { isCodexApiKeyAccount, type CodexAccount } from "../types/codex";

const SWITCH_AUTH_REQUIRED_PREFIX = "CODEX_SWITCH_AUTH_REQUIRED:";
const ACCESS_TOKEN_SAFETY_WINDOW_SECONDS = 5 * 60;

export interface CodexSwitchAuthFailure {
  accountId: string;
  reasonCode: string;
  apiOnlyAvailable: boolean;
  accessTokenExpiresAt: number | null;
  message: string;
}

export class CodexSwitchAccountError extends Error {
  readonly authFailure: CodexSwitchAuthFailure | null;

  constructor(message: string, authFailure: CodexSwitchAuthFailure | null) {
    super(message);
    this.name = "CodexSwitchAccountError";
    this.authFailure = authFailure;
  }
}

function normalizeOptionalTimestamp(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

export function parseCodexSwitchAuthFailure(
  error: unknown,
): CodexSwitchAuthFailure | null {
  const raw = String(error ?? "");
  const markerIndex = raw.indexOf(SWITCH_AUTH_REQUIRED_PREFIX);
  if (markerIndex < 0) return null;

  const payloadText = raw
    .slice(markerIndex + SWITCH_AUTH_REQUIRED_PREFIX.length)
    .trim();
  try {
    const payload = JSON.parse(payloadText) as Record<string, unknown>;
    const accountId =
      typeof payload.accountId === "string" ? payload.accountId.trim() : "";
    const message =
      typeof payload.message === "string" ? payload.message.trim() : "";
    if (!accountId || !message) return null;
    return {
      accountId,
      reasonCode:
        typeof payload.reasonCode === "string" && payload.reasonCode.trim()
          ? payload.reasonCode.trim()
          : "authorization_required",
      apiOnlyAvailable: payload.apiOnlyAvailable === true,
      accessTokenExpiresAt: normalizeOptionalTimestamp(
        payload.accessTokenExpiresAt,
      ),
      message,
    };
  } catch {
    return null;
  }
}

export function normalizeCodexSwitchError(error: unknown): CodexSwitchAccountError {
  const authFailure = parseCodexSwitchAuthFailure(error);
  const message = authFailure?.message || String(error).replace(/^Error:\s*/, "");
  return new CodexSwitchAccountError(message, authFailure);
}

export function getCodexJwtExpiration(token: string): number | null {
  const parts = token.trim().split(".");
  if (parts.length !== 3) return null;
  try {
    const normalized = parts[1].replace(/-/g, "+").replace(/_/g, "/");
    const padded = normalized.padEnd(Math.ceil(normalized.length / 4) * 4, "=");
    const payload = JSON.parse(atob(padded)) as { exp?: unknown };
    return typeof payload.exp === "number" && Number.isFinite(payload.exp)
      ? payload.exp
      : null;
  } catch {
    return null;
  }
}

/**
 * Once the server refused a quota or API request, the local JWT expiry no longer proves that the API works.
 * Match API request errors only, not an invalid refresh_token.
 */
export function isCodexApiServiceAuthRejected(
  account?: CodexAccount | null,
): boolean {
  const quotaError = account?.quota_error;
  if (!quotaError) return false;
  const raw = String(quotaError.message || "").trim();
  const lower = raw.toLowerCase();
  const code = String(quotaError.code || "").trim().toLowerCase();
  const refreshFailure =
    lower.includes("làm mới token") ||
    lower.includes("refresh_token") ||
    lower.includes("refresh token");
  const apiRequestUnauthorized =
    /api báo lỗi\s+(401|403)\b/i.test(raw) ||
    /(?:api|quota|usage)[^\n]{0,80}\b(401|403)\s+(?:unauthorized|forbidden)\b/i.test(
      raw,
    );
  if (apiRequestUnauthorized) return true;
  if (
    lower.includes("token_invalidated") ||
    lower.includes("invalid_token") ||
    lower.includes("your authentication token has been invalidated")
  ) {
    return !refreshFailure;
  }
  return (
    !refreshFailure &&
    (code === "token_invalidated" || code === "invalid_token")
  );
}

/** Same 5-minute safety margin as in the backend. */
export function isCodexApiOnlyAccessTokenUsable(
  account?: CodexAccount | null,
  nowSeconds = Math.floor(Date.now() / 1000),
): boolean {
  if (isCodexServerRevokedReauth(account)) return false;
  if (isCodexApiServiceAuthRejected(account)) return false;
  const token = account?.tokens?.access_token?.trim() || "";
  if (!token) return false;
  if (token.startsWith("at-")) return true;
  const expiresAt = getCodexJwtExpiration(token);
  return (
    expiresAt !== null &&
    expiresAt >= nowSeconds + ACCESS_TOKEN_SAFETY_WINDOW_SECONDS
  );
}

export function isCodexRefreshTokenReauthReason(reason?: string | null): boolean {
  const normalized = reason?.trim().toLowerCase() || "";
  if (!normalized) return false;
  // Refresh races, regional policy and local proxy failures do not invalidate login.
  if (isCodexRefreshTokenReusedReason(normalized) ||
      normalized.includes("unsupported_country_region_territory") ||
      /\bproxy_[a-z_]+\b/.test(normalized)) return false;
  return (
    /\b(?:refresh_token_expired|refresh_token_invalidated|token_invalidated|token_revoked|invalid_grant|invalid_refresh_token)\b/.test(normalized) ||
    normalized.includes("invalid refresh token") ||
    normalized.includes("authentication token has been invalidated") ||
    normalized.includes("đăng nhập codex đã bị máy chủ thu hồi") ||
    ((normalized.includes("status=401") || normalized.includes("401 unauthorized")) &&
      !/proxy|certificate|\btls\b|\bssl\b/.test(normalized) &&
      (normalized.includes("refresh") || normalized.includes("làm mới") || normalized.includes("đăng nhập codex không hợp lệ")))
  );
}

/** An old refresh_token_reused state no longer affects display, switching or availability. */
export function isCodexRefreshTokenReusedReason(
  reason?: string | null,
): boolean {
  const normalized = reason?.trim().toLowerCase() || "";
  return (
    normalized.includes("refresh_token_reused") ||
    normalized.includes("refresh token has been reused") ||
    normalized.includes("refresh_token đã được ứng dụng hoặc phiên bản khác dùng")
  );
}

export function isCodexRefreshTokenReusedAccount(
  account?: CodexAccount | null,
): boolean {
  if (!account) return false;
  return (
    isCodexRefreshTokenReusedReason(account.reauth_reason) ||
    isCodexRefreshTokenReusedReason(account.quota_error?.code) ||
    isCodexRefreshTokenReusedReason(account.quota_error?.message)
  );
}

export function isCodexIdTokenReauthReason(reason?: string | null): boolean {
  const normalized = reason?.trim().toLowerCase() || "";
  if (!normalized.includes("id_token")) return false;
  return (
    normalized.includes("hết hạn") ||
    normalized.includes("không hợp lệ") ||
    normalized.includes("expired") ||
    normalized.includes("invalid") ||
    normalized.includes("missing")
  );
}

/**
 * If the server revoked the sign-in, this state comes before all others.
 * refresh_token cannot fix it, so do not show it as "API still works for now".
 */
export function isCodexServerRevokedReauth(
  account?: CodexAccount | null,
): boolean {
  if (!account) return false;
  const reason = String(account.reauth_reason || "").trim().toLowerCase();
  const quotaCode = String(account.quota_error?.code || "")
    .trim()
    .toLowerCase();
  return (
    reason.includes("refresh_token_invalidated") ||
    reason.includes("token_invalidated") ||
    reason.includes("authentication token has been invalidated") ||
    reason.includes("bị máy chủ thu hồi") ||
    quotaCode === "refresh_token_invalidated" ||
    quotaCode === "token_invalidated"
  );
}

/** The sign-in button depends on the account state, not on an error code inside the message. */
export function isCodexAccountReauthRequired(
  account: CodexAccount,
): boolean {
  return (
    !isCodexApiKeyAccount(account) &&
    !isCodexRefreshTokenReusedAccount(account) &&
    (account.requires_reauth === true || isCodexServerRevokedReauth(account))
  );
}

export function isCodexRefreshTokenNoticeOnly(
  account?: CodexAccount | null,
  nowSeconds = Math.floor(Date.now() / 1000),
): boolean {
  return Boolean(
    account?.requires_reauth &&
      isCodexRefreshTokenReauthReason(account.reauth_reason) &&
      isCodexApiOnlyAccessTokenUsable(account, nowSeconds),
  );
}

export function isCodexApiUsableReauthNotice(
  account?: CodexAccount | null,
  nowSeconds = Math.floor(Date.now() / 1000),
): boolean {
  return Boolean(
    account?.requires_reauth &&
      (isCodexRefreshTokenReauthReason(account.reauth_reason) ||
        isCodexIdTokenReauthReason(account.reauth_reason)) &&
      isCodexApiOnlyAccessTokenUsable(account, nowSeconds),
  );
}
