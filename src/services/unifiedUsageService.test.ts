import assert from 'node:assert/strict';
import test from 'node:test';
import { deferred, loadHookModule, settlePromises } from '../../tests/helpers/reactHookHarness';
import * as utils from '../utils/unifiedUsage';

function harness() {
  const calls: Array<{ command: string; args: any; task: ReturnType<typeof deferred<any>> }> = [];
  const storage = new Map<string, string>();
  let writesFail = false;
  let dialogPath: string | null = '/chosen/token.json';
  const t = loadHookModule(new URL('./unifiedUsageService.ts', import.meta.url), {
    '@tauri-apps/api/core': { invoke(command: string, args: any) { const task = deferred<any>(); calls.push({ command, args, task }); return task.promise; } },
    '@tauri-apps/plugin-dialog': { save: async () => dialogPath },
    './codexInstanceService': { syncSessionUsage: async () => ({ report: { totals: { inputTokens: 100, cachedInputTokens: 80, outputTokens: 20, totalTokens: 120, requestCount: 1 }, eventCount: 1, lastErrorCount: 0, deferredFiles: 0 }, errors: [] }) },
    './antigravityTokenUsageService': { syncAntigravityTokenUsage: async () => { throw new Error('fixture failure'); } },
    '../utils/unifiedUsage': utils,
  }, { window: { localStorage: {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => { if (writesFail) throw new Error('Quota exceeded'); storage.set(key, value); },
  } } });
  return { api: t.exports, calls, storage, failWrites: () => { writesFail = true; }, cancelSave: () => { dialogPath = null; } };
}
const report = () => ({ totals: { inputTokens: 90, outputTokens: 10, cachedInputTokens: 60, cacheWriteTokens: 20, totalTokens: 100 }, requestCount: 1, sessionCount: 1, recordsFound: 1, rootsFound: 1, filesScanned: 1, partial: false, warningCount: 0, sessions: [], scannedAt: 1 });

test('concurrent identical Claude reads share one scan and cache a short-lived result', async () => {
  const h = harness();
  const time = { fromTimestamp: 1, toTimestamp: 100 };
  const first = h.api.loadLocalUsage('claude-code', '30d', time);
  const same = h.api.loadLocalUsage('claude-code', '30d', time);
  await settlePromises();
  assert.equal(h.calls.length, 1);
  assert.equal(h.calls[0].command, 'claude_query_session_usage');
  assert.equal(h.calls[0].args.query.toTimestamp, 100);
  h.calls[0].task.resolve(report());
  const [one, two] = await Promise.all([first, same]);
  assert.equal(one, two);
  const cached = await h.api.loadLocalUsage('claude-code', '30d', { ...time, toTimestamp: 101 });
  assert.equal(cached, one);
  assert.equal(h.calls.length, 1);
  const fresh = h.api.loadLocalUsage('claude-code', '30d', { ...time, toTimestamp: 101 }, true);
  await settlePromises();
  assert.equal(h.calls.length, 2);
  assert.equal(h.calls[1].args.query.toTimestamp, 101);
  h.calls[1].task.resolve(report());
  await fresh;
});

test('new Claude ranges queue behind an active scan instead of colliding with the native lock', async () => {
  const h = harness();
  const first = h.api.loadLocalUsage('claude-code', '30d', { fromTimestamp: 1, toTimestamp: 100 });
  const second = h.api.loadLocalUsage('claude-code', 'today', { fromTimestamp: 90, toTimestamp: 100 });
  await settlePromises();
  assert.equal(h.calls.length, 1);
  h.calls[0].task.resolve(report());
  await first; await settlePromises();
  assert.equal(h.calls.length, 2);
  assert.equal(h.calls[1].args.query.fromTimestamp, 90);
  h.calls[1].task.resolve({ ...report(), requestCount: 0, totals: { inputTokens: 0, outputTokens: 0, cachedInputTokens: 0, cacheWriteTokens: 0, totalTokens: 0 } });
  assert.equal((await second).row.reported.totalTokens, 0);
});

test('a source failure is not cached and does not block another source', async () => {
  const h = harness();
  const time = { fromTimestamp: null, toTimestamp: 100 };
  await assert.rejects(h.api.loadLocalUsage('antigravity', 'all', time));
  assert.equal((await h.api.loadLocalUsage('codex', 'all', time)).row.reported.totalTokens, 120);
  const first = h.api.loadLocalUsage('claude-code', 'all', time);
  await settlePromises();
  h.calls[0].task.reject(new Error('Unreadable file'));
  await assert.rejects(first);
  const retry = h.api.loadLocalUsage('claude-code', 'all', time);
  await settlePromises();
  assert.equal(h.calls.length, 2);
  h.calls[1].task.resolve(report());
  await retry;
});

test('storage validates untrusted JSON, drops credentials, and exposes write failures', () => {
  const h = harness();
  const key = h.api.BROWSER_USAGE_STORAGE_KEY;
  for (const value of ['null', '[]', '{']) {
    h.storage.set(key, value);
    assert.throws(() => h.api.readBrowserUsage());
  }
  h.storage.clear();
  h.api.writeBrowserUsage([{ id: 'r', channel: 'chatgpt-web', sessionId: 's', timestamp: '2026-12-14T00:00:00Z', inputTokens: 1, outputTokens: 1, cachedInputTokens: 0, confidence: 'estimated', provenance: 'fixture', authToken: 'secret', text: 'private' }]);
  assert.doesNotMatch(h.storage.get(key)!, /secret|private|authToken/);
  h.failWrites();
  assert.throws(() => h.api.writeBrowserUsage([]), /Không lưu được/);
  assert.equal(h.api.readBrowserUsage().length, 1);
});

test('cancelling export does not write and a saved export waits for native completion', async () => {
  const h = harness();
  const saved = h.api.saveUsageText('usage.json', '{"version":1,"records":[]}');
  await settlePromises();
  assert.equal(h.calls.length, 1);
  assert.equal(h.calls[0].command, 'save_text_file');
  assert.equal(h.calls[0].args.path, '/chosen/token.json');
  h.calls[0].task.resolve(undefined);
  assert.equal(await saved, true);
  h.cancelSave();
  assert.equal(await h.api.saveUsageText('usage.json', '{}'), false);
  assert.equal(h.calls.length, 1);
});
