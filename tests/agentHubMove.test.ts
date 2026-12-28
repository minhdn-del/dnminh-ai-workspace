import test from 'node:test';
import assert from 'node:assert/strict';
import {goalName, moveRequest, moveSaid, resolveMove} from '../src/pages/agentHub/moving';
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

const khoa = account('claude', 'claude_1', {email: 'khoa@x.test', quota: [five(20)]}), congty = account('claude', 'claude_2', {email: 'lan.congty@x.test', quota: [five(60)]});
const many = [tk1, {...tk2, email: 'lan@y.test'}, account('codex', 'tk3', {quota: [five(5)]}), khoa, congty, agy];
test('with several accounts, the vendor, the name of the account and the model say exactly which', () => {
  const from = {key: 'claude_1', model: '', effort: ''};
  for (const [text, want] of [
    ['chuyển sang tk claude congty opus 5.6 mức cao', 'claude_2 opus high'],
    ['chuyển sang Claude lan.congty', 'claude_2'],
    ['chuyển sang claude khoa làm tiếp', 'claude_1 +'],
    ['chuyển sang tk codex tk2 gpt-6.2-sol', 'tk2 gpt-6.2-sol'],
    ['chuyển sang codex lan', 'tk2'],
    ['chuyển sang anti', 'agy'],
    ['đổi sang tk anti làm tiếp', 'agy +'],
    ['chuyển sang Claude khác', 'claude_2'],
    ['chuyển sang claude khác làm tiếp đi', 'claude_2 +'],
    ['chuyển sang codex khác', 'tk3'],
    ['chuyển sang congty', 'claude_2'],
    ['chuyển lại sang TK2', 'tk2'],
    ['quay lại tk2 làm tiếp', 'tk2 +'],
    ['trở về Codex lan', 'tk2'],
    ['Chuyển sang Codex', 'tk3'],
  ]) assert.equal(heard(text, from, many), want, text);
  assert.equal(heard('chuyển sang Claude', undefined, many), 'claude_1', 'only the vendor: the one with the most left');
  assert.match(heard('chuyển sang claude tk2', from, many), /Claude.*khoa.*congty/);
  assert.match(heard('chuyển sang claude khác', from, [tk1, khoa]), /Claude.*khác/);
  assert.equal(heard('chuyển sang Claude mình xem thử', from, many), '', '“mình” is no name');
  assert.equal(heard('quay lại codex.rs sửa tiếp', from, many), '', 'a file is no AI');
  assert.equal(heard('quay lại việc cũ', from, many), '');
});
test('an account is named so that it can be told from the others, and said back the same way', () => {
  const name = (key: string, model = '', effort = '', all = many) => goalName({key, model, effort}, all.find(a => (a.slot || a.kind) === key), all);
  assert.equal(name('claude_2', 'opus', 'high'), 'Claude lan.congty · Opus 5.6 · Cao');
  assert.equal(name('claude_1'), 'Claude khoa');
  assert.equal(name('claude', 'opus', '', everyone), 'Claude Opus 5.6');
  assert.equal(name('tk2', 'gpt-6.2-sol'), 'Codex TK2 · GPT-6.2-Sol');
  assert.equal(name('agy'), 'Antigravity');
  for (const key of ['claude_1', 'claude_2', 'tk2', 'tk3', 'agy']) assert.equal(heard('chuyển sang ' + name(key), {key: 'tk1', model: '', effort: ''}, many), key);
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
/** What the core says when a Codex conversation is to be copied, the Claude logins it lists, and what was kept as a file. */
let copies: () => unknown = () => ({thread: 'copied', whole: true});
let claudes: object[] = [], kept = '';
async function backend(_command: string, args: {req: Req; events?: Says}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: true, agy: false, slots: ['tk1', 'tk2'], parallel: 2, claudeAccounts: claudes};
  if (req.action === 'profile') return {logged: true, email: String(req.slot || req.kind).replace('claude_', '') + '@example.test', quota: [five(10)], models: req.kind === 'claude' ? claudeModels : codexModels};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'history') return [{type: 'you', text: 'Sửa lỗi đăng nhập'}, {type: 'reply', text: 'Còn dở: tệp b.ts.'}];
  if (req.action === 'handoff') { kept = String(req.text); return 'D:/handoff/1.md'; }
  if (req.action === 'carry') { asked.push(req); return copies(); }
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

let opened = '';
/** A session on tk1 that has answered once, or is at work on its first message. */
async function open(working: boolean, first = 'tk1') {
  asked = []; turns = []; kept = '';
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  // Only so many sessions can be open, and every test opens its own.
  if (opened) { hub.patch(opened, {draft: '', files: [], queuedMessages: undefined}); hub.drop(opened); }
  hub.create([first], 'D:/app');
  const id = (JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string}[]).at(-1)!.id;
  opened = id;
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

const bare = (text: unknown) => !String(text).includes('[DNMINH Workspace');
test('another account of the same vendor goes on in the very same conversation', async () => {
  const s = await open(false);
  await s.send('Chuyển sang TK2 làm tiếp');
  const copy = asked.find(r => r.action === 'carry')!;
  assert.deepEqual([copy.kind, copy.from, copy.slot, copy.thread], ['codex', 'tk1', 'tk2', 'thread-1']);
  const next = s.runs()[1];
  assert.deepEqual([next.slot, next.thread], ['tk2', 'copied']);
  assert.ok(bare(next.text), 'it has everything already, so nothing is retold');
  assert.match(String(next.text), /làm tiếp/);
  finish(); await settle();
  assert.equal(s.runs().length, 2);
});

test('picked without a message, the next one goes on in the same conversation too, also after a restart', async () => {
  const s = await open(false);
  await s.send('Chuyển sang TK2');
  const kept = (JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string; origins?: {codex?: object}}[]).find(x => x.id === s.id)!;
  assert.ok(kept.origins?.codex, 'where the conversation is survives a restart');
  await s.send('Sửa nốt b.ts');
  assert.deepEqual([s.runs()[1].thread, s.runs()[1].text], ['copied', 'Sửa nốt b.ts']);
  finish(); await settle();
});

test('two Claude accounts share one conversation', async () => {
  claudes = [{id: 'claude_khoa', email: 'khoa@example.test', current: true}, {id: 'claude_lan', email: 'lan@example.test', current: false}];
  const s = await open(false, 'claude_khoa');
  await s.send('Chuyển sang Claude lan opus làm tiếp');
  const next = s.runs()[1];
  assert.deepEqual([next.slot, next.model, next.thread], ['claude_lan', 'opus', 'thread-1']);
  assert.ok(bare(next.text));
  assert.match(s.notes(), /Claude khoa sang Claude lan · Opus 5\.6/);
  finish(); await settle();
  claudes = [];
});

test('coming back to an AI, it goes on in its own conversation and is told what the other one did', async () => {
  const s = await open(false);
  await s.send('Chuyển sang Claude làm tiếp');
  finish('Claude đã thêm tệp c.ts.'); await settle();
  await s.send('Chuyển lại sang TK1 làm tiếp');
  const back = s.runs()[2];
  assert.deepEqual([back.slot, back.thread], ['tk1', 'thread-1']);
  assert.equal(asked.some(r => r.action === 'carry'), false, 'it never left this account');
  assert.match(String(back.text), /Claude đã thêm tệp c\.ts/);
  assert.doesNotMatch(String(back.text), /Đã sửa một nửa/, 'what it knows is not retold');
  finish(); await settle();
});

test('a part that could not come along is told, and a conversation that cannot be taken falls back to the full hand-over', async () => {
  copies = () => ({thread: 'copied', whole: false});
  let s = await open(false);
  await s.send('Chuyển sang TK2 làm tiếp');
  assert.equal(s.runs()[1].thread, 'copied');
  assert.match(String(s.runs()[1].text), /Đã sửa một nửa\./);
  finish(); await settle();
  copies = () => { throw Error('Hội thoại quá lớn.'); };
  s = await open(false);
  await s.send('Chuyển sang TK2 làm tiếp');
  assert.equal(s.runs()[1].thread, undefined);
  assert.match(String(s.runs()[1].text), /Đã sửa một nửa\./);
  finish(); await settle();
  // The copy is there but the other account will not open it.
  copies = () => ({thread: 'copied', whole: true});
  s = await open(false);
  await s.send('Chuyển sang TK2 làm tiếp');
  finish('', 'no rollout found for thread id copied'); await settle();
  assert.equal(s.runs()[2].thread, undefined);
  assert.match(String(s.runs()[2].text), /Đã sửa một nửa\.[\s\S]*làm tiếp/);
  finish('Xong hẳn.'); await settle();
  assert.equal(s.now().log.at(-1)!.text, 'Xong hẳn.');
  assert.equal(s.now().log.some(l => l.type === 'error'), false);
});

test('an account that runs out in the middle leaves the same conversation to the next one of its vendor', async () => {
  const s = await open(true);
  s.hub.patch(s.id, {autoSwitch: true});
  turns[0].says?.onmessage?.({type: 'thread', text: 'thread-1'});
  turns[0].says?.onmessage?.({type: 'activity', state: 'started', kind: 'command', item: 'c1', text: '$ npm test'});
  finish('', "You've hit your usage limit."); await settle();
  const next = s.runs()[1];
  assert.deepEqual([next.slot, next.thread], ['tk2', 'copied']);
  assert.match(String(next.text), /bị ngắt[\s\S]*Sửa lỗi đăng nhập$/);
  finish(); await settle();
});

test('an account that has just run out is not asked for a hand-over, whatever its quota still says', async () => {
  copies = () => { throw Error('Hội thoại quá lớn.'); };
  const s = await worked();
  s.hub.patch(s.id, {autoSwitch: true});
  await s.send('Sửa nốt đi');
  finish('', "You've hit your usage limit."); await settle();
  const next = s.runs()[2];
  assert.deepEqual([next.slot, next.thread, next.access === 'read'], ['tk2', undefined, false]);
  assert.match(String(next.text), /Đã sửa một nửa\.[\s\S]*Sửa nốt đi/);
  finish(); await settle();
});

/** Work whose details are more than what is on screen. */
async function worked() {
  const s = await open(true);
  turns[0].says?.onmessage?.({type: 'activity', state: 'started', kind: 'command', item: 'c1', text: '$ npm test'});
  turns[0].says?.onmessage?.({type: 'activity', state: 'ended', kind: 'command', item: 'c1', text: '', detail: '3 bài hỏng ở b.ts'});
  finish('Đã sửa một nửa.'); await settle();
  return s;
}
test('going to another vendor, the AI that knows the work writes the hand-over first', async () => {
  const s = await worked();
  await s.send('Chuyển sang Claude làm tiếp');
  const asks = s.runs()[1];
  assert.deepEqual([asks.kind, asks.slot, asks.thread, asks.access], ['codex', 'tk1', 'thread-1', 'read']);
  assert.match(String(asks.text), /bàn giao[\s\S]*Không chạy lệnh/);
  assert.match(s.now().step, /TK1 đang viết bàn giao/);
  const note = 'BÀN GIAO\n' + 'Người dùng cấm xoá dữ liệu cũ. '.repeat(200) + '\nBước kế tiếp: sửa b.ts.';
  finish(note); await settle();
  const next = s.runs()[2];
  assert.deepEqual([next.kind, next.thread], ['claude', undefined]);
  assert.ok(String(next.text).includes(note), 'all of it, not an excerpt');
  assert.match(kept, /\$ npm test[\s\S]*3 bài hỏng ở b\.ts/, 'the file keeps what was run and what came out');
  assert.equal(s.now().log.some(l => l.text.includes('BÀN GIAO')), false, 'it is a step of the work, not an answer');
  finish(); await settle();
});

test('no hand-over is asked for when it was just written, when the person is in a hurry, or when it fails', async () => {
  let s = await open(true);
  turns[0].says?.onmessage?.({type: 'activity', state: 'started', kind: 'command', item: 'c1', text: '$ npm test'});
  await s.send('Chuyển sang Claude');
  finish('Ghi chú bàn giao: còn b.ts.'); await settle();
  assert.equal(s.runs()[1].kind, 'claude');
  finish(); await settle();
  s = await worked();
  await s.send('Chuyển ngay sang Claude làm tiếp');
  assert.equal(s.runs()[1].kind, 'claude');
  finish(); await settle();
  s = await worked();
  await s.send('Chuyển sang Claude làm tiếp');
  finish('', 'Mất kết nối.'); await settle();
  assert.equal(s.runs()[2].kind, 'claude');
  assert.match(String(s.runs()[2].text), /Đã sửa một nửa\./);
  finish('Xong.'); await settle();
  assert.equal(s.now().log.some(l => l.type === 'error'), false);
});

test('Stop during the hand-over stops the work, and one that takes too long is done without', async () => {
  let s = await worked();
  await s.send('Chuyển sang Claude làm tiếp');
  await s.hub.stop(s.now()); await settle();
  assert.deepEqual([s.now().running, s.runs().length], [false, 2]);
  s = await worked();
  s.hub.handOverLimit.ms = 30;
  await s.send('Chuyển sang Claude làm tiếp');
  assert.equal(s.runs()[2].kind, 'claude');
  s.hub.handOverLimit.ms = 90_000;
  finish(); await settle();
});

test('a new conversation has nothing to do with the old one', async () => {
  const s = await open(false);
  await s.send('Chuyển sang TK2');
  s.hub.newConversation(s.id);
  await s.send('Việc mới');
  assert.deepEqual([s.runs()[1].thread, s.runs()[1].text], [undefined, 'Việc mới']);
  finish(); await settle();
});
