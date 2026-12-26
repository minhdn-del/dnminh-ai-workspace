import test from 'node:test';
import assert from 'node:assert/strict';
import {forAntigravity, masked, parseDirectives, resultsMessage, reviewer, workOrder, workerBrief} from '../src/pages/agentHub/workspace';
import type {Identity} from '../src/pages/agentHub/hub';

// The hub talks to Tauri and to the browser. Both are stand-ins here, and only they.
type Req = Record<string, unknown>;
const store = new Map<string, string>();
let runs: Req[] = [], files: Req[] = [];
let answer: (run: Req, n: number) => string = () => 'Xong.';
let failure: (run: Req) => string = () => '';
let handoff: () => string = () => 'D:/data/handoff/a.md';
let callback = 0;
async function backend(_command: string, args: {req: Req}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: true, agy: true, slots: ['tk1', 'tk2'], parallel: 2, claudeAccounts: []};
  if (req.action === 'profile') return {logged: true, email: (req.slot || req.kind) + '@example.test', quota: [{used: 10, minutes: 300, reset: 0}]};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'handoff') { files.push(req); return handoff(); }
  if (req.action === 'run') {
    runs.push(req);
    const error = failure(req);
    if (error) throw new Error(error);
    return {thread: 'thread-' + req.id, text: answer(req, runs.length)};
  }
  return null;
}
Object.defineProperty(globalThis, 'localStorage', {configurable: true, value: {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
}});
Object.assign(globalThis, {
  window: globalThis,
  __TAURI_INTERNALS__: {transformCallback: () => ++callback, unregisterCallback: () => {}, invoke: backend},
  requestAnimationFrame: (fn: () => void) => setTimeout(fn, 0),
  cancelAnimationFrame: (timer: ReturnType<typeof setTimeout>) => clearTimeout(timer),
});
const layout = () => JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string}[];
const block = (value: unknown) => '```dnminh\n' + JSON.stringify(value) + '\n```';
async function open(key = 'tk1') {
  runs = []; files = []; answer = () => 'Xong.'; failure = () => ''; handoff = () => 'D:/data/handoff/a.md';
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create([key], 'D:/app');
  const id = layout().at(-1)!.id;
  const send = async (text: string) => { hub.patch(id, {draft: text}); await hub.run(id); };
  const child = () => layout().map(row => hub.session(row.id)!).filter(x => x.branch?.owner === id);
  return {hub, id, send, child, now: () => hub.session(id)!};
}
const from = (id: string) => runs.filter(r => r.id === id).map(r => String(r.text));

test('work is handed out with its goal, the files it may change and what done means', async () => {
  const {directives, errors} = parseDirectives(block({delegate: [{title: 'Phí', task: 'Sửa phí giao', files: ['src/fee.ts', 7, ' src/fee.test.ts '], done: 'Kiểm thử phí đạt'}]}));
  assert.deepEqual(errors, []);
  const [given] = directives;
  assert.ok(given.kind === 'delegate');
  assert.deepEqual([given.tasks[0].files, given.tasks[0].done], [['src/fee.ts', 'src/fee.test.ts'], 'Kiểm thử phí đạt']);
  const order = workOrder(given.tasks[0]);
  for (const part of ['Mục tiêu:\nSửa phí giao', 'Tệp được sửa: src/fee.ts, src/fee.test.ts', 'Xong nghĩa là: Kiểm thử phí đạt']) assert.ok(order.includes(part), part);
  // An order without the two extra parts is the task as the AI wrote it.
  assert.equal(workOrder({title: 'a', task: 'Đọc mã'}), 'Đọc mã');
  const s = await open();
  answer = (run, n) => n === 1 ? block({delegate: [{title: 'Phí', task: 'Sửa phí giao', files: ['src/fee.ts'], done: 'Kiểm thử phí đạt'}]}) : 'Xong.';
  await s.send('Sửa phí');
  assert.ok(String(runs[1].text).includes('Tệp được sửa: src/fee.ts'));
});

test('a sub-session is told how to report, and gets the notes saved for the project', () => {
  const claude = {kind: 'claude', slot: '', installed: true} as Identity;
  const base = {account: claude, folder: 'D:/app', access: 'agent' as const, lead: 'TK1', goal: 'Sửa phí'};
  const brief = workerBrief({...base, notes: 'Phí tính theo km'});
  for (const part of ['Phí tính theo km', 'Đã làm', 'Đã kiểm', 'Còn lại']) assert.ok(brief.includes(part), part);
  assert.ok(!workerBrief(base).includes('Ghi nhớ người dùng'));
});

test('Antigravity hears the notes and the brief in front of the message, once', () => {
  assert.equal(forAntigravity('Sửa phí', ''), 'Sửa phí');
  const text = forAntigravity('Sửa phí', 'Phí tính theo km');
  assert.ok(text.startsWith('[DNMINH Workspace') && text.includes('Phí tính theo km') && text.endsWith('Sửa phí'));
});

test('a sub-session on Antigravity is told what the others are told', async () => {
  const s = await open();
  s.hub.setAutoSwitch(s.id, true);
  answer = (_run, n) => n === 1 ? block({delegate: [{title: 'Phụ', task: 'Đọc mã', account: 'antigravity'}]}) : 'Xong.';
  await s.send('Chia việc');
  assert.equal(runs[1].kind, 'agy');
  assert.ok(String(runs[1].text).startsWith('[DNMINH Workspace') && String(runs[1].text).endsWith('Đọc mã'));
});

test('a sub-session that is stuck asks the main AI first, and carries on with the answer', async () => {
  const s = await open();
  answer = (run, n) => n === 1 ? block({delegate: [{title: 'Phí', task: 'Sửa phí giao'}]})
    : run.id === s.id && String(run.text).includes('Tính theo km hay theo cân?') ? 'Theo km.'
    : run.id !== s.id && !String(run.text).includes('Theo km.') ? 'Em cần biết thêm.\n' + block({ask: 'Tính theo km hay theo cân?'}) : 'Xong.';
  await s.send('Sửa phí');
  const child = s.child()[0];
  assert.equal(from(s.id).length, 3, 'hand out, answer the question, read the result');
  assert.equal(from(child.id).length, 2);
  assert.ok(from(child.id)[1].includes('Theo km.'));
  assert.ok(from(s.id)[2].includes('Xong.') && !from(s.id)[2].includes('người dùng quyết'));
  assert.ok(s.now().log.some(row => row.type === 'note' && row.text.includes('Tính theo km hay theo cân?')), 'the person sees that it was asked');
});

test('what the main AI cannot answer goes to the person, never decided for them', async () => {
  const s = await open();
  answer = (run, n) => n === 1 ? block({delegate: [{title: 'Phí', task: 'Sửa phí giao'}]})
    : run.id !== s.id ? block({ask: 'Có được xoá bảng giá cũ không?'})
    : String(run.text).includes('câu hỏi từ phiên con') ? block({user: 'Có được xoá bảng giá cũ không?'}) : 'Hỏi bạn nhé.';
  await s.send('Sửa phí');
  assert.equal(from(s.child()[0].id).length, 1, 'the sub-session waits for the person');
  const result = from(s.id)[2];
  assert.ok(result.includes('chưa xong') && result.includes('người dùng quyết') && result.includes('Có được xoá bảng giá cũ không?'));
});

test('a sub-session that keeps asking is stopped after three questions', async () => {
  const s = await open();
  answer = (run, n) => n === 1 ? block({delegate: [{title: 'Phí', task: 'Sửa phí giao'}]})
    : run.id !== s.id ? block({ask: 'Còn gì nữa?'}) : 'Cứ làm đi.';
  await s.send('Sửa phí');
  assert.equal(from(s.child()[0].id).length, 4);
});

test('the reviewer is another vendor when there is one, and never an account that has run out', () => {
  const account = (kind: string, slot: string, used: number) => ({kind, slot, installed: true, logged: true, email: slot + kind + '@example.test', quota: [{used, minutes: 300, reset: 0}]}) as Identity;
  const me = account('codex', 'tk1', 10), other = account('codex', 'tk2', 0), claude = account('claude', '', 60), agy = account('agy', '', 0);
  assert.equal(reviewer(me, [me, other, claude, agy]), claude);
  assert.equal(reviewer(me, [me, other, account('claude', '', 100), agy]), agy);
  assert.equal(reviewer(me, [me, other]), other);
  assert.equal(reviewer(me, [me]), me);
  assert.equal(reviewer(claude, [me, other, claude]), other);
});

test('asking another AI to check runs read-only, and the main AI tells the person what it makes of it', async () => {
  const s = await open();
  answer = () => 'Đã sửa phí.';
  await s.send('Sửa phí giao');
  runs = [];
  answer = run => run.id === s.id ? 'Đúng một chỗ.' : 'Thiếu kiểm thử ở fee.ts:3';
  await s.hub.review(s.id);
  assert.deepEqual(runs.map(r => [r.kind, r.access]), [['claude', 'read'], ['codex', 'agent']]);
  for (const part of ['Sửa phí giao', 'Đã sửa phí.', 'không sửa']) assert.ok(String(runs[0].text).includes(part), part);
  assert.ok(String(runs[1].text).includes('Thiếu kiểm thử ở fee.ts:3') && String(runs[1].text).includes('đồng ý'));
  assert.equal(s.now().log.at(-1)!.text, 'Đúng một chỗ.');
  assert.equal(s.now().key, 'tk1', 'the session itself stays where it is');
});

test('secrets are masked wherever text leaves a conversation', () => {
  const key = ['-----BEGIN PRIVATE KEY-----', 'MIIabc', '-----END PRIVATE KEY-----'].join('\n');
  const kept = 'token hạn mức còn 5';
  const text = masked(['password=abc123XYZ', 'Bearer abcdefgh', 'client_secret: "q1w2e3r4"', 'mật khẩu: hoahong', 'A' + 'KIA' + 'ABCDEFGHIJKLMNOP', key, kept].join('\n'));
  for (const secret of ['abc123XYZ', 'abcdefgh', 'q1w2e3r4', 'hoahong', 'ABCDEFGHIJKLMNOP', 'MIIabc']) assert.ok(!text.includes(secret), secret);
  assert.ok(text.includes(kept));
});

test('changing the AI midway takes the whole conversation along in a file, with secrets masked', async () => {
  const s = await open();
  for (let i = 1; i <= 6; i++) { answer = () => 'Trả lời ' + i; await s.send(i === 1 ? 'Việc 1 password=abc123XYZ' : 'Việc ' + i); }
  s.hub.patch(s.id, {key: 'claude'});
  await s.send('Làm tiếp');
  assert.equal(files.length, 1);
  const whole = String(files[0].text);
  for (let i = 1; i <= 6; i++) assert.ok(whole.includes('Việc ' + i) && whole.includes('Trả lời ' + i), String(i));
  assert.ok(!whole.includes('abc123XYZ') && !whole.includes('Làm tiếp'));
  assert.ok(String(runs.at(-1)!.text).includes('D:/data/handoff/a.md'));
  // Without the file the message still carries the recent turns, as before.
  handoff = () => { throw new Error('đĩa đầy'); };
  s.hub.patch(s.id, {key: 'tk2'});
  await s.send('Tiếp nữa');
  assert.ok(String(runs.at(-1)!.text).includes('Trả lời 6') && !String(runs.at(-1)!.text).includes('handoff'));
});

test('a question left for the person is spelled out for the main AI', () => {
  const text = resultsMessage({reports: [{title: 'Phí', who: 'TK2', text: 'Đang chờ', ok: false, question: 'Xoá không?'}]});
  assert.ok(text.includes('người dùng quyết') && text.includes('Xoá không?') && text.includes('đúng title'));
});
