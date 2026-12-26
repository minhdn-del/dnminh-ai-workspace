/**
 * Formatting for the proxy pages.
 * Bytes use the same units as the activity panel (1024, B / KB / MB).
 */

/** Placeholder for missing or unreadable values. */
export const PROXY_UNKNOWN = '—';

function nonNegative(value: number): number {
  return Number.isFinite(value) && value > 0 ? value : 0;
}

function pad(value: number): string {
  return String(value).padStart(2, '0');
}

/** B / KB / MB in steps of 1024; invalid values count as 0 so `NaN B` never appears. */
export function formatProxyBytes(bytes: number): string {
  const value = nonNegative(bytes);
  if (value < 1024) return `${Math.round(value)} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  if (value < 1024 * 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(1)} MB`;
  return `${(value / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

/** Speeds use the same units with "per second" added. */
export function formatProxyRate(bytesPerSecond: number): string {
  return `${formatProxyBytes(bytesPerSecond)}/s`;
}

/** Connection age: `12s`, `1m 05s`, `2h 03m`, `1d 04h`. */
export function formatProxyDuration(milliseconds: number): string {
  const totalSeconds = Math.floor(nonNegative(milliseconds) / 1000);
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600) % 24;
  const days = Math.floor(totalSeconds / 86400);
  if (days > 0) return `${days}d ${pad(hours)}h`;
  if (hours > 0) return `${hours}h ${pad(minutes)}m`;
  if (minutes > 0) return `${minutes}m ${pad(seconds)}s`;
  return `${seconds}s`;
}

/** ISO string or milliseconds → milliseconds; null if unreadable, never `NaN`. */
export function proxyTimeMs(value: string | number | null | undefined): number | null {
  if (typeof value === 'number') return Number.isFinite(value) ? value : null;
  if (typeof value !== 'string' || !value.trim()) return null;
  const parsed = Date.parse(value);
  return Number.isFinite(parsed) ? parsed : null;
}

/** Local time of day, for the start of a connection. */
export function formatProxyClock(value: string | number | null | undefined): string {
  const at = proxyTimeMs(value);
  if (at === null) return PROXY_UNKNOWN;
  const date = new Date(at);
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

/** Local `YYYY-MM-DD HH:mm`, for update and expiry times. */
export function formatProxyDateTime(value: string | number | null | undefined): string {
  const at = proxyTimeMs(value);
  if (at === null) return PROXY_UNKNOWN;
  const date = new Date(at);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/**
 * Used share from 0 to 100 with one decimal.
 * Without a valid total it returns 0, so the caller hides the bar.
 */
export function proxyUsagePercent(used: number, total: number): number {
  const limit = nonNegative(total);
  if (limit <= 0) return 0;
  const ratio = (nonNegative(used) / limit) * 100;
  return Math.min(100, Math.round(ratio * 10) / 10);
}
