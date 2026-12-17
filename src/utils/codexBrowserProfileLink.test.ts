import assert from 'node:assert/strict';
import test from 'node:test';
import { readCodexBrowserProfileLink, writeCodexBrowserProfileLink } from './codexBrowserProfileLink';

function memoryStorage() {
  const values = new Map<string, string>();
  return { values, getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => { values.set(key, value); } };
}

test('Codex browser links keep the existing key format and stay isolated by account', () => {
  const storage = memoryStorage();
  storage.values.set('dnminh.chatgpt-profile-for-codex.old-account', 'existing-profile');
  assert.equal(readCodexBrowserProfileLink('old-account', storage), 'existing-profile');
  writeCodexBrowserProfileLink('new-account', 'new-profile', storage);
  assert.equal(readCodexBrowserProfileLink('old-account', storage), 'existing-profile');
  assert.equal(readCodexBrowserProfileLink('new-account', storage), 'new-profile');
  assert.equal(readCodexBrowserProfileLink('unlinked-account', storage), null);
  assert.deepEqual([...storage.values.values()], ['existing-profile', 'new-profile']);
});

test('unavailable storage does not break the account list and failed saves are explicit', () => {
  const storage = { getItem(): string | null { throw new Error('storage blocked'); },
    setItem() { throw new Error('quota exceeded'); } };
  assert.equal(readCodexBrowserProfileLink('account', storage), null);
  assert.throws(() => writeCodexBrowserProfileLink('account', 'profile', storage), /AI_BROWSER_LINK_STORAGE/);
});

test('silent storage write failure is not reported as a persistent link', () => {
  const storage = { getItem: () => 'old-profile', setItem() {} };
  assert.throws(() => writeCodexBrowserProfileLink('account', 'new-profile', storage), /AI_BROWSER_LINK_STORAGE/);
});

test('empty or malformed stored values cannot select a browser profile', () => {
  for (const value of ['', '  ', 'profile\nname', 'x'.repeat(513)]) {
    assert.equal(readCodexBrowserProfileLink('account', { getItem: () => value }), null);
  }
});
