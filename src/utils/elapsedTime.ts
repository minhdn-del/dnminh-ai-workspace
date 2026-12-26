const UNITS = [
  ['week', 604_800],
  ['day', 86_400],
  ['hour', 3_600],
  ['minute', 60],
] as const;

/** Age of a Unix timestamp (seconds) in its largest whole unit, such as "5 phút". Never below one minute. */
export function formatElapsedTime(timestamp: number, locale: string, now = Date.now()): string {
  const seconds = Math.max(60, Math.floor(now / 1000) - timestamp);
  const [unit, size] = UNITS.find(([, unitSize]) => seconds >= unitSize)!;
  return new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'narrow' })
    .format(Math.floor(seconds / size));
}

/** The same age as a phrase, such as "5 phút trước"; under one minute reads as "now". */
export function formatTimeAgo(timestamp: number, locale: string, now = Date.now()): string {
  const seconds = Math.floor(now / 1000) - timestamp;
  if (seconds < 60) {
    return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(0, 'second');
  }
  const [unit, size] = UNITS.find(([, unitSize]) => seconds >= unitSize)!;
  return new Intl.RelativeTimeFormat(locale, { style: 'short' }).format(-Math.floor(seconds / size), unit);
}
