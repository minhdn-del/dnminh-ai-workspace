import { previewDurableUiSetting, readDurableUiSetting } from './durableUiSettings';

const CLAUDE_CLI_LAST_WORKING_DIR_KEY = 'agtools.claude.cli.last_working_dir';

/** Cleans a Claude CLI instance name so it is safe as a folder and file name. */
export function sanitizeClaudeCliInstanceName(value: string): string {
  return value.replace(/[\\/:*?"<>|]/g, ' ').replace(/\s+/g, ' ').trim() || 'Claude CLI';
}

/** Last working folder used for the Claude CLI, offered again next time. */
export function readLastClaudeCliWorkingDir(): string {
  try {
    return readDurableUiSetting(CLAUDE_CLI_LAST_WORKING_DIR_KEY)?.trim() || '';
  } catch {
    return '';
  }
}

/** Saves a valid Claude CLI working folder; a failure does not affect the launch. */
export function persistLastClaudeCliWorkingDir(value: string): void {
  const trimmed = value.trim();
  if (!trimmed) return;
  previewDurableUiSetting(CLAUDE_CLI_LAST_WORKING_DIR_KEY, trimmed);
}
