import assert from 'node:assert/strict';
import test from 'node:test';
import { createAiBrowserStore } from './createAiBrowserStore';
import type { AiBrowserOpenResult, AiBrowserProfile, AiBrowserService } from '../types/aiBrowser';

function profile(overrides: Partial<AiBrowserProfile> = {}): AiBrowserProfile {
  return { id: 'p-1', name: 'Công việc', browser: 'chrome', color: '#1f5a43', created_at: 100, last_opened_at: null, archived: false, bookmarks: [], ...overrides };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

function service(overrides: Partial<AiBrowserService> = {}): AiBrowserService {
  return {
    listProfiles: async () => [profile()],
    detectBrowsers: async () => [{ kind: 'chrome', name: 'Google Chrome', path: 'chrome.exe' }],
    createProfile: async (input) => profile(input),
    updateProfile: async (_id, update) => profile(update),
    openProfile: async (id) => ({ action: 'opened', profile_id: id }),
    saveBookmark: async (_id, title, url) => profile({ bookmarks: [{ id: 'b-1', title, url }] }),
    removeBookmark: async () => profile(),
    ...overrides,
  };
}

test('loading profiles and detecting browsers never opens a browser', async () => {
  let opened = 0;
  const store = createAiBrowserStore(service({ openProfile: async (id) => { opened++; return { action: 'opened', profile_id: id }; } }));
  await Promise.all([store.getState().refreshProfiles(), store.getState().detectBrowsers()]);
  assert.equal(opened, 0);
  assert.equal(store.getState().profiles.length, 1);
  assert.equal(store.getState().loaded, true);
});

test('double-clicking Open shares one launch and conflicting links cannot race it', async () => {
  const pending = deferred<AiBrowserOpenResult>();
  let calls = 0;
  const store = createAiBrowserStore(service({ openProfile: () => { calls++; return pending.promise; } }));
  await store.getState().refreshProfiles();
  const first = store.getState().openProfile('p-1');
  const second = store.getState().openProfile('p-1');
  assert.equal(first, second);
  await assert.rejects(store.getState().openProfile('p-1', 'https://chatgpt.com/c/other'), /PROFILE_BUSY/);
  await Promise.resolve();
  assert.equal(calls, 1);
  assert.deepEqual(store.getState().busyIds, ['p-1']);
  pending.resolve({ action: 'focused', profile_id: 'p-1' });
  await first;
  assert.deepEqual(store.getState().busyIds, []);
  assert.ok(store.getState().profiles[0].last_opened_at);
});

test('a failed launch releases its lock so retry can succeed', async () => {
  let calls = 0;
  const store = createAiBrowserStore(service({ openProfile: async (id) => {
    if (++calls === 1) throw new Error('AI_BROWSER_LAUNCH_FAILED');
    return { action: 'opened', profile_id: id };
  } }));
  await assert.rejects(store.getState().openProfile('p-1'), /LAUNCH_FAILED/);
  assert.deepEqual(store.getState().busyIds, []);
  assert.equal((await store.getState().openProfile('p-1')).action, 'opened');
  assert.equal(calls, 2);
});

test('a stale profile reload cannot overwrite a newer saved bookmark', async () => {
  const pending = deferred<AiBrowserProfile[]>();
  let reads = 0;
  const store = createAiBrowserStore(service({ listProfiles: () => ++reads === 1 ? Promise.resolve([profile()]) : pending.promise }));
  await store.getState().refreshProfiles();
  const refresh = store.getState().refreshProfiles();
  await store.getState().saveBookmark('p-1', 'Project', 'https://chatgpt.com/g/project');
  pending.resolve([profile()]);
  await refresh;
  assert.equal(store.getState().profiles[0].bookmarks[0].title, 'Project');
});

test('invalid links never reach the backend and a validation failure leaves the profile usable', async () => {
  let saves = 0;
  const store = createAiBrowserStore(service({ saveBookmark: async () => { saves++; return profile(); } }));
  await assert.rejects(store.getState().saveBookmark('p-1', 'Example', 'https://example.com/'), /INVALID_URL/);
  assert.equal(saves, 0);
  assert.deepEqual(store.getState().busyIds, []);
  await store.getState().saveBookmark('p-1', 'Chat', 'https://chatgpt.com/');
  assert.equal(saves, 1);
});

test('archiving and restoring preserve profile bookmarks and do not open a browser', async () => {
  const saved = profile({ bookmarks: [{ id: 'b-1', title: 'Keep me', url: 'https://chatgpt.com/c/1' }] });
  let opened = 0;
  const store = createAiBrowserStore(service({ listProfiles: async () => [saved], updateProfile: async (_id, update) => ({ ...saved, ...update }),
    openProfile: async (id) => { opened++; return { action: 'opened', profile_id: id }; } }));
  await store.getState().refreshProfiles();
  await store.getState().updateProfile(saved.id, { name: saved.name, color: saved.color, archived: true });
  assert.equal(store.getState().profiles[0].archived, true);
  assert.equal(store.getState().profiles[0].bookmarks[0].title, 'Keep me');
  await store.getState().updateProfile(saved.id, { name: saved.name, color: saved.color, archived: false });
  assert.equal(store.getState().profiles[0].archived, false);
  assert.equal(opened, 0);
});

test('browser detection failure preserves profiles and can be retried', async () => {
  let detections = 0;
  const store = createAiBrowserStore(service({ detectBrowsers: async () => {
    if (++detections === 1) throw new Error('AI_BROWSER_UNSUPPORTED');
    return [{ kind: 'edge', name: 'Microsoft Edge', path: 'edge.exe' }];
  } }));
  await Promise.all([store.getState().refreshProfiles(), store.getState().detectBrowsers()]);
  assert.equal(store.getState().profiles.length, 1);
  assert.ok(store.getState().detectionError);
  await store.getState().detectBrowsers();
  assert.equal(store.getState().detectionError, null);
  assert.equal(store.getState().browsers[0].kind, 'edge');
});
