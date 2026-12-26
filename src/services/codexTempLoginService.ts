import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { CodexAccount } from '../types/codex';

/**
 * Temporary sign-in through the official client:
 * the credentials are read after it closes; a failed import keeps them for a retry.
 */
export type CodexTempLoginPhase =
  | 'preparing'
  | 'launching'
  | 'waiting-login'
  | 'importing'
  | 'closing'
  | 'cleaning'
  | 'completed'
  | 'failed'
  | 'cancelled';

export interface CodexTempLoginProgress {
  sessionId: string;
  phase: CodexTempLoginPhase;
  progress: number;
  accountId?: string | null;
  email?: string | null;
  /** Account sent with the completed stage, in the same form as in the account list. */
  account?: CodexAccount | null;
  /** Reason of a failure; for completed and cancelled a cleanup warning, retried later. */
  error?: string | null;
}

export interface CodexTempLoginSession {
  sessionId: string;
  profileDir: string;
}

export function retryCodexTempLoginImport(sessionId: string): Promise<CodexTempLoginSession> {
  return invoke('retry_codex_temp_login_import', { sessionId });
}

export interface CodexTempLoginCleanupFailure {
  path: string;
  error: string;
}

export interface CodexTempLoginCleanupReport {
  removed: string[];
  failed: CodexTempLoginCleanupFailure[];
}

export const CODEX_TEMP_LOGIN_PROGRESS_EVENT = 'codex:temp-login-progress';

/** Order of the steps shown for this sign-in. */
export const CODEX_TEMP_LOGIN_STEPS: CodexTempLoginPhase[] = [
  'preparing',
  'launching',
  'waiting-login',
  'closing',
  'importing',
  'cleaning',
];

/** The official client opens the browser itself and finishes the sign-in there. */
export async function startCodexTempLogin(): Promise<CodexTempLoginSession> {
  return await invoke<CodexTempLoginSession>('start_codex_temp_login');
}

export async function cancelCodexTempLogin(sessionId: string): Promise<void> {
  await invoke('cancel_codex_temp_login', { sessionId });
}

/** Cleans leftovers by hand; the startup and periodic checks normally do it. */
export async function cleanupCodexTempLoginArtifacts(): Promise<CodexTempLoginCleanupReport> {
  return await invoke<CodexTempLoginCleanupReport>('cleanup_codex_temp_login_artifacts');
}

export async function listenCodexTempLoginProgress(
  handler: (payload: CodexTempLoginProgress) => void,
): Promise<UnlistenFn> {
  return await listen<CodexTempLoginProgress>(CODEX_TEMP_LOGIN_PROGRESS_EVENT, (event) => {
    handler(event.payload);
  });
}
