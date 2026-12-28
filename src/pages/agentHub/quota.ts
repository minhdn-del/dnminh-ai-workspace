import type { Identity } from './hub';

type Quota = NonNullable<Identity['quota']>;
export type Limit = { minutes: number; left: number; reset: number };

/** What is left in each window of the account. Antigravity counts each group of models apart. */
export function limitsOf(a: Pick<Identity, 'kind' | 'quota' | 'limits' | 'models'>, model = ''): Limit[] {
  const name = a.models?.find((m) => m.id === model)?.label;
  const group = a.limits?.find((g) => name && g.models.includes(name)) ?? a.limits?.[0];
  const now = Date.now() / 1000;
  return (group?.quota ?? a.quota ?? []).flatMap((q) => (q && Number.isFinite(q.used)
    ? [{ minutes: q.minutes, reset: q.reset, left: q.reset > 0 && q.reset < now ? 100 : Math.max(0, Math.round(100 - q.used)) }] : []));
}
/** Quota is said as what has been used, as Codex and Claude say it themselves. */
export const usedOf = (left: number) => Math.max(0, Math.min(100, 100 - Math.round(left)));
/** The one number worth seeing all the time: the hours, unless a longer window is about to stop the work first. */
export function headline(limits: Limit[]): (Limit & { low: boolean }) | null {
  if (!limits.length) return null;
  const hours = limits.find((l) => l.minutes > 0 && l.minutes <= 24 * 60) ?? limits[0];
  const least = limits.reduce((a, b) => (b.left < a.left ? b : a));
  const said = least.left <= 10 ? least : hours;
  return { ...said, low: said.left <= 20 };
}

// Claude Code only says what is left while it answers, so its last word is kept for the next start.
const storageKey = 'dnminh.agentHub.quota.v1';
const read = (): Record<string, unknown> => {
  try { return Object(JSON.parse(localStorage.getItem(storageKey) || '{}')); } catch { return {}; }
};
export function keepQuota(key: string, quota: Quota) {
  try { localStorage.setItem(storageKey, JSON.stringify({ ...read(), [key]: quota })); } catch { /* it is asked again with the next answer */ }
}
export function quotaKept(key: string): Quota | undefined {
  const saved = read()[key];
  const fine = Array.isArray(saved) && saved.some(Boolean) && saved.every((q) => q === null || [q?.used, q?.minutes, q?.reset].every((n) => typeof n === 'number'));
  return fine ? (saved as Quota) : undefined;
}
