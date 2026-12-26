// What the person had typed and what was waiting to be sent, kept on this computer
// so closing the app loses neither. Stored encrypted, apart from the layout.
type Row = { id: string; draft?: string; queuedMessages?: { text: string }[] };
export type Drafts = Record<string, { draft: string; queue: string[] }>;

export function packDrafts(sessions: Row[]) {
  const rows: Drafts = {};
  for (const s of sessions) {
    const queue = (s.queuedMessages || []).map((m) => m.text), draft = s.draft?.trim() ? s.draft : '';
    if (draft || queue.length) rows[s.id] = { draft, queue };
  }
  return Object.keys(rows).length ? JSON.stringify(rows) : '';
}
/** Anything that is not a draft or a waiting message is left out. */
export function unpackDrafts(text: string): Drafts {
  const rows: Drafts = {};
  let saved: unknown;
  try { saved = JSON.parse(text); } catch { return rows; }
  if (!saved || typeof saved !== 'object' || Array.isArray(saved)) return rows;
  for (const [id, row] of Object.entries(saved as Record<string, { draft?: unknown; queue?: unknown } | null>)) {
    const draft = typeof row?.draft === 'string' ? row.draft : '';
    const queue = Array.isArray(row?.queue) ? row.queue.filter((m): m is string => typeof m === 'string' && !!m.trim()).slice(0, 20) : [];
    if (draft || queue.length) rows[id] = { draft, queue };
  }
  return rows;
}
