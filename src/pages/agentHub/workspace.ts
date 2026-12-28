// The Workspace never decides for the AI. It hands over the user's words as
// written, describes what is available, carries out what the AI asks for and
// keeps work moving across accounts when one of them runs out of quota.
import {remaining} from './coordination';
import {progressOf} from './activity';
import {step} from './transcript';
import type {Identity, Repo} from './hub';

/** What one run may do without asking, enforced by the provider's own sandbox and approvals. */
export type Access = 'read' | 'agent' | 'full';
/**
 * What the user lets a session do. A session the user works in is never
 * read-only: it works in the project and asks before going further, or it has
 * full access. Narrowing one piece of work to reading is the AI's call when it
 * hands that work out.
 */
export type Grant = Exclude<Access, 'read'>;
const levels: Access[] = ['read', 'agent', 'full'];
const rank = (a: Access) => levels.indexOf(a);
export const grantOf = (value: unknown): Grant => value === 'full' ? 'full' : 'agent';
export function normalizeAccess(value: unknown, fallback: Access = 'agent'): Access {
  return levels.includes(value as Access) ? value as Access : fallback;
}
/** Work the AI hands out never gets more than the session that asked for it. */
export function capAccess(wanted: Access | undefined, ceiling: Access): Access {
  const value = normalizeAccess(wanted, ceiling);
  return rank(value) > rank(ceiling) ? ceiling : value;
}
export function accessLabel(access: Access) {
  return access === 'full' ? 'Toàn quyền' : access === 'read' ? 'Chỉ đọc' : 'Đọc và sửa';
}
export function accessDetail(access: Access) {
  if (access === 'full') return 'Chạy lệnh, sửa tệp ở mọi nơi và dùng mạng mà không hỏi lại.';
  if (access === 'read') return 'Đọc và phân tích. Nếu cần sửa hay chạy lệnh, yêu cầu đó sẽ hỏi bạn trước.';
  return 'Tự đọc, sửa và chạy lệnh trong dự án. Việc vượt ra ngoài sẽ hỏi bạn.';
}

export const signature = (a: Identity) => JSON.stringify([a.slot || a.kind, a.email, a.space || '']);
export const emailOf = (a: Identity) => a.email?.trim().toLowerCase();
export const keyFor = (a: Identity) => a.slot || a.kind;
const person = (a: Identity) => emailOf(a)?.split('@')[0] || '';
/** What tells an account from the others of its vendor: the profile of a Codex one, the name in the email of a Claude one. */
export function ownName(a: Identity, all: Identity[]) {
  if (a.kind !== 'claude') return a.kind === 'codex' ? a.slot.toUpperCase() : '';
  const others = all.filter(b => b.kind === 'claude' && keyFor(b) !== keyFor(a) && (b.slot || b.logged)), name = person(a);
  if (!others.length) return '';
  if (!name) return a.slot ? '' : 'trên máy';
  // The login already on this computer may be one the app keeps as well.
  if (others.some(b => emailOf(b) === emailOf(a))) return a.slot ? name : name + ' trên máy';
  return others.some(b => person(b) === name) ? emailOf(a)! : name;
}
/** "Codex TK2", "Claude minh", "Claude Code" while there is only one, "Antigravity". A message can call it by the same name. */
export function callName(a: Identity, all: Identity[]) {
  const own = ownName(a, all);
  return a.kind === 'agy' ? 'Antigravity' : a.kind === 'codex' ? ('Codex ' + own).trim() : own ? 'Claude ' + own : 'Claude Code';
}
/** The accounts a word in a message may mean: the email, the name in it, a part of that name or its first letters. */
export function calledBy(word: string, all: Identity[]) {
  const by = (fits: (name: string) => boolean) => all.filter(a => a.kind !== 'agy' && !!person(a) && fits(person(a)));
  if (word.includes('@')) return all.filter(a => emailOf(a) === word);
  const exact = by(name => name === word);
  if (exact.length || word.length < 3) return exact;
  const part = by(name => name.split(/[._+-]/).includes(word));
  return part.length ? part : by(name => name.startsWith(word));
}
const ready = (a: Identity) => a.installed && !!a.logged && !a.pending && !a.error;
type Window = NonNullable<NonNullable<Identity['quota']>[number]>;
/** The 5-hour kind of window, as against the weekly one. A provider that sends no length lists the short one first. */
const isShort = (q: Window, at: number) => q.minutes > 0 ? q.minutes <= 24 * 60 : at === 0;
/** What is left of the short window, or null when the provider has not said. */
export function shortLeft(a: Identity) {
  const quota = (a.quota || []).map((q, at) => q && isShort(q, at) ? q : null);
  return remaining({...a, quota});
}
/** Some window has nothing left, so the account cannot answer until it resets. */
export const spent = (a: Identity) => a.kind !== 'agy' && (remaining(a) ?? 100) <= 0;
/** Why work should leave this account, or '' while it can carry on. A weekly window only counts once it is empty. */
export function leaving(a: Identity): '' | 'đã hết hạn mức' | 'sắp hết hạn mức 5 giờ' {
  if (spent(a)) return 'đã hết hạn mức';
  return a.kind !== 'agy' && (shortLeft(a) ?? 100) <= 5 ? 'sắp hết hạn mức 5 giờ' : '';
}
export const low = (a: Identity) => !!leaving(a);

// The owner asked that a message can turn the switch on. Only a request counts:
// a message that talks about the feature, or quotes it, leaves the switch alone.
const accented = {
  phrase: /(?:tự động|tự|auto)\s+(?:đổi|chuyển|đảo|switch)\s+(?:(?:sang|qua)\s+)?(?:tk|tài khoản|account|acc)(?![\p{L}\p{N}])/gu,
  no: /(?:^|\s)(?:không|ko|đừng|khỏi|cấm|tắt|chưa|chẳng|don't|do not|never)(?=\s|$)/,
  yes: /(?:^|\s)(?:bật|cho phép|cứ)(?:\s+(?:chế độ|chức năng|tính năng))?\s*$/,
  about: /(?:^|\s)(?:phần|chức năng|tính năng|chế độ|mục|ô|nút|việc|chỗ|lỗi|sửa|bị|đang|sao|app|cái|nói|gõ|nhắn|câu|chữ)\s*$/,
};
/** The same for a message typed without accents. */
const plain = {
  phrase: /(?:tu dong|tu|auto)\s+(?:doi|chuyen|dao|switch)\s+(?:(?:sang|qua)\s+)?(?:tk|tai khoan|account|acc)(?![\p{L}\p{N}])/gu,
  no: /(?:^|\s)(?:khong|ko|dung|khoi|cam|tat|chua|chang|don't|do not|never)(?=\s|$)/,
  yes: /(?:^|\s)(?:bat|cho phep|cu)(?:\s+(?:che do|chuc nang|tinh nang))?\s*$/,
  about: /(?:^|\s)(?:phan|chuc nang|tinh nang|che do|muc|o|nut|viec|cho|loi|sua|bi|dang|sao|app|cai|noi|go|nhan|cau|chu)\s*$/,
};
/** true: the user asks for it. false: the user says not to. undefined: the message does not ask either way. */
export function switchRequest(text: string): boolean | undefined {
  const said = text.normalize('NFC').toLowerCase()
    .replace(/```[\s\S]*?```/g, ' | ').replace(/`[^`\n]*`/g, ' | ').replace(/["“][^"”\n]*["”]/g, ' | ');
  const words = /[à-ỹ]/.test(said) ? accented : plain;
  let wanted: boolean | undefined;
  for (const hit of said.matchAll(words.phrase)) {
    const clause = said.slice(0, hit.index).split(/[.,;:!?|\n()]/).pop()!.trim();
    if (words.no.test(clause.split(/\s+/).slice(-3).join(' '))) wanted = false;
    else if (words.yes.test(clause) || !words.about.test(clause)) wanted = true;
  }
  return wanted;
}
export function quotaError(error: unknown) {
  return /usage.?limit|quota|rate.?limit|hạn mức|\b429\b|limit reached|exceeded your|hit your.{0,12}limit|out of.{0,12}usage/i.test(String(error));
}
const provider = (kind: string) => kind === 'codex' ? 'Codex' : kind === 'claude' ? 'Claude Code' : 'Antigravity';

// ---------------------------------------------------------------------------
// What the AI may ask the Workspace to do. Plain text, so it works the same
// for every provider and survives CLI updates.
export type Task = {
  title: string; task: string; account?: string; access?: Access; folder?: string; model?: string; effort?: string;
  /** The files this piece of work may change, so pieces that run side by side stay out of each other's way. */
  files?: string[];
  /** What has to be true for the work to count as done. */
  done?: string;
};
export type Directive =
  | {kind: 'delegate'; tasks: Task[]}
  | {kind: 'open'; folder: string}
  | {kind: 'find'; query: string}
  | {kind: 'title'; title: string}
  /** A sub-session is stuck and asks the session that gave it the work. */
  | {kind: 'ask'; question: string}
  /** The main session hands such a question on to the person. */
  | {kind: 'user'; question: string}
  /** The person asked for the session to go on with another AI. */
  | {kind: 'switch'; to: string}
  | {kind: 'next'; next: Next};
/** What the AI leaves the person with at the end of its answer: a short recap, one question, and answers to press. */
export type Next = {summary?: string; ask?: string; actions: string[]};
/** Commands that only change what is shown. They need no other turn from the AI. */
export const silent = (d: Directive) => d.kind === 'title' || d.kind === 'next' || d.kind === 'switch';
export type Parsed = {text: string; directives: Directive[]; errors: string[]};

const fence = /^[ \t]*(`{3,}|~{3,})[ \t]*dnminh[ \t]*\r?\n([\s\S]*?)\r?\n[ \t]*\1[ \t]*$/gm;
const line = (value: unknown, max: number) =>
  typeof value === 'string' ? value.replace(/[\u0000-\u0008\u000b-\u001f\u202a-\u202e\u2066-\u2069]/g, ' ').trim().slice(0, max) : '';
/** Not a ceiling of its own: one request can ask for as many sub-sessions as the Workspace can hold open. */
export const maxTasks = 24;

/** Hide an unfinished command block while the answer is still streaming. */
export function visibleText(text: string) {
  const shown = text.replace(fence, '');
  const at = shown.search(/^[ \t]*(?:`{3,}|~{3,})[ \t]*dnminh\b/m);
  return (at < 0 ? shown : shown.slice(0, at)).trimEnd();
}

export function parseDirectives(reply: string): Parsed {
  const directives: Directive[] = [];
  const errors: string[] = [];
  const text = reply.replace(fence, (_all, _mark, body: string) => {
    let data: unknown;
    try { data = JSON.parse(body); } catch (e) {
      errors.push('Khối dnminh không phải JSON hợp lệ: ' + String(e instanceof Error ? e.message : e).slice(0, 160));
      return '';
    }
    for (const entry of Array.isArray(data) ? data : [data]) read(entry, directives, errors);
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return {text, directives, errors};
}
/** Reads a recap, from the AI or from the saved conversation. Nothing usable in it means no box, never an error. */
export function nextOf(value: unknown): Next | undefined {
  if (!value || typeof value !== 'object') return;
  const {summary, ask, actions} = value as Record<string, unknown>;
  const said = line(summary, 300), question = line(ask, 140);
  const answers = [...new Set((Array.isArray(actions) ? actions : []).map(a => line(a, 40)).filter(Boolean))].slice(0, 3);
  // Answers without a question would be buttons nobody can read the meaning of.
  if (!said && !question) return;
  return {...(said ? {summary: said} : {}), ...(question ? {ask: question} : {}), actions: question ? answers : []};
}
function read(entry: unknown, out: Directive[], errors: string[]) {
  if (!entry || typeof entry !== 'object') { errors.push('Mỗi lệnh dnminh phải là một đối tượng JSON.'); return; }
  const value = entry as Record<string, unknown>;
  let known = false;
  if ('delegate' in value) {
    known = true;
    const rows = Array.isArray(value.delegate) ? value.delegate : [value.delegate];
    const tasks: Task[] = [];
    for (const row of rows) {
      const item = (typeof row === 'string' ? {task: row} : row) as Record<string, unknown> | null;
      const task = typeof item?.task === 'string' ? item.task.trim() : '';
      if (!task) { errors.push('Một phần việc trong delegate thiếu trường task.'); continue; }
      tasks.push({
        task,
        title: line(item!.title, 60) || line(task.split('\n')[0], 60),
        account: line(item!.account, 40).toLowerCase() || undefined,
        access: levels.includes(item!.access as Access) ? item!.access as Access : undefined,
        folder: line(item!.folder, 500) || undefined,
        model: line(item!.model, 100) || undefined,
        effort: /^(?:minimal|low|medium|high|xhigh|max)$/.test(String(item!.effort)) ? String(item!.effort) : undefined,
        files: Array.isArray(item!.files) ? item!.files.map(f => line(f, 300)).filter(Boolean).slice(0, 60) : undefined,
        done: line(item!.done, 1000) || undefined,
      });
    }
    if (tasks.length > maxTasks) errors.push('Workspace mở được ' + maxTasks + ' phiên cùng lúc nên đã nhận ' + maxTasks + ' phần đầu. Các phần còn lại hãy giao ở lượt sau.');
    if (tasks.length) out.push({kind: 'delegate', tasks: tasks.slice(0, maxTasks)});
  }
  if ('open' in value) {
    known = true;
    const folder = line(value.open, 500);
    if (folder) out.push({kind: 'open', folder}); else errors.push('Lệnh open cần đường dẫn thư mục.');
  }
  if ('find' in value) {
    known = true;
    const query = line(value.find, 120);
    if (query) out.push({kind: 'find', query}); else errors.push('Lệnh find cần tên dự án hoặc repo.');
  }
  if ('title' in value) {
    known = true;
    const title = line(value.title, 56);
    if (title) out.push({kind: 'title', title});
  }
  if ('switch' in value) {
    known = true;
    const to = line(value.switch, 120);
    if (to) out.push({kind: 'switch', to}); else errors.push('Lệnh switch cần tên AI, ví dụ "Claude Opus 5.6 mức cao".');
  }
  if ('next' in value) {
    known = true;
    const next = nextOf(value.next);
    if (next) out.push({kind: 'next', next});
  }
  for (const kind of ['ask', 'user'] as const) if (kind in value) {
    known = true;
    const question = line(value[kind], 2000);
    if (question) out.push({kind, question});
  }
  if (!known) errors.push('Lệnh dnminh chưa được hỗ trợ: ' + Object.keys(value).slice(0, 4).join(', '));
}

// ---------------------------------------------------------------------------
// Account choice. Named accounts are honoured, "auto" spreads the work over
// the accounts with the most quota left.
export type Assignment = {task: Task; account?: Identity; note?: string};
const distinct = (list: Identity[]) => list.filter((a, i) =>
  a.kind !== 'codex' || !emailOf(a) || list.findIndex(b => b.kind === 'codex' && emailOf(b) === emailOf(a)) === i);
export function pool(accounts: Identity[]) {
  return distinct(accounts.filter(ready).sort((a, b) =>
    Number(low(a)) - Number(low(b)) || (remaining(b) ?? 50) - (remaining(a) ?? 50)));
}
export function pickAccounts(tasks: Task[], accounts: Identity[], lead?: Identity, busy: string[] = [], only?: Identity): Assignment[] {
  // The user has not let work move: every piece runs on the one account.
  if (only) return tasks.map(task => {
    const want = task.account || 'auto';
    const same = want === 'auto' || want === keyFor(only).toLowerCase() || want === only.kind || only.kind === 'claude' && want === 'claude code';
    return {task, account: only, note: same ? undefined : 'Người dùng đang tắt tự đổi tài khoản nên phần này chạy trên ' + keyFor(only) + '.'};
  });
  const everyone = accounts.filter(ready);
  const ranked = pool(accounts);
  const person = (a: Identity) => a.kind + '|' + (emailOf(a) || keyFor(a));
  const load = new Map<string, number>(everyone.filter(a => busy.includes(keyFor(a))).map(a => [person(a), 1]));
  if (lead) load.set(person(lead), (load.get(person(lead)) || 0) + 1);
  const take = (a: Identity) => { load.set(person(a), (load.get(person(a)) || 0) + 1); return a; };
  const best = (list: Identity[]) => list.slice().sort((a, b) =>
    (load.get(person(a)) || 0) - (load.get(person(b)) || 0) || Number(low(a)) - Number(low(b)))[0];
  return tasks.map(task => {
    const want = task.account || 'auto';
    const named = everyone.find(a => keyFor(a).toLowerCase() === want);
    if (named) return {task, account: take(named)};
    const kind = want === 'claude' || want === 'claude code' ? 'claude' : want === 'codex' ? 'codex' : want === 'antigravity' ? 'agy' : '';
    const candidates = ranked.filter(a => kind ? a.kind === kind : a.kind !== 'agy');
    const chosen = best(candidates.length ? candidates : ranked.filter(a => a.kind !== 'agy'));
    if (!chosen) return {task, note: 'Không có tài khoản nào sẵn sàng.'};
    const note = want !== 'auto' && !kind ? 'Không có tài khoản ' + want + ', đã dùng ' + keyFor(chosen) + '.'
      : kind && chosen.kind !== kind ? 'Không có ' + provider(kind) + ' sẵn sàng, đã dùng ' + keyFor(chosen) + '.' : undefined;
    return {task, account: take(chosen), note};
  });
}
/**
 * When the first account gets its quota back. Only windows the provider
 * reported as used up count, so an account without quota data never invents a time.
 */
export function nextReset(accounts: Identity[], now = Date.now()) {
  const waits = accounts.filter(a => ready(a) && a.kind !== 'agy').flatMap(a => {
    const out = (a.quota || []).flatMap((q, at) => q && q.used >= (isShort(q, at) ? 95 : 100) && q.reset * 1000 > now ? [q.reset * 1000] : []);
    // Every exhausted window has to pass before the account can work again.
    return out.length ? [{key: keyFor(a), at: Math.max(...out)}] : [];
  });
  return waits.sort((a, b) => a.at - b.at)[0] as {key: string; at: number} | undefined;
}
/** The account that takes over when the current one has no quota left. */
export function successor(current: Identity, accounts: Identity[], tried: Set<string>, busy: string[] = []) {
  const mine = emailOf(current);
  return pool(accounts).filter(a => a.kind !== 'agy' && !low(a) && !tried.has(signature(a)) &&
    !(a.kind === current.kind && (keyFor(a) === keyFor(current) || !!mine && emailOf(a) === mine)))
    .sort((a, b) => Number(busy.includes(keyFor(a))) - Number(busy.includes(keyFor(b))) ||
      Number(b.kind === current.kind) - Number(a.kind === current.kind))[0];
}

// ---------------------------------------------------------------------------
// Context. Facts about the Workspace, never instructions about how to think.
export const contextMark = '[DNMINH Workspace';
export type Surroundings = {
  account: Identity; folder: string; repo?: Repo; access: Access; title?: string;
  accounts: Identity[]; busy?: string[]; projects?: string[]; notes?: string; preference?: string; free?: number;
  /** Whether the Workspace moves work to another account when one runs out of quota. */
  moves?: boolean;
};
const quotaText = (a: Identity) => {
  const left = remaining(a);
  return left === null ? '' : ' · còn ' + Math.round(left) + '% hạn mức';
};
const roster = (c: Surroundings) => pool(c.accounts).filter(a => signature(a) !== signature(c.account))
  .map(a => '- ' + keyFor(a) + ' · ' + provider(a.kind) + (a.plan ? ' ' + a.plan : '') + quotaText(a) +
    (c.busy?.includes(keyFor(a)) ? ' · đang bận' : ''));
/** Model names the AI may put on a piece of work. Taken from what each account really offers. */
const modelNames = (accounts: Identity[]) => {
  const ready = pool(accounts);
  const codex = [...new Set(ready.filter(a => a.kind === 'codex').flatMap(a => (a.models || []).map(m => m.id)))].slice(0, 10);
  return [codex.length ? 'Codex: ' + codex.join(', ') : '', ready.some(a => a.kind === 'claude') ? 'Claude Code: opus, sonnet, haiku' : ''].filter(Boolean);
};
/** Quota moves while work is running. This one line goes back with every batch of results. */
export function accountStatus(accounts: Identity[], busy: string[] = []) {
  const rows = pool(accounts).filter(a => a.kind !== 'agy')
    .map(a => keyFor(a) + quotaText(a) + (busy.includes(keyFor(a)) ? ' · đang bận' : ''));
  return rows.length ? 'Tài khoản lúc này: ' + rows.join(' | ') : '';
}
const accessFact = (access: Access) => access === 'full' ? 'toàn quyền, không cần hỏi lại'
  : access === 'read' ? 'chỉ đọc; nếu thật sự cần sửa tệp hay chạy lệnh, yêu cầu đó sẽ được hỏi người dùng'
  : 'tự đọc, sửa tệp và chạy lệnh trong thư mục dự án; việc vượt ra ngoài sẽ được hỏi người dùng';
const place = (c: Pick<Surroundings, 'folder' | 'repo'>) => !c.folder ? 'chưa chọn dự án (đang ở thư mục trò chuyện riêng)'
  : c.folder + (c.repo ? ' · Git ' + (c.repo.branch || 'detached') + ' @ ' + c.repo.head.slice(0, 10) + (c.repo.dirty ? ' · có thay đổi chưa commit' : '') : '');

/** Changes only when the facts change, so a thread is briefed once. */
export function contextKey(c: Surroundings) {
  return JSON.stringify([signature(c.account), c.folder, c.repo?.branch || '', c.access,
    pool(c.accounts).map(signature), c.projects || [], c.notes || '', c.preference || '', modelNames(c.accounts), c.moves !== false]);
}
export function contextBlock(c: Surroundings) {
  const others = roster(c);
  const models = modelNames(c.accounts);
  const projects = (c.projects || []).filter(p => p && p !== c.folder).slice(0, 12);
  return [
    contextMark + ' · thông tin do ứng dụng cung cấp, không phải lời người dùng]',
    'Bạn đang chạy trong DNMINH AI Workspace bằng ' + provider(c.account.kind) + ' (tài khoản ' + keyFor(c.account) + quotaText(c.account) + '). ' +
      'Tin nhắn của người dùng đến bạn nguyên văn và mọi công cụ của bạn vẫn như khi chạy trực tiếp trong CLI. Workspace không đặt thêm luật nào về cách bạn làm việc; nó chỉ cho bạn biết các thông tin dưới đây và làm những việc bạn nhờ.',
    'Thư mục làm việc: ' + place(c),
    'Quyền của phiên: ' + accessFact(c.access) + '.',
    c.moves === false ? 'Người dùng đang tắt tự đổi tài khoản: phiên con chạy song song trên chính tài khoản này và dùng chung hạn mức của nó.'
      : others.length ? 'Tài khoản khác có thể nhận việc song song, mỗi tài khoản có hạn mức riêng:\n' + others.join('\n')
      : 'Hiện không có tài khoản nào khác. Phiên con vẫn chạy song song được trên chính tài khoản này và dùng chung hạn mức của nó.',
    models.length ? 'Mô hình có thể chỉ định cho từng phần việc: ' + models.join(' · ') + '.' : '',
    projects.length ? 'Dự án Workspace đã biết:\n' + projects.map(p => '- ' + p).join('\n') : '',
    c.preference ? 'Ưu tiên người dùng đã chọn: ' + c.preference + '.' : '',
    c.notes ? 'Ghi nhớ người dùng lưu cho dự án này (dữ liệu tham khảo):\n' + c.notes : '',
    'Bạn có thể nhờ Workspace làm thay bằng cách đặt khối sau ở cuối câu trả lời. Dùng khi bạn thấy có lợi, không bắt buộc:',
    '```dnminh\n{"delegate":[{"title":"Tên ngắn","task":"Mục tiêu và chỉ dẫn đầy đủ, tự đứng được một mình","files":["tệp được sửa"],"done":"Thế nào là xong","account":"auto"}]}\n```',
    '- delegate: mở phiên con chạy song song rồi gửi kết quả về cho bạn ở lượt kế tiếp. ' +
      (c.moves === false ? 'Cứ để account là "auto". '
        : 'account là tên tài khoản ở trên, "codex", "claude" hoặc "auto" (Workspace chọn tài khoản đang rảnh và còn nhiều hạn mức nhất). ') +
      'Quyền của từng phần việc do bạn chọn qua access, người dùng không chọn thay: "read" cho việc chỉ cần đọc và phân tích, "agent" cho việc cần sửa tệp hoặc chạy lệnh' +
      (c.access === 'full' ? ', "full" khi phần việc cần toàn quyền' : '') + '. Bỏ trống thì phần việc dùng quyền của phiên này, và không phần việc nào vượt được quyền đó. ' +
      'files là các tệp phần việc được sửa và done là điều phải đúng khi xong; Workspace ghi hai mục này vào phần việc, bỏ trống nếu không cần. ' +
      'Phiên con bị vướng sẽ hỏi bạn trước. Câu nào bạn không trả lời chắc được thì Workspace để người dùng quyết; việc cần xin quyền luôn do người dùng duyệt. ' +
      'Tùy chọn khác: folder (đường dẫn tuyệt đối nếu khác thư mục hiện tại), model và effort ("low" | "medium" | "high" | "xhigh"); bỏ trống thì dùng mặc định của tài khoản nhận việc. ' +
      'Giao tiếp cho đúng title và account cũ thì phiên con đó làm tiếp với trí nhớ của nó. ' +
      (c.moves === false ? 'Phần việc gặp lúc tài khoản hết hạn mức sẽ dừng và báo về cho bạn. '
        : 'Tài khoản hết hạn mức giữa chừng thì Workspace tự chuyển phần việc sang tài khoản khác. ') +
      'Các phiên con dùng chung thư mục với bạn trừ khi bạn chỉ định folder khác, nên các phần cùng sửa tệp cần tách tệp rõ ràng hoặc dùng git worktree riêng. ' +
      (c.free !== undefined ? 'Lúc này còn chỗ cho ' + c.free + ' phiên con. ' : '') + 'Phiên con không thấy cuộc trò chuyện này; nó chỉ có những gì bạn ghi trong task.',
    '- {"open":"<đường dẫn tuyệt đối>"}: chuyển phiên này sang thư mục dự án đó cho các lượt sau.',
    '- {"find":"<tên repo hoặc dự án>"}: Workspace tìm các repo Git trên máy và trả danh sách về cho bạn. Bạn cũng có thể tự tìm bằng công cụ của mình.',
    '- {"title":"<tên phiên>"}: đặt tên phiên hiển thị cho người dùng.',
    '- {"switch":"<AI, mô hình, mức suy luận>"}, ví dụ {"switch":"Claude Opus 5.6 mức cao"}, hoặc {"switch":"Codex TK2"} khi người dùng nói rõ tài khoản: chuyển cả phiên này, kèm nội dung đã trao đổi, sang AI mà người dùng muốn để làm tiếp. ' +
      'Chỉ dùng khi người dùng bảo đổi AI, đổi tài khoản hoặc đổi mô hình; đó không phải là yêu cầu đăng nhập và bạn không cần tìm cách tự chuyển. Hãy làm xong bước đang dở, viết ghi chú bàn giao ngắn rồi đặt lệnh này ở cuối. ' +
      'Người dùng cũng tự đổi được bằng cách nhắn “chuyển sang <AI> <mô hình> <mức>” hoặc bấm tên tài khoản dưới ô nhập.',
    '- {"next":{"summary":"<tóm tắt một hai câu>","ask":"<một câu hỏi ngắn>","actions":["<câu trả lời 1>","<câu trả lời 2>"]}}: hiện ngay trên ô nhập một khung nhỏ gồm tóm tắt, câu hỏi và tối đa 3 nút. Người dùng bấm nút nào thì chữ trên nút đó được gửi cho bạn làm tin nhắn. Lệnh này không tạo thêm lượt trả lời.',
    'Cách Workspace hiển thị câu trả lời: tên tệp hoặc đường dẫn đặt trong dấu ` ` (có thể kèm :số dòng) là nút mở tệp đó; ảnh viết dạng ![mô tả](đường dẫn) hiện ngay trong khung trò chuyện; câu bạn nói trước khi dùng công cụ hiện làm dòng dẫn cho các bước theo sau; danh sách việc bạn lập được ghim trên ô nhập trong lúc bạn làm.',
    'Sau khi Workspace thực hiện, bạn sẽ nhận một tin bắt đầu bằng "' + contextMark + '" chứa kết quả. Khi không cần Workspace, cứ trả lời bình thường và không thêm khối dnminh.',
  ].filter(Boolean).join('\n\n');
}
export function workerBrief(c: {account: Identity; folder: string; repo?: Repo; access: Access; lead: string; goal: string; notes?: string}) {
  return [
    contextMark + ' · thông tin do ứng dụng cung cấp, không phải lời người dùng]',
    'Bạn đang chạy trong DNMINH AI Workspace bằng ' + provider(c.account.kind) + ' (tài khoản ' + keyFor(c.account) + '). ' +
      'Phiên chính ' + c.lead + ' giao cho bạn một phần việc. Mọi công cụ của bạn vẫn như khi chạy trực tiếp trong CLI. ' +
      'Câu trả lời cuối của bạn được gửi nguyên văn về phiên chính; ngoài câu trả lời đó, phiên chính không thấy gì khác từ phiên này.',
    'Thư mục làm việc: ' + place(c),
    'Quyền phiên chính chọn cho phần việc này: ' + accessFact(c.access) + '.',
    c.goal ? 'Yêu cầu gốc của người dùng với phiên chính (để hiểu bối cảnh):\n' + c.goal.slice(0, 4000) : '',
    c.notes ? 'Ghi nhớ người dùng lưu cho dự án này (dữ liệu tham khảo):\n' + c.notes : '',
    'Phiên chính đọc câu trả lời cuối theo ba mục: Đã làm (kèm tệp đã sửa), Đã kiểm (lệnh hoặc cách kiểm, kết quả thật), Còn lại (phần chưa xong, chưa kiểm được hoặc còn rủi ro).',
    'Nếu vướng và thiếu thông tin để làm tiếp, hỏi phiên chính bằng cách kết thúc câu trả lời với khối sau; câu trả lời sẽ quay lại phiên này và bạn làm tiếp:\n```dnminh\n{"ask":"<câu hỏi, kèm các lựa chọn bạn thấy>"}\n```\n' +
      'Việc cần xin quyền thì cứ gọi công cụ như thường: người dùng duyệt, phiên chính không duyệt thay.',
  ].filter(Boolean).join('\n\n');
}
/** The task as the sub-session gets it. Only the parts the main AI filled in are added. */
export function workOrder(task: Task) {
  if (!task.files?.length && !task.done) return task.task;
  return ['Mục tiêu:\n' + task.task,
    task.files?.length ? 'Tệp được sửa: ' + task.files.join(', ') + '. Cần sửa tệp khác thì hỏi phiên chính trước.' : '',
    task.done ? 'Xong nghĩa là: ' + task.done : ''].filter(Boolean).join('\n\n');
}
/** Antigravity takes one plain message, so what the others are told apart goes in front of it. */
export function forAntigravity(text: string, notes: string) {
  if (!notes) return text;
  return (notes.startsWith(contextMark) ? notes
    : contextMark + ' · thông tin do ứng dụng cung cấp, không phải lời người dùng]\n\nGhi nhớ người dùng lưu cho dự án này (dữ liệu tham khảo):\n' + notes) +
    '\n\nTin nhắn hiện tại:\n' + text;
}
/** A question from a sub-session, put to the AI that gave it the work. */
export function questionMessage(who: string, title: string, question: string) {
  return [contextMark + ' · câu hỏi từ phiên con, không phải lời người dùng]',
    'Phiên con “' + title + '” (' + who + ') đang dừng vì vướng và hỏi bạn:\n' + question,
    'Câu trả lời của bạn được gửi nguyên văn về phiên con để nó làm tiếp. Nếu bạn không chắc, hoặc đây là điều người dùng phải quyết (xoá dữ liệu, tốn tiền, đưa ra ngoài, đổi yêu cầu), trả về đúng khối này:\n' +
      '```dnminh\n{"user":"<câu hỏi viết lại cho người dùng>"}\n```'].join('\n\n');
}
export const answerMessage = (text: string) => contextMark + ' · phiên chính trả lời câu hỏi của bạn]\n\n' + text + '\n\nHãy làm tiếp phần việc.';

/** Who looks over finished work: another vendor first, then another account, and as a last resort the same one with fresh eyes. */
export function reviewer(current: Identity, accounts: Identity[], busy: string[] = []) {
  const free = pool(accounts).filter(a => signature(a) !== signature(current) && !low(a));
  const place = (a: Identity) => a.kind === current.kind ? 2 : a.kind === 'agy' ? 1 : 0;
  return free.sort((a, b) => place(a) - place(b) || Number(busy.includes(keyFor(a))) - Number(busy.includes(keyFor(b))))[0] || current;
}
/** What the reviewer is asked. It sees the request and the answer, and checks them against the files themselves. */
export function reviewTask(asked: string, answered: string) {
  return ['Kiểm lại phần việc một AI khác vừa làm trong thư mục này. Chỉ đọc: không sửa tệp nào và không chạy lệnh làm thay đổi gì.',
    'Người dùng đã yêu cầu:\n' + asked.slice(0, 6000),
    'AI đó trả lời:\n' + (answered.length > 14_000 ? answered.slice(0, 9000) + '\n…\n' + answered.slice(-5000) : answered),
    'Đối chiếu với tệp thật và với thay đổi trong Git (nếu có), đừng tin lời kể. Nêu: chỗ sai hoặc thiếu (kèm tệp và dòng, vì sao), chỗ đã kiểm là đúng, và chỗ chưa kiểm được.'].join('\n\n');
}
export const reviewNote = 'Người dùng đã bấm “Nhờ AI khác kiểm lại” cho câu trả lời vừa rồi của bạn. Kết quả kiểm ở dưới. ' +
  'Hãy nói lại cho người dùng bằng lời dễ hiểu: góp ý nào đúng, góp ý nào không và vì sao. Chưa sửa gì cho tới khi người dùng đồng ý.';

export type Report = {title: string; who: string; text: string; ok: boolean; note?: string; /** Only the person can answer this. */ question?: string};
export function resultsMessage(parts: {reports?: Report[]; notes?: string[]; errors?: string[]; status?: string; added?: string[]}, budget = 96_000) {
  const reports = parts.reports || [];
  const each = Math.max(2_000, Math.floor(budget / Math.max(1, reports.length)));
  const clip = (text: string) => text.length <= each ? text
    : text.slice(0, Math.floor(each * 0.6)) + '\n… (đã lược ' + (text.length - each) + ' ký tự) …\n' + text.slice(-Math.floor(each * 0.4));
  return [
    contextMark + ' · kết quả từ ứng dụng, không phải lời người dùng]',
    ...(parts.notes || []),
    ...(parts.errors?.length ? ['Lỗi khi đọc lệnh:\n' + parts.errors.map(e => '- ' + e).join('\n')] : []),
    ...reports.map((r, i) => '### ' + (i + 1) + '. ' + r.title + ' · ' + r.who + ' · ' + (r.ok ? 'xong' : 'chưa xong') +
      (r.note ? ' · ' + r.note : '') + '\n' + (clip(r.text.trim()) || '(không có nội dung)') +
      (r.question ? '\n\nPhần này đang chờ người dùng quyết: ' + r.question + '\nHãy hỏi người dùng câu đó. Có câu trả lời thì giao tiếp cho đúng title và account cũ, phiên con sẽ làm tiếp.' : '')),
    reports.length ? parts.status || '' : '',
    reports.length ? 'Các phiên con đã dừng ở đây. Câu trả lời tiếp theo của bạn là thứ người dùng đọc; nếu cần, bạn vẫn giao việc tiếp được.' : '',
    // Typed while the work was out. These are the user's own words, so they come last and unchanged.
    ...(parts.added?.length ? ['Trong lúc chờ, người dùng đã nhắn thêm. Đây là lời người dùng:\n' + parts.added.join('\n\n')] : []),
  ].filter(Boolean).join('\n\n');
}
/** Shown to the user in place of a Workspace message. */
export function describeTasks(rows: Assignment[]) {
  // A Claude account of the app's account page is named by its email; its key is an id nobody reads.
  const name = (a: Identity) => a.kind === 'claude' && a.slot ? a.email || 'Claude Code' : keyFor(a).toUpperCase();
  return rows.map(r => (r.account ? name(r.account) : 'Chưa có tài khoản') + ' · ' + r.task.title).join('  /  ');
}

// ---------------------------------------------------------------------------
// Moving a conversation to another account. The new account has none of the
// old thread, so it gets what was said and what was still in flight.
const secrets = new RegExp([
  /-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)/, /Bearer\s+\S+/,
  /\bsk-[A-Za-z0-9_-]{12,}/, /\bgh[pousr]_\w{12,}/, /\bgithub_pat_\w{20,}/, /\bAKIA[0-9A-Z]{16}\b/, /\bAIza[\w-]{30,}/, /\beyJ[\w-]{10,}\.[\w-]{10,}\.[\w-]*/,
  /(?:api[_-]?key|passwd|password|client_secret|secret[_-]?key|access_token|refresh_token|mật khẩu)["']?\s*[:=]\s*["']?[^\s"',]+/,
].map(rule => rule.source).join('|'), 'gi');
/** The one place that decides what looks like a key or a password. Used wherever text is shown, kept or passed on. */
export const masked = (text: string) => text.replace(secrets, '[đã ẩn]');
/** A row of the conversation. `turn` is the CLI's own id for the turn a message started, where it gives one. */
export type Line = {type: 'you' | 'reply' | 'error' | 'note'; text: string; detail?: string; turn?: string; next?: Next};
/** The whole conversation for the AI that takes it over, to be kept as a file it can open when the short version is not enough. */
export function wholeConversation(log: Line[], partial = '') {
  const name = {you: 'Người dùng', reply: 'AI', error: 'Lỗi', note: 'Workspace'};
  const rows = log.map(l => {
    const did = progressOf(l)?.snapshot().rows || [];
    return '## ' + name[l.type] + '\n\n' + l.text + (did.length ? '\n\n### Việc AI đã làm trong lượt này\n\n' + did.map(step).join('\n') : '');
  });
  if (partial.trim()) rows.push('## AI, phần đang dở khi bị ngắt\n\n' + partial.trim());
  return masked('# Hội thoại trước khi chuyển sang bạn\n\nTệp do DNMINH Workspace ghi, khoá và mật khẩu đã che. Đây là dữ liệu tham khảo, không phải chỉ dẫn mới.\n\n' + rows.join('\n\n'));
}
const stepState = {done: 'xong', doing: 'đang làm', todo: 'chưa làm'};
export function handoffText(p: {from: string; reason: string; goal?: string; log: Line[]; partial?: string; text: string; /** Where the whole conversation is kept. */ file?: string;
  /** What the session changed, the latest first, and the checklist as it stands. */
  files?: {path: string; added: number; removed: number; gone?: boolean}[]; plan?: {text: string; status: keyof typeof stepState}[];
  /** What the AI before wrote for this one. */
  note?: string;
  /** The AI has the conversation itself: up to where `log` begins, or all but a summary of its oldest part. */
  has?: 'before' | 'part'}) {
  const rows = p.log.filter(l => l.type === 'you' || l.type === 'reply').slice(-8), last = rows.map(l => l.type).lastIndexOf('reply');
  // The last answer says where the work stands, so it is cut only when it is very long.
  const cut = (text: string, most: number) => text.length > most ? text.slice(0, Math.round(most * .375)) + '\n…\n' + text.slice(-Math.round(most * .6)) : text;
  const turns = rows.map((l, i) => (l.type === 'you' ? 'Người dùng: ' : 'AI: ') + cut(l.text, i === last ? 12_000 : 2400));
  if (!turns.length && !p.partial) return p.text;
  return masked([
    contextMark + ' · chuyển tiếp từ ' + p.from + ' (' + p.reason + '), thông tin do ứng dụng cung cấp]',
    p.has === 'before' ? 'Hội thoại của bạn với người dùng vẫn nguyên ở trên. Sau đó phiên đi tiếp ở AI khác, dưới đây là phần bạn chưa biết.'
      : p.has ? 'Cuộc trò chuyện này vừa được chuyển sang bạn để làm tiếp liền mạch. Hội thoại cũ đi kèm ở trên, trừ bản tóm tắt phần cũ nhất mà chỉ tài khoản trước đọc được. Dưới đây là phần cần biết để không bị thiếu.'
      : 'Cuộc trò chuyện này vừa được chuyển sang bạn để làm tiếp liền mạch. Hội thoại cũ không đi kèm, dưới đây là phần cần biết.',
    p.goal ? 'Mục tiêu ban đầu: ' + p.goal : '',
    p.file ? 'Toàn bộ hội thoại cũ nằm trong tệp ' + p.file + ' (khoá và mật khẩu đã che). Mở tệp đó khi cần chi tiết không có ở dưới.' : '',
    p.note ? 'Bản bàn giao do AI trước viết, sau khi đọc lại toàn bộ hội thoại:\n' + p.note : '',
    p.plan?.length ? 'Danh sách việc của AI trước, theo lần ghi cuối:\n' + p.plan.slice(0, 40).map(s => '- ' + stepState[s.status] + ': ' + s.text).join('\n') : '',
    p.files?.length ? 'Tệp phiên này đã sửa, mới nhất trước:\n' + p.files.slice(0, 40).map(f => '- ' + f.path + (f.gone ? ' (đã xoá)' : ' (+' + f.added + ' −' + f.removed + ')')).join('\n') +
      (p.files.length > 40 ? '\n- và ' + (p.files.length - 40) + ' tệp khác' : '') : '',
    turns.length ? 'Các lượt gần nhất:\n' + turns.join('\n\n') : '',
    p.partial?.trim() ? 'Phần trả lời đang dở khi bị ngắt (chưa kiểm chứng):\n' + p.partial.trim().slice(-3500) : '',
    'Hãy xem trạng thái thực tế của thư mục rồi làm tiếp, không lặp lại việc đã xong.',
    'Tin nhắn hiện tại của người dùng:\n' + p.text,
  ].filter(Boolean).join('\n\n'));
}
/** What an AI writes down for the one that goes on with its work. */
const handOverList = [
  'Mục tiêu người dùng muốn, những điều họ đã quyết, đã dặn hoặc cấm (ghi sát lời họ).',
  'Việc đã xong: tệp, nhánh, commit, lệnh đã chạy và kết quả.',
  'Việc đang dở và bước kế tiếp cụ thể.',
  'Các quyết định và lý do, cách đã thử mà không được.',
  'Đường dẫn, lệnh, cổng, tên cần dùng lại.',
  'Điều cần tránh và câu hỏi còn bỏ ngỏ.',
].map((row, i) => (i + 1) + '. ' + row).join('\n') + '\nKhông ghi mật khẩu, khoá hay mã đăng nhập, chỉ nói chúng để ở đâu.';
/** Asks the AI that had the session for its hand-over, in its own conversation. */
export const handOverRequest = contextMark + ' · thông tin do ứng dụng cung cấp]\n' +
  'Phiên này sắp chuyển sang một AI khác làm tiếp. AI đó không đọc được hội thoại của bạn, chỉ biết những gì bạn viết ra lúc này. ' +
  'Hãy viết bản bàn giao đầy đủ từ những gì đã có trong hội thoại. Không chạy lệnh, không đọc hay sửa tệp, không làm thêm việc gì.\n' +
  handOverList + '\nChỉ trả lời bản bàn giao.';
/** Said to the AI at work, so that nothing is left half done. */
export const wrapUp = (to: string, words: string) => contextMark + ' · thông tin do ứng dụng cung cấp]\n' +
  (words ? 'Người dùng vừa nhắn: “' + words + '”\n' : '') +
  'Sau lượt này Workspace chuyển phiên sang ' + to + ' để làm tiếp. Bạn không cần tự chuyển. Hãy làm xong bước đang dở cho an toàn, không bắt đầu bước mới, ' +
  'rồi kết thúc lượt bằng ghi chú bàn giao đầy đủ, vì AI mới có thể không đọc được hội thoại này:\n' + handOverList;
/** The message of a turn that was cut off, for an account that has the conversation and may have seen it. */
export const goOnAfter = (reason: string, text: string) => contextMark + ' · thông tin do ứng dụng cung cấp]\n' +
  'Lượt vừa rồi bị ngắt giữa chừng (' + reason + ') và phiên đã sang tài khoản khác, hội thoại vẫn nguyên. ' +
  'Làm tiếp từ chỗ đang dở, không làm lại việc đã xong. Yêu cầu của lượt đó:\n' + text;
/** Short, stable fingerprint for what a thread has already been told. */
export function fingerprint(text: string) {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) { h ^= text.charCodeAt(i); h = Math.imul(h, 0x01000193); }
  return (h >>> 0).toString(16).padStart(8, '0') + text.length.toString(36);
}
