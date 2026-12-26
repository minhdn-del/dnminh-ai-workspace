import assert from 'node:assert/strict';
import test from 'node:test';
import { deferred, loadHookModule, settlePromises } from '../../../tests/helpers/reactHookHarness';
import * as utils from '../../utils/unifiedUsage';
import type { UsageRange } from '../../types/unifiedUsage';
import type { LocalUsageChannel, UsageSourceResult } from '../../services/unifiedUsageService';

function source(channel: LocalUsageChannel): UsageSourceResult {
  return {
    row: { channel, status: 'ready', reported: null, estimated: null, requestCount: 1, sessionCount: 1, source: 'local-codex', warningCount: 0 },
    models: [], timeline: { days: {}, hours: null }, scannedAt: 1,
  };
}

function harness() {
  const requests: Array<{ channel: LocalUsageChannel; range: string; force: boolean; task: ReturnType<typeof deferred<UsageSourceResult>> }> = [];
  const timers = new Map<number, () => void>();
  let nextTimer = 0;
  let range: UsageRange = '30d';
  const h = loadHookModule(new URL('./useUsageSources.ts', import.meta.url), {
    '../../utils/unifiedUsage': utils,
    '../../services/unifiedUsageService': {
      loadLocalUsage(channel: LocalUsageChannel, asked: string, _time: unknown, force: boolean) {
        const task = deferred<UsageSourceResult>();
        requests.push({ channel, range: asked, force, task });
        return task.promise;
      },
    },
  }, {
    setTimeout: (fn: () => void) => { const id = ++nextTimer; timers.set(id, fn); return id; },
    clearTimeout: (id: number) => timers.delete(id),
  });
  h.render(() => h.exports.useUsageSources(range));
  return { h, requests, state: () => h.flush(), show: (next: UsageRange) => { range = next; h.flush(); }, deadline: () => { for (const fn of [...timers.values()]) fn(); } };
}

test('finished sources appear while another is still being read', async () => {
  const app = harness();
  try {
    assert.equal(app.requests.length, 3);
    app.requests[0].task.resolve(source('codex'));
    app.requests[1].task.reject(new Error('unreadable'));
    await settlePromises();
    const now = app.state();
    assert.ok(now.sources.codex.result);
    assert.equal(now.sources['claude-code'].failure, 'error');
    assert.equal(now.loading, true);
    app.requests[2].task.resolve(source('antigravity'));
    await settlePromises();
    assert.equal(app.state().loading, false);
  } finally { app.h.unmount(); }
});

test('a scan of the previous range is dropped instead of shown under the new one', async () => {
  const app = harness();
  try {
    app.show('today');
    assert.equal(app.requests.length, 6);
    app.requests[0].task.resolve(source('codex'));
    await settlePromises();
    assert.equal(app.state().sources.codex, undefined);
    app.requests[3].task.resolve(source('codex'));
    await settlePromises();
    assert.ok(app.state().sources.codex.result);
  } finally { app.h.unmount(); }
});

test('stopping keeps the finished sources and ignores late ones', async () => {
  const app = harness();
  try {
    app.requests[0].task.resolve(source('codex'));
    await settlePromises();
    app.state().stop();
    assert.ok(app.state().sources.codex.result);
    assert.equal(app.state().sources.antigravity.failure, 'stopped');
    app.requests[1].task.resolve(source('claude-code'));
    await settlePromises();
    assert.equal(app.state().sources['claude-code'].failure, 'stopped');
  } finally { app.h.unmount(); }
});

test('waiting ends by itself, and only an asked reload skips the cache', () => {
  const app = harness();
  try {
    app.deadline();
    assert.equal(app.state().sources.codex.failure, 'timeout');
    app.state().reload();
    app.state();
    assert.equal(app.requests.length, 6);
    assert.equal(app.requests[3].force, true);
    app.show('7d');
    assert.equal(app.requests[6].force, false);
  } finally { app.h.unmount(); }
});
