/** Parsing helpers for account data from different sources. */

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value);
}

/** Also parses strings */
function toNumber(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  if (typeof value === 'string') {
    const n = Number(value.trim());
    return Number.isFinite(n) ? n : null;
  }
  return null;
}

/**
 * Any time value → Unix seconds.
 * - milliseconds are divided by 1000
 * - strings go through Number / Date.parse
 * - nested { seconds, unixSeconds, ... } are unpacked
 */
export function normalizeTimestamp(value: unknown): number | null {
  if (typeof value === 'string') {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const asNumber = Number(trimmed);
    if (Number.isFinite(asNumber)) {
      if (asNumber <= 0) return null;
      if (asNumber > 1e12) return Math.floor(asNumber / 1000);
      return Math.floor(asNumber);
    }
    const parsed = Date.parse(trimmed);
    if (Number.isFinite(parsed) && parsed > 0) return Math.floor(parsed / 1000);
    return null;
  }

  const n = toNumber(value);
  if (n != null) {
    if (n <= 0) return null;
    if (n > 1e12) return Math.floor(n / 1000);
    return Math.floor(n);
  }

  // Nested form { seconds, unixSeconds, ... }
  if (isRecord(value)) {
    const candidates = ['seconds', 'unixSeconds', 'unix', 'timestamp', 'value'];
    for (const key of candidates) {
      const ts = normalizeTimestamp(value[key]);
      if (ts != null) return ts;
    }
  }

  return null;
}
