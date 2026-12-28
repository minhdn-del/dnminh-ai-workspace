import { wordsOf, type Message } from './attachments';

// What the person had typed, what was waiting to be sent and the goal of each session,
// kept on this computer so closing the app loses none of it. Stored encrypted, apart from the layout.
type Row = { id: string; draft?: string; goal?: string; queuedMessages?: Message[] };
export type Drafts = Record<string, { draft: string; queue: string[]; goal?: string }>;

export function packDrafts(sessions: Row[]) {
  const rows: Drafts = {};
  for (const s of sessions) {
    const queue = (s.queuedMessages || []).map(wordsOf), draft = s.draft?.trim() ? s.draft : '';
    const goal = s.goal?.trim() ? { goal: s.goal } : {};
    if (draft || queue.length || s.goal?.trim()) rows[s.id] = { draft, queue, ...goal };
  }
  return Object.keys(rows).length ? JSON.stringify(rows) : '';
}
/** Anything that is not a draft, a waiting message or a goal is left out. */
export function unpackDrafts(text: string): Drafts {
  const rows: Drafts = {};
  let saved: unknown;
  try { saved = JSON.parse(text); } catch { return rows; }
  if (!saved || typeof saved !== 'object' || Array.isArray(saved)) return rows;
  for (const [id, row] of Object.entries(saved as Record<string, { draft?: unknown; queue?: unknown; goal?: unknown } | null>)) {
    const draft = typeof row?.draft === 'string' ? row.draft : '';
    const queue = Array.isArray(row?.queue) ? row.queue.filter((m): m is string => typeof m === 'string' && !!m.trim()).slice(0, 20) : [];
    const goal = typeof row?.goal === 'string' && row.goal.trim() ? { goal: row.goal.slice(0, 300) } : {};
    if (draft || queue.length || 'goal' in goal) rows[id] = { draft, queue, ...goal };
  }
  return rows;
}
