import test from 'node:test';
import assert from 'node:assert/strict';

// The hub talks to Tauri and to the browser. Both are stand-ins here, and only
// they: every decision below is made by the app's own code.
type Window = {used: number; minutes: number; reset: number};
type Run = {slot: string; text: string};
const store = new Map<string, string>();
let runs: Run[] = [];
let quotas: Record<string, Window[]> = {};
let answer: (run: Run, n: number) => string = () => 'Xong.';
let failure: (run: Run) => string = () => '';
let callback = 0;

async function backend(_command: string, args: {req: Record<string, unknown>}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: false, agy: false, slots: Object.keys(quotas), parallel: 2};
  if (req.action === 'profile') {
    const slot = String(req.slot);
    return {logged: true, email: slot + '@example.test', quota: quotas[slot]};
  }
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'run') {
    const run = {slot: String(req.slot), text: String(req.text)};
    runs.push(run);
    const error = failure(run);
    if (error) throw new Error(error);
    return {thread: 'thread-' + runs.length, text: answer(run, runs.length)};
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

const five = (used: number): Window => ({used, minutes: 300, reset: Math.round(Date.now() / 1000) + 3600});
const week = (used: number): Window => ({used, minutes: 10080, reset: Math.round(Date.now() / 1000) + 500_000});
const layout = () => JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string; autoSwitch?: boolean}[];

/** A new session on tk1, with the two accounts in the state the test asks for. */
async function open(windows: Record<string, Window[]>) {
  quotas = windows; runs = []; answer = () => 'Xong.'; failure = () => '';
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create(['tk1'], '');
  const id = layout().at(-1)!.id;
  const send = async (text: string) => { hub.patch(id, {draft: text}); await hub.run(id); };
  return {hub, id, send, now: () => hub.session(id)!};
}
const nearlyOut = () => ({tk1: [five(98), week(10)], tk2: [five(10), week(10)]});

test('by default a message stays on the chosen account, even with 2% of the 5-hour quota left', async () => {
  const s = await open(nearlyOut());
  await s.send('Sửa lỗi đăng nhập');
  assert.deepEqual(runs.map(r => r.slot), ['tk1']);
  assert.equal(s.now().key, 'tk1');
});

test('with the switch on, the work moves once 5% of the 5-hour quota is left, and the choice is kept', async () => {
  const s = await open(nearlyOut());
  s.hub.setAutoSwitch(s.id, true);
  await s.send('Sửa lỗi đăng nhập');
  assert.deepEqual(runs.map(r => r.slot), ['tk2']);
  assert.equal(layout().find(row => row.id === s.id)?.autoSwitch, true);
});

test('a weekly quota running low does not move the work', async () => {
  const s = await open({tk1: [five(40), week(97)], tk2: [five(10), week(10)]});
  s.hub.setAutoSwitch(s.id, true);
  await s.send('Sửa lỗi đăng nhập');
  assert.deepEqual(runs.map(r => r.slot), ['tk1']);
});

test('a message that asks for it turns the switch on and says so', async () => {
  const s = await open(nearlyOut());
  await s.send('Chạy qua đêm giúp tôi, tự động đổi tk nhé. Sửa lỗi đăng nhập.');
  assert.deepEqual(runs.map(r => r.slot), ['tk2']);
  assert.equal(s.now().autoSwitch, true);
  assert.ok(s.now().log.some(l => l.type === 'note' && l.text.includes('Đã bật tự đổi tài khoản')));
});

test('a message about the feature does not turn it on', async () => {
  const s = await open(nearlyOut());
  await s.send('Sửa phần tự đổi tài khoản đang bị nhầm');
  assert.deepEqual(runs.map(r => r.slot), ['tk1']);
  assert.ok(!s.now().autoSwitch);
});

test('with the switch off, running out stops there and waits for that same account', async () => {
  const s = await open(nearlyOut());
  failure = () => "You've hit your usage limit.";
  await s.send('Sửa lỗi đăng nhập');
  assert.deepEqual(runs.map(r => r.slot), ['tk1']);
  assert.equal(s.now().quotaBack?.key, 'tk1');
});

test('with the switch off, sub-sessions use the same account even when the AI names another', async () => {
  const s = await open({tk1: [five(10), week(10)], tk2: [five(10), week(10)]});
  answer = (_run, n) => n === 1 ? '```dnminh\n{"delegate":[{"title":"Phần phụ","task":"Đọc mã","account":"tk2"}]}\n```' : 'Xong.';
  await s.send('Chia việc ra làm');
  assert.deepEqual(runs.map(r => r.slot), ['tk1', 'tk1', 'tk1']);
});

test('with the switch on, sub-sessions may use another account', async () => {
  const s = await open({tk1: [five(10), week(10)], tk2: [five(10), week(10)]});
  s.hub.setAutoSwitch(s.id, true);
  answer = (_run, n) => n === 1 ? '```dnminh\n{"delegate":[{"title":"Phần phụ","task":"Đọc mã","account":"tk2"}]}\n```' : 'Xong.';
  await s.send('Chia việc ra làm');
  assert.deepEqual(runs.map(r => r.slot), ['tk1', 'tk2', 'tk1']);
});

/** A session that has handed one piece of work to a sub-session. */
async function team() {
  const s = await open({tk1: [five(10), week(10)], tk2: [five(10), week(10)]});
  answer = (_run, n) => n === 1 ? '```dnminh\n{"delegate":[{"title":"Phần phụ","task":"Đọc mã"}]}\n```' : 'Xong.';
  await s.send('Chia việc ra làm');
  const child = layout().map(row => s.hub.session(row.id)!).find(x => x.branch?.owner === s.id)!.id;
  return {...s, child};
}

test('a sub-session and the session running it share one switch', async () => {
  const s = await team();
  s.hub.setAutoSwitch(s.child, true);
  assert.equal(s.now().autoSwitch, true);
  assert.equal(s.hub.allowsSwitch(s.hub.session(s.child)), true);
  s.hub.setAutoSwitch(s.id, false);
  assert.ok(!s.hub.session(s.child)!.autoSwitch);
  assert.equal(s.hub.allowsSwitch(s.hub.session(s.child)), false);
});

test('once the session running it is closed, a sub-session has its own switch', async () => {
  const s = await team();
  s.hub.drop(s.id);
  assert.equal(s.hub.session(s.id), undefined);
  s.hub.setAutoSwitch(s.child, true);
  assert.equal(s.hub.allowsSwitch(s.hub.session(s.child)), true);
});
