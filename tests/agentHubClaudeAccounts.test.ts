import test from 'node:test';
import assert from 'node:assert/strict';
import type { Identity } from '../src/pages/agentHub/hub';

// The hub talks to Tauri and to the browser. Both are stand-ins here, and only
// they: which account a session runs on is decided by the app's own code.
type Row = {id: string; email: string; plan?: string | null; current: boolean};
const store = new Map<string, string>();
/** The accounts on the app's Claude account page, in the order the backend lists them. */
let rows: Row[] = [];
/** Which logins are signed in. The empty key is the login already on this computer. */
let logged: Record<string, boolean> = {};
let runs: string[] = [];
let callback = 0;

async function backend(_command: string, args: {req: Record<string, unknown>}) {
  const req = args.req;
  if (req.action === 'list') return {codex: false, claude: true, agy: false, slots: [], parallel: 2, claudeAccounts: rows};
  if (req.action === 'profile') {
    const slot = String(req.slot);
    const row = rows.find(r => r.id === slot);
    return row ? {logged: !!logged[slot], email: row.email, plan: row.plan} : {logged: !!logged[slot]};
  }
  if (req.action === 'capacity') return 2;
  if (req.action === 'chatFolder') return 'D:/chat';
  if (req.action === 'run') {
    runs.push(String(req.slot));
    return {thread: '', text: 'Xong.'};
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

// A layout saved before Claude Code could use the app's accounts: its session
// names the only login there was, the one on this computer.
const old = '11111111-1111-4111-8111-111111111111';
const layoutKey = 'dnminh.agentHub.layout.v1';
store.set(layoutKey, JSON.stringify({folder: '', sessions: [{id: old, key: 'claude', title: 'Phiên cũ', folder: ''}]}));
const load = () => import('../src/pages/agentHub/hub');
const saved = [
  {id: 'claude_aaa', email: 'current@example.test', plan: 'Max', current: true},
  {id: 'claude_bbb', email: 'second@example.test', plan: null, current: false},
];

test('Claude Code offers the accounts of the app\'s account page, then the login already on this computer', async () => {
  const {claudeIdentities, keyOf} = await load();
  const found = claudeIdentities(saved, true);
  assert.deepEqual(found.map(keyOf), ['claude_aaa', 'claude_bbb', 'claude']);
  assert.deepEqual(found.map(a => a.kind), ['claude', 'claude', 'claude']);
  assert.deepEqual([found[0].email, found[0].plan, found[0].current], ['current@example.test', 'Max', true]);
  assert.deepEqual([found[1].plan, found[1].current, found[2].slot, found[2].email], [undefined, false, '', undefined]);
  // Only the id tells such an account from a Codex profile, so a row without one is left out.
  assert.deepEqual(claudeIdentities([{id: 'tk9', email: 'x@example.test', current: false}], true).map(keyOf), ['claude']);
  assert.deepEqual(claudeIdentities([], false), [{kind: 'claude', slot: '', installed: false}]);
});

test('a session key tells which CLI runs it, whichever account it names', async () => {
  const {kindOfKey} = await load();
  assert.deepEqual(['claude', 'claude_0123abcd', 'agy', 'tk1', 'desktop'].map(kindOfKey), ['claude', 'claude', 'agy', 'codex', 'codex']);
});

test('the default login is the app\'s current account, then its next one, then the computer\'s own', async () => {
  const {claudeDefault, claudeIdentities} = await load();
  const ready = (a: Identity): Identity => ({...a, logged: true});
  const [current, second, own] = claudeIdentities(saved, true);
  const codex: Identity = {kind: 'codex', slot: 'tk1', installed: true, logged: true};
  assert.equal(claudeDefault([codex, ready(current), ready(second), ready(own)])?.slot, 'claude_aaa');
  // An account that needs a new login, or is still being read, is passed over.
  assert.equal(claudeDefault([codex, current, ready(second), ready(own)])?.slot, 'claude_bbb');
  assert.equal(claudeDefault([codex, {...ready(current), error: 'Lỗi'}, {...ready(second), pending: true}, ready(own)])?.slot, '');
  assert.equal(claudeDefault([codex, current, second, own]), undefined);
  assert.equal(claudeDefault([codex]), undefined);
});

test('the computer\'s own login is listed only while signed in, or as the place to add an account', async () => {
  const {available, claudeIdentities, keyOf, listed} = await load();
  const [current, second, own] = claudeIdentities(saved, true);
  const codex: Identity = {kind: 'codex', slot: 'tk1', installed: true};
  const keys = (list: Identity[]) => listed(list).map(keyOf);
  assert.deepEqual(keys([codex, current, second, own]), ['tk1', 'claude_aaa', 'claude_bbb']);
  assert.deepEqual(keys([codex, current, second, {...own, logged: true}]), ['tk1', 'claude_aaa', 'claude_bbb', 'claude']);
  // No account on the app's page and none on the computer: the row stays, to carry the button that adds one.
  assert.deepEqual(keys([codex, own]), ['tk1', 'claude']);
  assert.equal(available(own), false);
});

test('an account is named by what a person recognises, never by a stored id', async () => {
  const {claudeIdentities, labelOf, slotLabel} = await load();
  const [current, , own] = claudeIdentities(saved, true);
  assert.equal(labelOf('tk1'), 'TK1');
  assert.equal(labelOf('claude'), 'CLAUDE');
  // Before the accounts have been listed there is no email to show yet.
  assert.equal(labelOf('claude_0123abcd'), 'Claude Code');
  assert.equal(slotLabel({kind: 'codex', slot: 'tk1', installed: true}), 'TK1');
  assert.equal(slotLabel(current), '');
  assert.equal(slotLabel(own), '');
  assert.equal(slotLabel({...own, logged: true}), 'trên máy');
});

test('a Claude session runs on the account signed in on the app\'s account page', async () => {
  const hub = await load();
  rows = saved;
  logged = {claude_aaa: true, claude_bbb: true};
  await hub.refresh();
  // The computer itself is not signed in, so the old session moves to the app's current account.
  assert.equal(hub.session(old)!.key, 'claude_aaa');
  assert.equal(hub.labelOf('claude_aaa'), 'current@example.test');
  hub.patch(old, {draft: 'Chào'});
  await hub.run(old);
  assert.deepEqual(runs, ['claude_aaa']);

  // A session the user put on another account of the app stays there. So does one
  // put on the computer's own login, for as long as that login is signed in.
  hub.patch(old, {key: 'claude_bbb'}, true);
  logged[''] = true;
  await hub.refresh();
  hub.create(['claude'], '');
  const own = (JSON.parse(store.get(layoutKey)!).sessions as {id: string}[]).at(-1)!.id;
  await hub.refresh();
  assert.equal(hub.session(old)!.key, 'claude_bbb');
  assert.equal(hub.session(own)!.key, 'claude');
  runs = [];
  hub.patch(own, {draft: 'Chào'});
  await hub.run(own);
  assert.deepEqual(runs, ['']);

  // The computer signs out: only the session that relied on it moves to the default.
  logged[''] = false;
  await hub.refresh();
  assert.equal(hub.session(own)!.key, 'claude_aaa');
  assert.equal(hub.session(old)!.key, 'claude_bbb');
});
