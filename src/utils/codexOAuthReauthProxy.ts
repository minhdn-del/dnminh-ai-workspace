import type { CodexAccount } from '../types/codex';
import { canUseCodexOAuthAccountProxy } from './codexAccountProxy';
import { proxySummary } from './codexProxyPresentation';

/** Proxy description from the backend, with the same fields as the masked summary of an account. */
export interface CodexOAuthProxyUseSummary {
  protocol: string;
  server?: string;
  port?: number;
  name?: string;
  sourceName?: string;
  sourceId?: string;
  itemId?: string;
  groupId?: string | null;
  selectedName?: string | null;
}

/** Proxy used by this sign-in; `input` is given only when the address can be edited. */
export interface CodexOAuthProxyUse {
  source: 'account' | 'explicit';
  summary: CodexOAuthProxyUseSummary;
  input?: string;
}

/**
 * Whether a repeated sign-in starts with the account's effective proxy.
 *
 * Not for a first sign-in, and not for API cards, whose proxy only concerns the desktop launch.
 */
export function shouldDefaultReauthProxy(options: {
  active: boolean;
  account: CodexAccount | null | undefined;
}): boolean {
  if (!options.active || !options.account) return false;
  return canUseCodexOAuthAccountProxy(options.account);
}

/**
 * Proxy parameters of a sign-in.
 *
 * Switched off: nothing. Account proxy mode with an empty input: only the account id, and the backend resolves
 * own binding > unified proxy.
 */
export function oauthStartProxyArgs(options: {
  enabled: boolean;
  input: string;
  usesAccountExit: boolean;
  reauthAccountId: string;
}): { proxyUrl: string | null; reauthAccountId: string | null } {
  if (!options.enabled) return { proxyUrl: null, reauthAccountId: null };
  const input = options.input.trim();
  if (input) return { proxyUrl: input, reauthAccountId: null };
  const reauthAccountId = options.reauthAccountId.trim();
  if (options.usesAccountExit && reauthAccountId) {
    return { proxyUrl: null, reauthAccountId };
  }
  return { proxyUrl: null, reauthAccountId: null };
}

export interface OauthProxyStateAfterStart {
  enabled: boolean;
  usesAccountExit: boolean;
  /** Text of the confirmed proxy; null means that the account has none. */
  label: string | null;
  /** Address for the input box; null keeps what the user typed. */
  input: string | null;
}

/**
 * How the UI changes after the backend confirmed the proxy.
 *
 * Only account proxy mode changes it. Without an effective proxy the default route is used,
 * never the proxy of another account.
 */
export function oauthProxyUseAfterStart(options: {
  usesAccountExit: boolean;
  input: string;
  proxy: CodexOAuthProxyUse | null | undefined;
}): OauthProxyStateAfterStart | null {
  if (!options.usesAccountExit) return null;
  const proxy = options.proxy;
  if (!proxy) {
    return { enabled: false, usesAccountExit: false, label: null, input: null };
  }
  return {
    enabled: true,
    usesAccountExit: true,
    label: proxySummary(proxy.summary) || proxy.summary.protocol,
    input: proxy.input && !options.input.trim() ? proxy.input : null,
  };
}
