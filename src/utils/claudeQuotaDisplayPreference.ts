import { previewDurableUiSetting, readDurableUiSetting } from './durableUiSettings';

import {
  getClaudeQuotaClass,
  getClaudeRemainingPercentage,
  getClaudeRemainingQuotaClass,
} from '../types/claude.ts';

const STORAGE_KEY = 'agtools.claude.quota_display_remaining.v2';
export const CLAUDE_QUOTA_DISPLAY_REMAINING_CHANGED_EVENT =
  'claude-quota-display-remaining-changed';

/** What is left, unless the settings ask for the used percent. */
export function isClaudeQuotaDisplayRemainingEnabled(): boolean {
  try {
    return readDurableUiSetting(STORAGE_KEY) !== '0';
  } catch {
    return true;
  }
}

export function setClaudeQuotaDisplayRemainingEnabled(enabled: boolean): void {
  previewDurableUiSetting(STORAGE_KEY, enabled ? '1' : '0');
}

export function resolveClaudeDisplayPercentage(usedPercent: number): number {
  if (isClaudeQuotaDisplayRemainingEnabled()) {
    return getClaudeRemainingPercentage(usedPercent);
  }
  if (!Number.isFinite(usedPercent)) return 0;
  return Math.max(0, Math.min(100, Math.round(usedPercent)));
}

/** Class for a raw used% value (warning tones always follow usage). */
export function resolveClaudeDisplayQuotaClass(usedPercent: number): string {
  if (isClaudeQuotaDisplayRemainingEnabled()) {
    return getClaudeRemainingQuotaClass(getClaudeRemainingPercentage(usedPercent));
  }
  return getClaudeQuotaClass(usedPercent);
}

/** Class for an already-resolved display percentage. */
export function resolveClaudeQuotaClassForDisplayValue(displayPercent: number): string {
  if (isClaudeQuotaDisplayRemainingEnabled()) {
    return getClaudeRemainingQuotaClass(displayPercent);
  }
  return getClaudeQuotaClass(displayPercent);
}
