export type Page =
  | 'dashboard'
  | 'agent-hub'
  | 'ai-browser'
  | 'overview'
  | 'antigravity-usage'
  | 'token-usage'
  | 'codex'
  | 'claude'
  | 'claude-cli'
  | 'codex-api-service'
  | 'codex-instances'
  | 'instances'
  | 'accounts'
  | 'settings';

/** Pages the tray may navigate to after the main window is recreated. */
export const MAIN_WINDOW_NAVIGABLE_PAGES: readonly Page[] = [
  'dashboard',
  'agent-hub',
  'ai-browser',
  'overview',
  'antigravity-usage',
  'token-usage',
  'codex',
  'claude',
  'claude-cli',
  'codex-api-service',
  'settings',
] as const;

export function isMainWindowNavigablePage(page: string): page is Page {
  return (MAIN_WINDOW_NAVIGABLE_PAGES as readonly string[]).includes(page);
}
