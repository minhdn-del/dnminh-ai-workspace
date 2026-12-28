import test from 'node:test';
import assert from 'node:assert/strict';
import {packDrafts, unpackDrafts} from '../src/pages/agentHub/drafts';
import {controls} from '../src/pages/agentHub/control';

type Req = Record<string, unknown>;
const store = new Map<string, string>();
let runs: Req[] = [];
let during: (n: number) => void = () => {};
let callback = 0;
async function backend(_command: string, args: {req: Req}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: false, agy: false, slots: ['tk1'], parallel: 2, claudeAccounts: []};
  if (req.action === 'profile') return {logged: true, email: 'a@example.test', quota: [{used: 1, minutes: 300, reset: 0}]};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'run') { runs.push(req); during(runs.length); return {thread: 'thread-1', text: 'Xong ' + runs.length}; }
  return null;
}
let front = true;
Object.defineProperty(globalThis, 'localStorage', {configurable: true, value: {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
}});
Object.assign(globalThis, {
  window: globalThis,
  document: {hasFocus: () => front, visibilityState: 'visible', addEventListener: () => {}},
  __TAURI_INTERNALS__: {transformCallback: () => ++callback, unregisterCallback: () => {}, invoke: backend},
  requestAnimationFrame: (fn: () => void) => setTimeout(fn, 0),
  cancelAnimationFrame: (timer: ReturnType<typeof setTimeout>) => clearTimeout(timer),
});
const layout = () => JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string; unread?: boolean}[];
/** Until nothing has been sent for a while: a fixed wait is too short on a busy machine. */
const settle = async () => {
  for (let still = 0, seen = runs.length; still < 3; seen = runs.length) {
    await new Promise(resolve => setTimeout(resolve, 25));
    still = runs.length === seen ? still + 1 : 0;
  }
};
async function open() {
  runs = []; during = () => {}; front = true;
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create(['tk1'], 'D:/app');
  const id = layout().at(-1)!.id;
  hub.zoom(id);
  const send = async (text: string) => { hub.patch(id, {draft: text}); await hub.run(id); };
  return {hub, id, send, now: () => hub.session(id)!};
}

test('what was typed and what was waiting come back after the app closes', () => {
  const rows = [{id: 'a', draft: 'Đang gõ dở', queuedMessages: [{text: 'Tin chờ'}]}, {id: 'b', draft: '  '}, {id: 'c', draft: '', queuedMessages: []}];
  const text = packDrafts(rows);
  assert.deepEqual(unpackDrafts(text), {a: {draft: 'Đang gõ dở', queue: ['Tin chờ']}});
  assert.equal(packDrafts([{id: 'b', draft: ''}]), '');
  for (const bad of ['', 'hỏng', '[]', '{"a":3}', '{"a":{"draft":7,"queue":[1]}}']) assert.deepEqual(unpackDrafts(bad), {}, bad);
});

test('a draft kept on disk never replaces what the person has typed since, and nothing is sent by itself', async () => {
  const s = await open();
  s.hub.restoreDrafts({[s.id]: {draft: 'Bản cũ', queue: ['Tin chờ']}});
  assert.deepEqual([s.now().draft, s.now().queuedMessages], ['Bản cũ', [{text: 'Tin chờ'}]]);
  s.hub.patch(s.id, {draft: 'Bản mới', queuedMessages: []});
  s.hub.restoreDrafts({[s.id]: {draft: 'Bản cũ', queue: []}});
  assert.equal(s.now().draft, 'Bản mới');
  await settle();
  assert.equal(runs.length, 0);
});

test('the goal of a session comes back after a restart, and is never written where it can be read', async () => {
  const s = await open();
  s.hub.patch(s.id, {goal: 'Đơn 500.000 đ được miễn phí'}, true);
  assert.ok(!JSON.stringify(layout()).includes('500.000'));
  const kept = unpackDrafts(packDrafts([{id: s.id, goal: s.now().goal}]));
  s.hub.patch(s.id, {goal: undefined});
  s.hub.restoreDrafts(kept);
  assert.equal(s.now().goal, 'Đơn 500.000 đ được miễn phí');
  s.hub.patch(s.id, {goal: 'Mục tiêu mới'});
  s.hub.restoreDrafts(kept);
  assert.equal(s.now().goal, 'Mục tiêu mới');
});

test('messages waiting for the turn to end go out as one, unless the person wants them one by one', async () => {
  const s = await open();
  during = n => { if (n === 1) s.hub.patch(s.id, {queuedMessages: [{text: 'Hai'}, {text: 'Ba'}]}); };
  await s.send('Một');
  await settle();
  assert.deepEqual(runs.map(r => r.text), ['Một', 'Hai\n\nBa']);
  runs = [];
  s.hub.patch(s.id, {sendEach: true});
  await s.send('Một');
  await settle();
  assert.deepEqual(runs.map(r => r.text), ['Một', 'Hai', 'Ba']);
});

test('waiting messages that came back are sent when the person says so', async () => {
  const s = await open();
  s.hub.restoreDrafts({[s.id]: {draft: '', queue: ['Hai', 'Ba']}});
  await s.hub.sendQueued(s.id);
  assert.deepEqual(runs.map(r => r.text), ['Hai\n\nBa']);
});

test('an answer nobody has seen is marked until its session is opened', async () => {
  const s = await open();
  await s.send('Một');
  assert.ok(!s.now().unread, 'the person is looking at it');
  s.hub.create(['tk1'], 'D:/app');
  const other = layout().at(-1)!.id;
  s.hub.zoom(other);
  await s.send('Hai');
  assert.equal(s.now().unread, true);
  assert.equal(layout().find(x => x.id === s.id)!.unread, true, 'it is still there after a restart');
  s.hub.zoom(s.id);
  assert.ok(!s.now().unread);
  front = false;
  await s.send('Ba');
  assert.equal(s.now().unread, true, 'the window is behind another one');
  front = true;
  s.hub.seen();
  assert.ok(!s.now().unread);
});

test('the computer stays awake while the AI works, unless the person turns that off', async () => {
  assert.equal(controls({}).awake, true);
  assert.equal(controls({awake: false}).awake, false);
  const s = await open();
  await s.send('Một');
  assert.equal(runs[0].awake, true);
});
