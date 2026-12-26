export const CODEX_WINDOW_FALLBACK_MINUTES = {
  primary: 5 * 60,
  secondary: 7 * 24 * 60,
} as const;

export interface CodexWindowStats {
  requestCount: number;
  inputTokens: number;
  cachedInputTokens: number;
  outputTokens: number;
  totalTokens: number;
  estimatedCostUsd: number;
  /** Billing of downstream users; not shown when the API service does not have it. */
  userCostUsd?: number | null;
}

/** From the start of the window until now: resetAt - window before the reset, resetAt after it. */
export function resolveCodexWindowStartSeconds(
  resetAt: number | null | undefined,
  windowMinutes: number | null | undefined,
  nowSeconds: number,
  fallbackMinutes: number,
): number {
  const durationMinutes =
    typeof windowMinutes === "number" && Number.isFinite(windowMinutes) && windowMinutes > 0
      ? windowMinutes
      : fallbackMinutes;
  const durationSeconds = Math.max(1, Math.round(durationMinutes * 60));
  if (typeof resetAt === "number" && Number.isFinite(resetAt)) {
    if (resetAt > nowSeconds) {
      return resetAt - durationSeconds;
    }
    return resetAt;
  }
  return nowSeconds - durationSeconds;
}

/**
 * request_logs.timestamp uses milliseconds like the statistics page,
 * but resetAt is in Unix seconds and must be converted.
 */
export function toCodexLocalAccessLogTimestamp(unixSeconds: number): number {
  if (!Number.isFinite(unixSeconds)) return 0;
  const value = Math.trunc(unixSeconds);
  if (Math.abs(value) >= 1_000_000_000_000) {
    return value;
  }
  return value * 1000;
}

export function buildCodexAccountWindowStatQueries(
  accountId: string,
  windows: Array<{
    id: string;
    resetTime?: number | null;
    windowMinutes?: number | null;
  }>,
  nowMs: number,
): Array<{
  accountId: string;
  windowKey: string;
  startAt: number;
  endAt: number;
}> {
  const nowSeconds = Math.floor(nowMs / 1000);
  return windows.flatMap((window) => {
    if (window.id !== "primary" && window.id !== "secondary") {
      return [];
    }
    const startSeconds = resolveCodexWindowStartSeconds(
      window.resetTime,
      window.windowMinutes,
      nowSeconds,
      window.id === "secondary"
        ? CODEX_WINDOW_FALLBACK_MINUTES.secondary
        : CODEX_WINDOW_FALLBACK_MINUTES.primary,
    );
    return [
      {
        accountId,
        windowKey: window.id,
        startAt: toCodexLocalAccessLogTimestamp(startSeconds),
        endAt: nowMs,
      },
    ];
  });
}

export function sessionUsageTotalsToWindowStats(
  totals?: {
    requestCount?: number;
    inputTokens?: number;
    cachedInputTokens?: number;
    outputTokens?: number;
    totalTokens?: number;
    estimatedCostUsd?: number;
  } | null,
): CodexWindowStats {
  return {
    requestCount: totals?.requestCount ?? 0,
    inputTokens: totals?.inputTokens ?? 0,
    cachedInputTokens: totals?.cachedInputTokens ?? 0,
    outputTokens: totals?.outputTokens ?? 0,
    totalTokens: totals?.totalTokens ?? 0,
    estimatedCostUsd: totals?.estimatedCostUsd ?? 0,
  };
}

/** Like formatCompactNumber of Sub2API: K/M/B with one decimal; request counts stop at M. */
export function formatCodexCompactNumber(
  value: number | null | undefined,
  options?: { allowBillions?: boolean },
): string {
  if (value == null || !Number.isFinite(value)) return "0";
  const abs = Math.abs(value);
  const allowBillions = options?.allowBillions !== false;
  if (allowBillions && abs >= 1_000_000_000) {
    return `${(value / 1_000_000_000).toFixed(1)}B`;
  }
  if (abs >= 1_000_000) return `${(value / 1_000_000).toFixed(1)}M`;
  if (abs >= 1_000) return `${(value / 1_000).toFixed(1)}K`;
  return String(Math.trunc(value));
}

export function formatCodexWindowTokenCount(value: number): string {
  return formatCodexCompactNumber(value);
}

export function formatCodexWindowRequestCount(value: number): string {
  return formatCodexCompactNumber(value, { allowBillions: false });
}

/** Sub2API costs always use toFixed(2), never <$0.01. */
export function formatCodexWindowCostAmount(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "0.00";
  return value.toFixed(2);
}

export function formatCodexWindowCostUsd(value: number): string {
  return `$${formatCodexWindowCostAmount(value)}`;
}

export function formatCodexWindowAccountEstimate(value: number): string {
  return `A ≈${formatCodexWindowCostUsd(value)}`;
}

/**
 * Estimates the value of a full quota from the cost so far.
 *
 * The percentage is what is left, so used = 100 - left.
 * Example: 96% left (4% used) and $0.56 → about $14.00.
 * Returns null without cost or usage, and the caller hides it.
 */
export function estimateCodexWindowFullCostUsd(
  stats?: Pick<CodexWindowStats, "estimatedCostUsd"> | null,
  remainingPercent?: number | null,
): number | null {
  const cost = stats?.estimatedCostUsd ?? 0;
  const percent =
    typeof remainingPercent === "number" && Number.isFinite(remainingPercent)
      ? remainingPercent
      : 100;
  if (!Number.isFinite(cost) || cost <= 0) {
    return null;
  }
  const consumedPercent = Math.min(Math.max(100 - percent, 0), 100);
  // With too little usage the estimate is far off, so do not show it.
  if (consumedPercent < 1) {
    return null;
  }
  const estimate = cost / (consumedPercent / 100);
  return Number.isFinite(estimate) ? estimate : null;
}

export function hasVisibleCodexWindowStats(
  stats?: CodexWindowStats | null,
): boolean {
  if (!stats) return false;
  return stats.requestCount > 0 || stats.totalTokens > 0;
}

export function formatCodexWindowStatsText(stats: CodexWindowStats): string {
  const parts = [
    `${formatCodexWindowRequestCount(stats.requestCount)} req`,
    formatCodexWindowTokenCount(stats.totalTokens),
    formatCodexWindowAccountEstimate(stats.estimatedCostUsd),
  ];
  if (stats.userCostUsd != null) {
    parts.push(`U $${formatCodexWindowCostAmount(stats.userCostUsd)}`);
  }
  return parts.join(" · ");
}
