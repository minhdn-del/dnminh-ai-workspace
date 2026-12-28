import type { AgQuotaDisplayItem, UnifiedQuotaMetric } from '../../presentation/platformAccountPresentation';
import { quotaWindowText, uiLocale } from '../../utils/locale';

/** One quota window on an account card. */
export interface AccountMeter {
  key: string;
  /** "5 giờ", "Tuần", "Gemini 5 giờ". */
  label: string;
  /** 0 to 100, or null for a value that has no scale. */
  percent: number | null;
  /** What `percent` counts: what is left unless said otherwise. On screen it is always what has been used. */
  counts?: 'left' | 'used';
  /** Shown instead of the percentage. */
  text?: string;
  /** When it fills up again, from `refillClock`. */
  refill?: string;
  /** Takes the place of the refill time. */
  note?: string;
  /** Second small line, such as what was used through the API service. */
  extra?: string;
  title?: string;
}

/** Percentage left, whichever way the meter counts; null when it has no scale. */
export function quotaLeft(meter: Pick<AccountMeter, 'percent' | 'counts'>): number | null {
  if (meter.percent === null) return null;
  return meter.counts === 'used' ? 100 - meter.percent : meter.percent;
}

/** Percentage used, the one way a quota is shown. */
export function quotaUsed(meter: Pick<AccountMeter, 'percent' | 'counts'>): number | null {
  const left = quotaLeft(meter);
  return left === null ? null : 100 - left;
}

function toDate(value: string | number | null | undefined): Date | null {
  if (value == null || value === '') return null;
  // Codex and Claude give Unix seconds, some providers milliseconds, Antigravity an ISO text.
  const date = typeof value === 'number'
    ? new Date(value > 10_000_000_000 ? value : value * 1000)
    : new Date(value);
  return Number.isNaN(date.getTime()) ? null : date;
}

const HOUR_MS = 3_600_000;

/**
 * Moment a quota fills up again, as short as it can be said: "18:55" within 20 hours,
 * "thứ Ba" within a week, "05/01" later. Empty when unknown or already past.
 */
export function refillClock(value: string | number | null | undefined, now = Date.now()): string {
  const date = toDate(value);
  if (!date) return '';
  const wait = date.getTime() - now;
  if (wait <= 0) return '';
  const two = (part: number) => String(part).padStart(2, '0');
  const time = `${two(date.getHours())}:${two(date.getMinutes())}`;
  if (wait < 20 * HOUR_MS) return time;
  const vietnamese = uiLocale() === 'vi';
  // A day short of a week, so the name never means today.
  if (wait < 6 * 24 * HOUR_MS) {
    const day = date.toLocaleDateString(uiLocale(), { weekday: 'long' });
    return day.replace(/^Thứ/, 'thứ');
  }
  const day = two(date.getDate());
  const month = two(date.getMonth() + 1);
  return vietnamese ? `${day}/${month}` : `${month}/${day}`;
}

const clamp = (value: number) => Math.max(0, Math.min(100, Math.round(value)));

/** Codex windows; their percentage is what is left. */
export function metersFromMetrics(items: readonly UnifiedQuotaMetric[], now?: number): AccountMeter[] {
  return items.map((item) => {
    const refill = refillClock(item.resetAt, now);
    return {
      key: item.key,
      label: quotaWindowText(item.label),
      percent: item.showProgress === false ? null : clamp(item.progressPercent ?? item.percentage),
      text: item.showProgress === false ? item.valueText : undefined,
      refill: refill || undefined,
      note: refill ? undefined : item.resetText || undefined,
      title: [item.hintText, item.resetText].filter(Boolean).join('\n') || undefined,
    };
  });
}

const familyOrder = (key: string) => ['gemini:', 'claude:'].findIndex((family) => key.startsWith(family));

/** Antigravity windows, Gemini first. `texts` are the lines for a used-up week and a finished reset. */
export function antigravityMeters(
  items: readonly AgQuotaDisplayItem[],
  texts: { weeklyLimit: string; resetTitle: (resetTime: string) => string },
  now?: number,
): AccountMeter[] {
  const rank = (item: AgQuotaDisplayItem) => {
    const family = familyOrder(item.key);
    return family < 0 ? 2 : family;
  };
  return [...items].sort((a, b) => rank(a) - rank(b)).map((item) => ({
    key: item.key,
    label: quotaWindowText(item.label).replace(/ \((.+)\)$/, ' $1'),
    percent: item.blockedByWeekly ? 0 : clamp(item.percentage),
    refill: item.blockedByWeekly ? undefined : refillClock(item.resetTime, now) || undefined,
    note: item.blockedByWeekly ? texts.weeklyLimit : undefined,
    title: item.blockedByWeekly ? texts.weeklyLimit : texts.resetTitle(item.resetTime) || undefined,
  }));
}

/** "PRO" and "pro" read as "Pro"; other words stay as the service sent them. */
export const planName = (plan: string) =>
  plan.replace(/\b(free|go|plus|pro|ultra|max|team|business|enterprise|edu)\b/gi, (word) => word[0].toUpperCase() + word.slice(1).toLowerCase());
