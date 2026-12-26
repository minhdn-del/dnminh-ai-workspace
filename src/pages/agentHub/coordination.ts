import type { Identity, Session } from './hub';

type Row = Pick<Session, 'id' | 'key' | 'folder' | 'lead' | 'title' | 'ticket' | 'running' | 'draft' | 'log' | 'job' | 'updated' | 'accepted' | 'restored'>;
export const groupOf = (s: Session) => projectKey(s.repo?.group || s.folder);

/** This is a display group, never a filesystem permission or write lock. */
export function projectKey(path: string) {
  if (!path) return '';
  const normalized = path.replace(/\\/g, '/').replace(/\/+$/, '');
  return (/^(?:[A-Za-z]:|\/\/)/.test(normalized) ? normalized.toLowerCase() : normalized) || '/';
}

export function setProjectLead(rows: Session[], id: string, enabled: boolean) {
  const target = rows.find(s => s.id === id);
  if (!target?.folder) return rows;
  const group = groupOf(target);
  return rows.map(s => {
    if (groupOf(s) !== group) return s;
    const lead = enabled && s.id === id;
    return Boolean(s.lead) === lead ? s : { ...s, lead };
  });
}

export function leadFor(rows: Session[], folder: string) {
  const key = projectKey(folder);
  const found = rows.find(s => projectKey(s.folder) === key);
  const group = found ? groupOf(found) : key;
  return group ? rows.find(s => s.lead && groupOf(s) === group) : undefined;
}

export function focusTarget(rows: Session[], folder: string) {
  const key = projectKey(folder || rows[0]?.folder || '');
  return leadFor(rows, key) ?? rows.find(s => projectKey(s.folder) === key) ?? leadFor(rows, rows[0]?.folder || '') ?? rows[0];
}

export const statusLabels = {
  waiting: 'Chờ duyệt',
  error: 'Đã dừng',
  running: 'Đang chạy',
  queued: 'Đang chờ',
  draft: 'Bản nháp',
  reply: 'Đã trả lời',
  accepted: 'Đã nghiệm thu',
  idle: 'Sẵn sàng',
};
const priority = Object.keys(statusLabels);
export function phase(s: Row): keyof typeof statusLabels {
  if (s.ticket) return 'waiting';
  if (s.running) return 'running';
  const last = s.log[s.log.length - 1];
  if (last?.type === 'error') return 'error';
  if (s.job && (!last||s.job.role==='lead')) return 'queued';
  if (s.draft) return 'draft';
  if (s.accepted) return 'accepted';
  return last?.type === 'reply' ? 'reply' : (!last&&s.restored)||'idle';
}

/** Where a session stands on the activity page, and how to say it. */
export function standing(s: Row & Pick<Session, 'question' | 'loading'>): { group: 'ask' | 'busy' | 'done' | 'idle'; label: string } {
  if (s.ticket) return { group: 'ask', label: s.question ? 'chờ bạn trả lời' : 'chờ bạn cho phép' };
  if (s.running || s.job || s.loading) return { group: 'busy', label: 'đang làm' };
  // Notes of the Workspace may follow an answer; they do not change how the turn ended.
  const last = [...s.log].reverse().find((line) => line.type === 'reply' || line.type === 'error' || line.type === 'you');
  const end = last ? last.type : s.restored;
  if (end === 'error') return { group: 'ask', label: 'dừng vì lỗi' };
  if (end) return { group: 'done', label: end === 'you' ? 'đã dừng' : s.accepted ? 'đã nghiệm thu' : 'đã trả lời' };
  return { group: 'idle', label: s.draft ? 'đang soạn tin' : 'chưa bắt đầu' };
}

// Sort a copy for navigation. Never reorder the sessions backing the grid or a batch.
export function railOrder<T extends Row>(rows: T[], frozen?: string[]) {
  const rank = (s: T) => {
    if (!frozen) return s.lead ? -1 : priority.indexOf(phase(s));
    const position = frozen.indexOf(s.id);
    return position < 0 ? frozen.length : position;
  };
  return [...rows].sort((a, b) => rank(a) - rank(b) || (frozen ? 0 : (b.updated || 0) - (a.updated || 0)));
}

export function titleFrom(goal: string) {
  const words = goal.replace(/https?:\/\/\S+|\S+@\S+|[A-Za-z]:[\\/]\S+|\S{32,}/g, '')
    .replace(/^(?:bạn|hãy|vui lòng|giúp tôi|mình cần)\s+/i,'').split(/[\n.!?]/)[0].trim().split(/\s+/).slice(0,9).join(' ');
  return words ? (words[0].toUpperCase() + words.slice(1)).slice(0,54) : 'Công việc mới';
}

export function remaining(a: Identity) {
  // A window whose reset time has passed is full again.
  const now = Date.now() / 1000;
  const values = (a.quota || []).flatMap(q => q && Number.isFinite(q.used) && !(q.reset > 0 && q.reset < now) ? [Math.max(0,100-q.used)] : []);
  return values.length ? Math.min(...values) : null;
}
/** Accounts worth suggesting first: idle ones, then the most quota left. Never a gate. */
export function candidates(accounts: Identity[], rows: Session[]) {
  const active = new Set(rows.filter(r => r.running || r.job).map(r => r.key));
  const person = (a: Identity) => a.kind + '|' + (a.email?.toLowerCase() || a.slot || a.kind);
  const busy = new Set(accounts.filter(a => active.has(a.slot || a.kind)).map(person));
  return accounts.filter(a => a.kind!=='agy' && a.installed && a.logged && !a.pending && !a.error)
    .sort((a,b) => Number(busy.has(person(a)))-Number(busy.has(person(b)))
        || (remaining(b) ?? 50) - (remaining(a) ?? 50))
    .filter((a,i,all) => all.findIndex(b=>person(b)===person(a))===i);
}
