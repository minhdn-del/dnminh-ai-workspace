import type { AiBrowserProfileInput, AiBrowserProfileUpdate } from '../types/aiBrowser';

export function findLinkedAiBrowserProfile<T extends { id: string; archived: boolean }>(
  profiles: readonly T[], linkedId: string | null,
): T | undefined {
  return profiles.find((profile) => profile.id === linkedId && !profile.archived);
}

export const AI_BROWSER_COLORS = ['#1f5a43', '#376bb1', '#8b5ca6', '#b97138', '#b84c62', '#527778'] as const;

export function normalizeAiBrowserName(name: string): string {
  const value = name.trim();
  if (!value || [...value].length > 80 || /[\u0000-\u001f\u007f]/.test(value)) {
    throw new Error('AI_BROWSER_INVALID_NAME');
  }
  return value;
}

export function normalizeAiBrowserColor(color: string): string {
  if (!/^#[0-9a-f]{6}$/i.test(color)) throw new Error('AI_BROWSER_INVALID_COLOR');
  return color.toLowerCase();
}

export function normalizeAiBrowserProfile<T extends AiBrowserProfileInput | AiBrowserProfileUpdate>(input: T): T {
  return { ...input, name: normalizeAiBrowserName(input.name), color: normalizeAiBrowserColor(input.color) };
}

export function normalizeChatGptBookmark(title: string, value: string): { title: string; url: string } {
  const trimmedTitle = title.trim();
  if (!trimmedTitle || [...trimmedTitle].length > 160 || /[\u0000-\u001f\u007f]/.test(trimmedTitle)) {
    throw new Error('AI_BROWSER_INVALID_TITLE');
  }
  const raw = value.trim();
  if (!raw || raw.length > 4096 || /[\s\\\u0000-\u001f\u007f]/.test(raw)) throw new Error('AI_BROWSER_INVALID_URL');
  const authority = raw.match(/^https:\/\/([^/?#]+)/i)?.[1];
  if (!authority || authority.includes(':') || authority.includes('@')) throw new Error('AI_BROWSER_INVALID_URL');
  let url: URL;
  try { url = new URL(raw); } catch { throw new Error('AI_BROWSER_INVALID_URL'); }
  if (url.protocol !== 'https:' || url.hostname !== 'chatgpt.com' || url.port || url.username || url.password) {
    throw new Error('AI_BROWSER_INVALID_URL');
  }
  return { title: trimmedTitle, url: url.href };
}

const ERROR_KEYS: Record<string, string> = {
  AI_BROWSER_UNSUPPORTED: 'unsupported',
  AI_BROWSER_UNAVAILABLE: 'unavailable',
  AI_BROWSER_INVALID_NAME: 'invalidName',
  AI_BROWSER_INVALID_COLOR: 'invalidColor',
  AI_BROWSER_INVALID_ID: 'invalidProfile',
  AI_BROWSER_INVALID_URL: 'invalidUrl',
  AI_BROWSER_INVALID_TITLE: 'invalidTitle',
  AI_BROWSER_PROFILE_NOT_FOUND: 'profileNotFound',
  AI_BROWSER_PROFILE_ARCHIVED: 'profileArchived',
  AI_BROWSER_PROFILE_BUSY: 'profileBusy',
  AI_BROWSER_STORAGE: 'storage',
  AI_BROWSER_LINK_STORAGE: 'linkStorage',
  AI_BROWSER_LIMIT: 'limit',
  AI_BROWSER_LAUNCH_FAILED: 'launchFailed',
  AI_BROWSER_FOCUS_FAILED: 'focusFailed',
  AI_BROWSER_WINDOW_PENDING: 'windowPending',
};

export function aiBrowserErrorKey(error: unknown): string {
  const message = error instanceof Error ? error.message : String(error);
  const code = message.match(/\bAI_BROWSER_[A-Z_]+\b/)?.[0];
  return `aiBrowser.errors.${code ? ERROR_KEYS[code] ?? 'unknown' : 'unknown'}`;
}
