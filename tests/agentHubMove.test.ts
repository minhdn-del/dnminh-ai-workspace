import test from 'node:test';
import assert from 'node:assert/strict';
import {moveRequest, moveSaid, resolveMove} from '../src/pages/agentHub/moving';
import type {Identity} from '../src/pages/agentHub/hub';

// Changing the AI of a session by saying so. Tauri and the browser are the only stand-ins.
type Req = Record<string, unknown>;
type Says = {onmessage?: (message: unknown) => void};
const claudeModels = [
  {id: 'default', label: 'Default', efforts: ['low', 'medium', 'high', 'xhigh', 'max'], base: true, resolved: 'claude-sonnet-5-6'},
  {id: 'opus', label: 'Opus', efforts: ['low', 'medium', 'high', 'xhigh', 'max'], resolved: 'claude-opus-5-6'},
  {id: 'opus[1m]', label: 'Opus (1M)', efforts: ['low', 'high'], resolved: 'claude-opus-5-6[1m]'},
  {id: 'haiku', label: 'Haiku', efforts: [], resolved: 'claude-haiku-5-5'},
];
const codexModels = [
  {id: 'gpt-6.3-astra', label: 'GPT-6.3-Astra', efforts: ['low', 'medium', 'high'], base: true},
  {id: 'gpt-6.2-astra', label: 'GPT-6.2-Astra', efforts: ['low', 'medium', 'high']},
  {id: 'gpt-6.2-sol', label: 'GPT-6.2-Sol', efforts: ['low', 'medium', 'high']},
];
const five = (used: number) => ({used, minutes: 300, reset: Math.round(Date.now() / 1000) + 3600});
const account = (kind: 'codex' | 'claude' | 'agy', slot: string, more: Partial<Identity> = {}) => ({
  kind, slot, installed: true, logged: true, email: (slot || kind) + '@example.test', quota: [five(10)],
  models: kind === 'claude' ? claudeModels : kind === 'codex' ? codexModels : [], ...more}) as Identity;
const tk1 = account('codex', 'tk1'), tk2 = account('codex', 'tk2'), claude = account('claude', ''), agy = account('agy', '', {quota: undefined});
const everyone = [tk1, tk2, claude, agy];

/** What a message asks for, as "account model effort", with + for more to do and ! for right away. */
function heard(text: string, from = {key: 'tk1', model: '', effort: ''}, accounts = everyone) {
  const wish = moveRequest(text, accounts);
  if (!wish) return '';
  const to = resolveMove(wish, from, accounts);
  return ('error' in to ? to.error : [to.key, to.model, to.effort].filter(Boolean).join(' ')) + (wish.more ? ' +' : '') + (wish.now ? ' !' : '');
}

test('the messages that were not understood on 28/12 are understood', () => {
  assert.equal(heard('bạn chuyển claude opus 5.6 high làm nốt đi'), 'claude opus high +');
  assert.equal(heard('chuyển sang tk claude của tôi ấy'), 'claude');
  assert.equal(heard('mình muốn dùng tk claude tiếp tục'), 'claude +');
});

test('the AI, the model, the effort and "ngay" are read in everyday words, with or without accents', () => {
  for (const [text, want] of [
    ['Chuyển sang Claude', 'claude'],
    ['chuyen sang claude opus 5.6 muc cao', 'claude opus high'],
    ['Chuyển sang Claude Opus 5.6 mức suy luận rất cao nhé', 'claude opus xhigh'],
    ['Đổi qua Opus 5.6, mức cao', 'claude opus high'],
    ['Chuyển ngay sang Claude Opus 5.6', 'claude opus !'],
    ['chuyển sang Claude ngay đi', 'claude !'],
    ['đổi sang tk2', 'tk2'],
    ['chuyển sang tài khoản TK2 rồi sửa nốt lỗi đăng nhập', 'tk2 +'],
    ['Chuyển sang GPT-6.2-Sol', 'tk1 gpt-6.2-sol'],
    ['đổi sang tài khoản khác', 'tk2'],
    ['bàn giao cho Claude làm tiếp', 'claude +'],
    ['Chuyển sang Antigravity', 'agy'],
    ['Chuyển sang Claude Opus 5.6 mức cao.\nXong thì chạy kiểm thử.', 'claude opus high +'],
  ]) assert.equal(heard(text), want, text);
});

test('talking about the AIs, asking, or saying no changes nothing', () => {
  for (const text of [
    'Đừng chuyển sang Claude', 'không chuyển sang claude', 'Chuyển sang Claude được không?', 'chuyển sang claude có mất nội dung không',
    'Sửa nút chuyển sang Claude đang bị mờ', 'chuyển claude thành màu xanh', 'Đổi Claude Code sang bản mới', 'giao cho Claude kiểm lại phần này',
    'chuyển cho Claude kiểm lại phần này', 'Dùng Claude có tốn không', 'chuyển sang trang tài khoản', 'đổi sang phiên khác', 'Claude Opus 5.6',
    'chuyển sang claude bị lỗi rồi', 'đổi mô hình', 'tự đổi tài khoản nhé', '', 'chuyển sang',
  ]) assert.equal(heard(text), '', text);
});

test('a model or an account that is not there is said, never replaced by another', () => {
  assert.match(heard('Chuyển sang Claude Opus 4.1'), /không có mô hình “opus 4\.1”.*Claude Opus 5\.6/);
  assert.match(heard('chuyển sang tk7'), /TK7/);
  assert.match(heard('chuyển sang Claude', undefined, [tk1, tk2]), /Claude Code/);
  assert.match(heard('chuyển sang Claude', undefined, [tk1, {...claude, logged: false}]), /chưa sẵn sàng/);
  assert.match(heard('chuyển sang Claude', undefined, [tk1, {...claude, quota: [five(100)]}]), /hết hạn mức/);
});

test('what stays the same is kept, and an effort the model lacks is left out', () => {
  const now = {key: 'claude', model: 'opus', effort: 'high'};
  assert.equal(heard('đổi sang mức thấp', now), '', 'an effort alone names no AI');
  assert.equal(heard('chuyển sang Claude', now), 'claude opus high');
  assert.equal(heard('chuyển sang Haiku mức cao', now), 'claude haiku');
  assert.equal(heard('chuyển sang Codex', now), 'tk1');
});

test('an AI may only move the session when the person named where to', () => {
  const wish = moveRequest('Chuyển sang Claude Opus 5.6', everyone)!;
  assert.equal(moveSaid('nghĩa là đổi sang phiên claude ấy tôi tưởng bạn biết chức năng này', wish), true);
  assert.equal(moveSaid('đổi con khác đi', moveRequest('chuyển sang tài khoản khác', everyone)!), true);
  assert.equal(moveSaid('Sửa lỗi đăng nhập giúp tôi', wish), false);
});

const store = new Map<string, string>();
let asked: Req[] = [];
let turns: {id: unknown; says?: Says; done: (text: string, error?: string) => void}[] = [];
let callback = 0;
async function backend(_command: string, args: {req: Req; events?: Says}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: true, agy: false, slots: ['tk1', 'tk2'], parallel: 2, claudeAccounts: []};
  if (req.action === 'profile') return {logged: true, email: String(req.slot || req.kind) + '@example.test', quota: [five(10)], models: req.kind === 'claude' ? claudeModels : codexModels};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'history') return [{type: 'you', text: 'Sửa lỗi đăng nhập'}, {type: 'reply', text: 'Còn dở: tệp b.ts.'}];
  if (req.action === 'handoff') return 'D:/handoff/1.md';
  if (['run', 'steer', 'stop'].includes(String(req.action))) asked.push(req);
  if (req.action === 'stop') finish('', 'Đã dừng.');
  if (req.action === 'run') {
    const text = await new Promise<string>((ok, no) => turns.push({id: req.id, says: args.events, done: (said, error) => error ? no(Error(error)) : ok(said)}));
    return {thread: 'thread-' + asked.length, text};
  }
  return null;
}
const finish = (text = 'Xong.', error?: string) => turns.shift()?.done(text, error);
Object.defineProperty(globalThis, 'localStorage', {configurable: true, value: {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
}});
Object.assign(globalThis, {
  window: globalThis,
  document: {hasFocus: () => true, visibilityState: 'visible', addEventListener: () => {}},
  __TAURI_INTERNALS__: {transformCallback: () => ++callback, unregisterCallback: () => {}, invoke: backend},
  requestAnimationFrame: (fn: () => void) => setTimeout(fn, 0),
  cancelAnimationFrame: (timer: ReturnType<typeof setTimeout>) => clearTimeout(timer),
});
/** Until nothing has been sent for a while: a fixed wait is too short on a busy machine. */
const settle = async () => {
  for (let still = 0, seen = asked.length; still < 3; seen = asked.length) {
    await new Promise(resolve => setTimeout(resolve, 25));
    still = asked.length === seen ? still + 1 : 0;
  }
};

/** A session on tk1 that has answered once, or is at work on its first message. */
async function open(working: boolean) {
  asked = []; turns = [];
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create(['tk1'], 'D:/app');
  const id = (JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string}[]).at(-1)!.id;
  const now = () => hub.session(id)!;
  const send = async (text: string) => { hub.patch(id, {draft: text}); hub.sendChat(now()); await settle(); };
  await send('Sửa lỗi đăng nhập');
  if (!working) { finish('Đã sửa một nửa.'); await settle(); }
  const runs = () => asked.filter(r => r.action === 'run' && r.id === id), notes = () => now().log.filter(l => l.type === 'note').map(l => l.text).join('\n');
  return {hub, id, now, send, runs, notes};
}

test('between turns the session changes AI without spending a turn, and the next message carries the work over', async () => {
  const s = await open(false);
  await s.send('Chuyển sang Claude Opus 5.6 mức cao');
  assert.deepEqual([s.now().key, s.now().model, s.now().effort, s.now().running], ['claude', 'opus', 'high', false]);
  assert.equal(s.runs().length, 1);
  assert.match(s.notes(), /TK1 sang Claude Opus 5\.6 · Cao/);
  await s.send('Làm tiếp đi');
  const next = s.runs()[1];
  assert.deepEqual([next.kind, next.model, next.effort], ['claude', 'opus', 'high']);
  assert.match(String(next.text), /Đã sửa một nửa\.[\s\S]*Làm tiếp đi$/);
  finish(); await settle();
});

test('with more to do, the new AI starts at once and hears the whole message', async () => {
  const s = await open(false);
  await s.send('bạn chuyển claude opus 5.6 high làm nốt đi');
  assert.equal(s.now().key, 'claude');
  const next = s.runs()[1];
  assert.equal(next.kind, 'claude');
  assert.match(String(next.text), /Đã sửa một nửa\.[\s\S]*làm nốt đi/);
  finish('Đã xong hẳn.'); await settle();
  assert.equal(s.now().running, false);
  assert.equal(s.now().log.at(-1)!.text, 'Đã xong hẳn.');
});

test('while the AI works it is told to finish safely and leave a note, then the new AI carries on by itself', async () => {
  const s = await open(true);
  await s.send('Chuyển sang Claude Opus 5.6 mức cao');
  assert.deepEqual([s.now().key, s.now().moving?.key, s.now().draft], ['tk1', 'claude', '']);
  turns[0].says?.onmessage?.({type: 'activity', state: 'ended', kind: 'edit', item: 'e1', text: 'Sửa src/a.ts', detail: 'update src/a.ts\n-cũ\n+mới'});
  turns[0].says?.onmessage?.({type: 'plan', text: 'Việc cần làm', steps: [{text: 'Sửa a.ts', status: 'done'}, {text: 'Sửa b.ts', status: 'todo'}]});
  const told = asked.filter(r => r.action === 'steer');
  assert.equal(told.length, 1);
  assert.match(String(told[0].text), /bàn giao/);
  assert.equal(asked.filter(r => r.action === 'stop').length, 0);
  finish('Đã sửa tệp a.ts. Còn dở: tệp b.ts.'); await settle();
  const next = s.runs()[1];
  assert.deepEqual([next.kind, next.model, next.effort], ['claude', 'opus', 'high']);
  assert.match(String(next.text), /Còn dở: tệp b\.ts/);
  assert.match(String(next.text), /- src\/a\.ts \(\+1 −1\)/);
  assert.match(String(next.text), /- chưa làm: Sửa b\.ts/);
  assert.deepEqual([s.now().key, s.now().moving, s.now().running], ['claude', undefined, true]);
  finish('b.ts cũng xong.'); await settle();
  assert.equal(s.now().running, false);
  assert.equal(s.runs().length, 2);
});

test('"ngay" stops the AI and what it had written so far goes along', async () => {
  const s = await open(true);
  turns[0].says?.onmessage?.({type: 'text', text: 'Đang sửa b.ts'});
  await settle();
  await s.send('chuyển ngay sang Claude');
  assert.equal(asked.filter(r => r.action === 'stop').length, 1);
  assert.equal(asked.filter(r => r.action === 'steer').length, 0);
  const next = s.runs()[1];
  assert.equal(next.kind, 'claude');
  assert.equal(s.now().log.some(l => l.type === 'error'), false, 'a stop the person asked for is no error');
  finish(); await settle();
});

test('a move that waits can be hurried or dropped', async () => {
  const s = await open(true);
  await s.send('Chuyển sang Claude');
  s.hub.dropMove(s.id);
  assert.equal(s.now().moving, undefined);
  s.hub.askMove(s.id, 'claude');
  assert.equal(s.now().moving?.key, 'claude');
  s.hub.hurryMove(s.id); await settle();
  assert.equal(s.now().key, 'claude');
  assert.equal(s.runs()[1].kind, 'claude');
  finish(); await settle();
});

test('the AI running out before it is done does not lose the move', async () => {
  const s = await open(true);
  await s.send('Chuyển sang Claude');
  finish('', "You've hit your usage limit."); await settle();
  assert.equal(s.now().key, 'claude');
  assert.equal(s.runs()[1].kind, 'claude');
  finish(); await settle();
});

test('Stop still means stop: the session is on the new AI, and nothing runs', async () => {
  const s = await open(true);
  await s.send('Chuyển sang Claude');
  await s.hub.stop(s.now()); await settle();
  assert.deepEqual([s.now().key, s.now().moving, s.now().running], ['claude', undefined, false]);
  assert.equal(s.runs().length, 1);
});

test('the AI can ask for the move when the person said it in other words', async () => {
  const s = await open(false);
  await s.send('nghĩa là đổi sang phiên claude ấy tôi tưởng bạn biết chức năng này');
  finish('Đang dở tệp b.ts.\n\n```dnminh\n{"switch":"Claude Opus 5.6 mức cao"}\n```'); await settle();
  assert.deepEqual([s.now().key, s.now().model, s.now().effort], ['claude', 'opus', 'high']);
  assert.match(String(s.runs()[2].text), /Đang dở tệp b\.ts/);
  finish(); await settle();
});

test('a move the person never asked for becomes a question with a button', async () => {
  const s = await open(false);
  await s.send('Sửa nốt đi');
  finish('Xong.\n\n```dnminh\n{"switch":"Claude Opus 5.6"}\n```'); await settle();
  assert.deepEqual([s.now().key, s.now().running], ['tk1', false]);
  const next = s.now().log.at(-1)!.next!;
  assert.match(next.ask!, /Claude Opus 5\.6/);
  assert.equal(heard(next.actions[0]), 'claude opus +', 'pressing it moves the session and goes on');
});

test('a move that cannot be made keeps the words in the box', async () => {
  const s = await open(false);
  await s.send('Chuyển sang Claude Opus 4.1');
  assert.deepEqual([s.now().key, s.now().draft], ['tk1', 'Chuyển sang Claude Opus 4.1']);
  assert.equal(s.runs().length, 1);
});

test('a conversation not on screen yet is read before the session leaves its account', async () => {
  const s = await open(false);
  s.hub.patch(s.id, {log: []});
  await s.send('Chuyển sang Claude');
  await s.send('Làm tiếp');
  assert.match(String(s.runs().at(-1)!.text), /Còn dở: tệp b\.ts/);
  finish(); await settle();
  s.hub.patch(s.id, {log: []});
  await s.hub.chooseAccount(s.id, 'tk2');
  assert.equal(s.now().key, 'tk2');
  assert.ok(s.now().log.some(l => l.text === 'Còn dở: tệp b.ts.'));
});
