import { isClaudeDesktopOAuthAccount, type ClaudeAccount } from '../types/claude';
import type { PlatformId } from '../types/platform';

const PRIVATE_FIELDS = [
  'refresh_token', 'id_token', 'api_key', 'auth_raw', 'api_extra_env', 'claude_config_raw', 'claude_credentials_raw',
];

/** The startup cache supports display. Authentication and exports use the native account. */
export function toProviderAccountDisplayCache<T extends { id: string }>(account: T, platform: PlatformId): T {
  const cached: Record<string, unknown> = { ...account };
  if ('access_token' in cached) cached.access_token = '';
  for (const field of PRIVATE_FIELDS) delete cached[field];

  if (platform === 'claude_manager' && isClaudeDesktopOAuthAccount(account as T & ClaudeAccount)) {
    cached.auth_mode = 'desktop_oauth';
  }
  return cached as T;
}

/** A late startup cleanup must not overwrite a cache already refreshed by the host. */
export function replaceLegacyAccountDisplayCache(key: string, before: string, after: string): void {
  if (before === after) return;
  setTimeout(() => {
    try {
      if (localStorage.getItem(key) === before) localStorage.setItem(key, after);
    } catch {
      // The native account store remains authoritative when the cache is unavailable.
    }
  }, 0);
}
