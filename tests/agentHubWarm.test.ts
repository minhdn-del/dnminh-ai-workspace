import test from 'node:test';
import assert from 'node:assert/strict';

// The CLI stays open between messages. These tests read what the hub asks the
// backend for; Tauri and the browser are the only stand-ins.
type Req = Record<string, unknown>;
const store = new Map<string, string>();
let asked: Req[] = [];
let answer: (n: number) => string = () => 'Xong.';
let callback = 0;
async function backend(_command: string, args: {req: Req}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: true, agy: false, slots: ['tk1'], parallel: 2, claudeAccounts: []};
  if (req.action === 'profile') return {logged: true, email: 'a@example.test', quota: [{used: 1, minutes: 300, reset: 0}]};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (['run', 'warm', 'cool'].includes(String(req.action))) asked.push(req);
  if (req.action === 'run') return {thread: 'thread-1', text: answer(asked.filter(r => r.action === 'run').length)};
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
const settle = () => new Promise(resolve => setTimeout(resolve, 5));
const of = (action: string) => asked.filter(r => r.action === action);
async function open(key = 'tk1') {
  asked = []; answer = () => 'Xong.';
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create([key], 'D:/app');
  const id = layout().at(-1)!.id;
  const send = async (text: string) => { hub.patch(id, {draft: text}); await hub.run(id); };
  return {hub, id, send, now: () => hub.session(id)!};
}

test('typing opens the CLI ahead of the message, with exactly what the message will use', async () => {
  const s = await open();
  s.hub.patch(s.id, {draft: 'S', model: 'gpt-x', effort: 'low'});
  s.hub.warm(s.id); s.hub.warm(s.id);
  await settle();
  assert.equal(of('warm').length, 1, 'one key press after another asks only once');
  await s.send('Sửa lỗi');
  const [ahead] = of('warm'), [run] = of('run');
  for (const key of ['id', 'kind', 'slot', 'folder', 'access', 'network', 'auto', 'thread', 'model', 'effort'])
    assert.deepEqual(ahead[key], run[key], key);
  assert.equal(ahead.text, undefined, 'nothing the person typed is sent before they send it');
});

test('Claude Code is opened with what the Workspace tells it, word for word', async () => {
  const s = await open('claude');
  s.hub.warm(s.id);
  await settle();
  await s.send('Sửa lỗi');
  const [ahead] = of('warm'), [run] = of('run');
  assert.match(String(ahead.context), /DNMINH Workspace/);
  for (const key of ['kind', 'slot', 'context', 'speed', 'allowed']) assert.deepEqual(ahead[key], run[key], key);
});

test('another right or folder is opened again, and nothing is opened while the AI works', async () => {
  const s = await open();
  s.hub.warm(s.id);
  s.hub.patch(s.id, {access: 'full'});
  s.hub.warm(s.id);
  await settle();
  assert.equal(of('warm').length, 2);
  s.hub.patch(s.id, {running: true, folder: 'D:/other'});
  s.hub.warm(s.id);
  await settle();
  assert.equal(of('warm').length, 2);
  s.hub.patch(s.id, {running: false});
});

test('the CLI stays open for the person\'s own session and closes for work handed out', async () => {
  const s = await open();
  answer = n => n === 1 ? '```dnminh\n{"delegate":[{"title":"Phần phụ","task":"Đọc mã"}]}\n```' : 'Xong.';
  await s.send('Chia việc ra làm');
  const runs = of('run');
  assert.deepEqual(runs.map(r => [r.id === s.id, r.keep]), [[true, true], [false, false], [true, true]]);
});

test('starting over or closing the session closes what was left open', async () => {
  const s = await open();
  await s.send('Chào');
  s.hub.newConversation(s.id);
  assert.deepEqual(of('cool').map(r => r.id), [s.id]);
  s.hub.drop(s.id);
  assert.equal(of('cool').length, 2);
});
