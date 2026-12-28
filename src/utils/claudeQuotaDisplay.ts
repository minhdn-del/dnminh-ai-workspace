import { getClaudeQuotaClass } from '../types/claude.ts';

/** Claude reports what has been used, and that is what is shown. */
export function resolveClaudeDisplayPercentage(usedPercent: number): number {
  return Number.isFinite(usedPercent) ? Math.max(0, Math.min(100, Math.round(usedPercent))) : 0;
}

export const resolveClaudeDisplayQuotaClass = (usedPercent: number): string => getClaudeQuotaClass(usedPercent);
