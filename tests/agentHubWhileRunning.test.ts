import test from 'node:test';
import assert from 'node:assert/strict';
import {packDrafts} from '../src/pages/agentHub/drafts';

// What the person adds while the AI is working. Tauri and the browser are the only stand-ins.
type Req = Record<string, unknown>;
type Says = {onmessage?: (message: unknown) => void};
const store = new Map<string, string>();
let asked: Req[] = [], refuse = false;
// Each session's own turns. A late message of the session before still goes out, at any moment of the next test.
let turns: {id: unknown; says?: Says; done: () => void}[] = [];
let current = '';
const finish = (id: unknown = current) => { const at = turns.findIndex(t => t.id === id); if (at >= 0) turns.splice(at, 1)[0].done(); };
let callback = 0;
async function backend(_command: string, args: {req: Req; events?: Says}) {
  const req = args.req;
  if (req.action === 'list') return {codex: true, claude: true, agy: true, slots: ['tk1'], parallel: 2, claudeAccounts: []};
  if (req.action === 'profile') return {logged: true, email: 'a@example.test', quota: [{used: 1, minutes: 300, reset: 0}]};
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'run' || req.action === 'steer' || req.action === 'stop') asked.push(req);
  if (req.action === 'steer' && refuse) throw Error('Phiên đã kết thúc.');
  if (req.action === 'stop') finish(req.id);
  if (req.action === 'run') {
    await new Promise<void>(done => turns.push({id: req.id, says: args.events, done}));
    return {thread: 'thread-1', text: 'Xong.'};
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
  document: {hasFocus: () => true, visibilityState: 'visible', addEventListener: () => {}},
  __TAURI_INTERNALS__: {transformCallback: () => ++callback, unregisterCallback: () => {}, invoke: backend},
  requestAnimationFrame: (fn: () => void) => setTimeout(fn, 0),
  cancelAnimationFrame: (timer: ReturnType<typeof setTimeout>) => clearTimeout(timer),
});
const settle = (ms = 25) => new Promise(resolve => setTimeout(resolve, ms));
const of = (action: string) => asked.filter(r => r.action === action && r.id === current);
const clip = 'data:image/png;base64,iVBORw0KGgo=';
const withPaths = (text: string, ...paths: string[]) => text + '\n\nTệp đính kèm:\n' + paths.map(p => JSON.stringify(p)).join('\n');

/** A session whose first message is being worked on. */
async function working(key = 'tk1') {
  asked = []; refuse = false;
  const hub = await import('../src/pages/agentHub/hub');
  await hub.refresh();
  hub.create([key], 'D:/app');
  const id = (JSON.parse(store.get('dnminh.agentHub.layout.v1')!).sessions as {id: string}[]).at(-1)!.id;
  current = id;
  hub.zoom(id);
  hub.patch(id, {draft: 'Một'});
  void hub.run(id);
  await settle();
  const now = () => hub.session(id)!;
  const send = (text: string, paths: string[] = [], clips = {}) => {
    if (paths.length || Object.keys(clips).length) hub.addToDraft(now(), paths, clips);
    hub.patch(id, {draft: text});
    hub.sendChat(now());
  };
  return {hub, id, now, send};
}

test('a picture can be added while the AI works, and goes into the running turn', async () => {
  const s = await working();
  assert.equal(s.now().running, true);
  assert.equal(s.hub.canAttach(s.now()), true);
  s.send('Xem ảnh này', ['D:/a.png'], {'clipboard:1': clip});
  const text = withPaths('Xem ảnh này', 'D:/a.png');
  assert.deepEqual(of('steer').map(r => [r.text, r.images, r.pasted]), [[text, ['D:/a.png'], [clip]]]);
  assert.deepEqual([s.now().draft, s.now().files, s.now().steering?.length], ['', [], 1]);
  turns.find(t => t.id === current)?.says?.onmessage?.({type: 'steered', text});
  await settle();
  const row = s.now().log.at(-1)!;
  assert.equal(row.text, 'Xem ảnh này\na.png · Ảnh đã dán');
  assert.equal(s.now().lastFiles?.prompt, row, 'the pictures are drawn with the message');
  assert.ok(!s.now().steering?.length);
  finish();
  await settle();
  assert.equal(of('run').length, 1);
});

test('files alone are a message of their own, also while the AI works', async () => {
  const s = await working();
  s.send('', ['D:/a.png']);
  assert.equal(of('steer').length, 1);
  assert.match(String(of('steer')[0].text), /^Hãy xem .+D:\/a\.png/s);
  finish();
});

test('a turn that no longer takes messages leaves the picture for the next one', async () => {
  const s = await working();
  refuse = true;
  s.send('Xem ảnh này', ['D:/a.png'], {'clipboard:1': clip});
  await settle();
  assert.deepEqual(s.now().queuedMessages?.map(m => [m.text, m.files]), [['Xem ảnh này', ['D:/a.png', 'clipboard:1']]]);
  finish();
  await settle();
  const next = of('run')[1];
  assert.deepEqual([next.text, next.images, next.pasted], [withPaths('Xem ảnh này', 'D:/a.png'), ['D:/a.png'], [clip]]);
  assert.equal(s.now().log.at(-1)!.text, 'Xem ảnh này\na.png · Ảnh đã dán');
  finish();
});

test('messages waiting for the end go out together with their files, as many as one message holds', async () => {
  const s = await working();
  s.hub.patch(s.id, {sendMode: 'wait'});
  s.send('Hai', ['D:/1.png', 'D:/2.png', 'D:/3.png', 'D:/4.png']);
  s.send('Ba', ['D:/5.pdf']);
  s.send('Bốn', ['D:/6.png', 'D:/7.png']);
  assert.equal(s.now().queuedMessages?.length, 3);
  finish();
  await settle();
  assert.deepEqual([of('run')[1].text, of('run')[1].images],
    [withPaths('Hai\n\nBa', 'D:/1.png', 'D:/2.png', 'D:/3.png', 'D:/4.png', 'D:/5.pdf'), ['D:/1.png', 'D:/2.png', 'D:/3.png', 'D:/4.png']]);
  assert.deepEqual(s.now().queuedMessages?.map(m => m.text), ['Bốn']);
  finish();
  await settle();
  assert.equal(of('run')[2].text, withPaths('Bốn', 'D:/6.png', 'D:/7.png'));
  finish();
});

test('stopping gives the waiting words back with their files, and never sends them', async () => {
  const s = await working();
  s.hub.patch(s.id, {sendMode: 'wait'});
  s.send('Hai', ['D:/1.png'], {'clipboard:1': clip});
  s.send('Ba');
  await s.hub.stop(s.now());
  await settle();
  assert.equal(of('run').length, 1);
  assert.deepEqual([s.now().draft, s.now().files, s.now().pasted], ['Hai\n\nBa', ['D:/1.png', 'clipboard:1'], {'clipboard:1': clip}]);
  assert.deepEqual(s.now().queuedMessages, []);
});

test('a waiting message goes back to the box with its files, unless they do not fit', async () => {
  const s = await working();
  s.hub.patch(s.id, {sendMode: 'wait'});
  s.send('Hai', ['D:/1.png', 'D:/2.png']);
  s.hub.addToDraft(s.now(), ['D:/3.png', 'D:/4.png', 'D:/5.png', 'D:/6.png', 'D:/7.png']);
  s.hub.takeBack(s.id, 0);
  assert.equal(s.now().queuedMessages?.length, 1, 'seven files do not fit, so nothing is lost');
  s.hub.patch(s.id, {files: ['D:/3.png'], draft: 'Đang gõ'});
  s.hub.takeBack(s.id, 0);
  assert.deepEqual([s.now().draft, s.now().files, s.now().queuedMessages], ['Hai\n\nĐang gõ', ['D:/1.png', 'D:/2.png', 'D:/3.png'], []]);
  finish();
});

test('after a restart a waiting message still names its files', () => {
  assert.deepEqual(JSON.parse(packDrafts([{id: 'a', queuedMessages: [{text: 'Xem', files: ['D:/a.png', 'clipboard:1']}]}])).a.queue, [withPaths('Xem', 'D:/a.png')]);
});

test('the model can be changed while the AI works and counts from the next message', async () => {
  const s = await working();
  s.hub.patch(s.id, {model: 'gpt-y', effort: 'low'}, true);
  assert.notEqual(of('run')[0].model, 'gpt-y');
  finish();
  await settle();
  s.hub.patch(s.id, {draft: 'Hai'});
  void s.hub.run(s.id);
  await settle();
  assert.deepEqual([of('run')[1].model, of('run')[1].effort], ['gpt-y', 'low']);
  finish();
});

test('Antigravity still takes no files, and is told which model to use', async () => {
  const s = await working('agy');
  assert.equal(s.hub.canAttach(s.now()), false);
  finish();
  await settle();
  s.hub.patch(s.id, {draft: 'Hai', model: 'gemini-4-neon', effort: 'high'});
  void s.hub.run(s.id);
  await settle();
  assert.deepEqual([of('run')[1].model, of('run')[1].effort], ['gemini-4-neon', 'high']);
  finish();
});
