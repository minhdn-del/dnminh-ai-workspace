export const APP_PATH_LABELS = {
  codex: 'Codex',
  claude: 'Claude Desktop',
  vscode: 'VS Code',
  opencode: 'OpenCode',
  antigravity: 'Antigravity',
} as const;

export type LaunchPathApp = keyof typeof APP_PATH_LABELS;

export function isLaunchPathApp(app: string): app is LaunchPathApp {
  return Object.prototype.hasOwnProperty.call(APP_PATH_LABELS, app);
}

export function readMissingLaunchPathApp(error: unknown): LaunchPathApp | undefined {
  const code = String(error).replace(/^Error: /, '');
  const app = code.match(/^APP_PATH_(?:NOT_FOUND|MISSING_AFTER_SWITCH):([a-z_]+)$/)?.[1];
  return app && isLaunchPathApp(app) ? app : undefined;
}

export const INSTANCE_START_COMMANDS: Partial<Record<LaunchPathApp, string>> = {
  claude: 'claude_start_instance',
};

export const LAUNCH_ONLY_COMMANDS: Partial<Record<LaunchPathApp, string>> = {
  opencode: 'launch_opencode_current',
};
