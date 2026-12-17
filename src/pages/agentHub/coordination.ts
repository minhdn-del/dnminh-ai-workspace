import type { Identity, Session } from './hub';

type Row = Pick<Session, 'id' | 'key' | 'folder' | 'lead' | 'title' | 'ticket' | 'running' | 'draft' | 'log' | 'job' | 'updated' | 'accepted' | 'paused' | 'restored'>;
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
  paused: 'Đã tạm dừng',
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
  if (s.paused) return 'paused';
  if (s.running) return 'running';
  const last = s.log[s.log.length - 1];
  if (last?.type === 'error') return 'error';
  if (s.job && (!last||s.job.role==='lead')) return 'queued';
  if (s.draft) return 'draft';
  if (s.accepted) return 'accepted';
  return last?.type === 'reply' ? 'reply' : (!last&&s.restored)||'idle';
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
  const values = (a.quota || []).flatMap(q => q && Number.isFinite(q.used) ? [Math.max(0,100-q.used)] : []);
  return values.length ? Math.min(...values) : null;
}
export function candidates(accounts: Identity[], rows: Session[]) {
  const active = new Set(rows.filter(r => r.running || r.job).map(r => r.key));
  const busy = new Set(accounts.filter(a => active.has(a.slot)).map(a=>a.email?.toLowerCase()));
  return accounts.filter(a => a.kind==='codex' && a.installed && a.logged && !a.pending && !a.error && a.email)
    .sort((a,b) => Number(busy.has(a.email!.toLowerCase()))-Number(busy.has(b.email!.toLowerCase()))
        || (remaining(b) ?? -1) - (remaining(a) ?? -1))
    .filter((a,i,all) => remaining(a)!==0 && all.findIndex(b=>b.email!.toLowerCase()===a.email!.toLowerCase())===i);
}
export type Work = {title: string; task: string};
export function readPlan(text: string, max: number): Work[] {
  const data = JSON.parse(text);
  if (!Array.isArray(data?.tasks) || !data.tasks.length || data.tasks.length > max)
    throw Error('Số phần việc chưa phù hợp. Bạn có thể sửa phân công bên dưới.');
  return data.tasks.map((w:Work) => {
    if (typeof w?.title !== 'string' || typeof w?.task !== 'string' || !w.task.trim() || w.task.length > 2500)
      throw Error('Chưa đọc được đề xuất. Hãy dùng các phần việc có sẵn.');
    return {title: w.title.trim().slice(0,48) || 'Phân tích', task: w.task.trim()};
  });
}
