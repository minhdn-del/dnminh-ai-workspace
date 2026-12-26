import { uiLocale } from './locale';
export function formatSessionUsageCount(value: number): string {
  return Math.max(0, value || 0).toLocaleString(uiLocale());
}

/** Compact token count with K/M/B suffixes and the selected language's decimal mark. */
export function formatSessionUsageTokensShort(
  value: number,
  lang: string,
  compactDecimals: 1 | 2 = 1,
): string {
  if (!Number.isFinite(value) || value <= 0) return "0";
  const scaled = (size: number, digits: number, suffix: string) =>
    (value / size).toLocaleString(lang, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }) + suffix;
  if (value >= 1e9) return scaled(1e9, 2, "B");
  if (value >= 1e6) return scaled(1e6, 2, "M");
  if (value >= 1e3) return scaled(1e3, compactDecimals, "K");
  return value.toLocaleString(lang);
}

export function formatSessionUsageCostUsd(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value) || value <= 0) {
    return "$0.0000";
  }
  return `$${value.toFixed(4)}`;
}

export const SESSION_USAGE_SUMMARY_PENDING = "—";

export type SessionUsageSummaryLoadState =
  | "scanning"
  | "updating"
  | "ready"
  | "failed";

export type SessionUsageSummaryStatus = "scanning" | "updating" | null;

export function hasTrustedSessionUsageCache(
  report?: { lastSyncedAt?: number | null } | null,
): boolean {
  return (
    typeof report?.lastSyncedAt === "number" &&
    Number.isFinite(report.lastSyncedAt) &&
    report.lastSyncedAt > 0
  );
}

export function resolveSessionUsageSummaryStatus(
  loadState: SessionUsageSummaryLoadState,
  hasTrustedCache: boolean,
): SessionUsageSummaryStatus {
  if (loadState === "scanning" && !hasTrustedCache) return "scanning";
  if (loadState === "updating" && hasTrustedCache) return "updating";
  return null;
}
