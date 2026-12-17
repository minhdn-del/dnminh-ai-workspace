import assert from 'node:assert/strict';
import test from 'node:test';
import {
  normalizeCodexUsage, normalizeAntigravityUsage, normalizeClaudeUsage,
  parseBrowserUsageImport, mergeBrowserUsage, summarizeBrowserUsage,
  summarizeUsageChannels, usageRange,
} from './unifiedUsage';

test('Codex cache is a subset of input, never added a second time', () => {
  const row = normalizeCodexUsage({ totals: { inputTokens: 100, cachedInputTokens: 80, outputTokens: 20, totalTokens: 120, requestCount: 2 }, filesTracked: 1, eventCount: 2, lastSyncedAt: 1, lastErrorCount: 0, deferredFiles: 0 } as any);
  assert.equal(row.reported?.totalTokens, 120);
  assert.equal(row.reported?.cachedInputTokens, 80);
  assert.equal(row.estimated, null);
});

test('Antigravity disjoint cache and thinking counters become subsets exactly once', () => {
  const row = normalizeAntigravityUsage({ summary: {
    scan: { dataDirExists: true, warnings: [] }, kpi: {
      exact: { inputTokens: 10, cacheReadTokens: 60, cacheWriteTokens: 20, outputTokens: 5, thinkingTokens: 5, totalTokens: 100 },
      estimated: { inputTokens: 7, outputTokens: 3, totalTokens: 10, estimatedTurnCount: 1 },
      exactTurns: 2, estimatedTurns: 1, totalConversations: 1,
    },
  } } as any);
  assert.equal(row.reported?.inputTokens, 90);
  assert.equal(row.reported?.outputTokens, 10);
  assert.equal(row.reported?.totalTokens, 100);
  assert.equal(row.estimated?.totalTokens, 10);
});

test('missing scan and missing browser data are unknown, not zero', () => {
  const codex = normalizeCodexUsage({ totals: { inputTokens: 0, cachedInputTokens: 0, outputTokens: 0, totalTokens: 0, requestCount: 0 }, filesTracked: 0, eventCount: 0, lastSyncedAt: null, lastErrorCount: 0, deferredFiles: 0 } as any);
  assert.equal(codex.reported, null);
  const browser = summarizeBrowserUsage([], 'chatgpt-web', { fromTimestamp: null, toTimestamp: 100 });
  assert.equal(browser.reported, null);
  assert.equal(browser.status, 'unavailable');
  assert.equal(summarizeUsageChannels([codex, browser]).reportedTokens, null);
});

const imported = (overrides: Record<string, unknown> = {}) => ({
  id: 'req-1', channel: 'chatgpt-web', sessionId: 'chat-1', timestamp: '2026-12-14T00:00:00Z',
  inputTokens: 100, outputTokens: 20, cachedInputTokens: 80, confidence: 'reported',
  provenance: 'Báo cáo người dùng', ...overrides,
});
const parse = (records: unknown[]) => parseBrowserUsageImport(JSON.stringify({ version: 1, records }));

test('browser reimports replace the same request identity, while providers stay separate', () => {
  const old = parse([imported()]);
  const latest = parse([imported({ outputTokens: 30 }), imported({ channel: 'claude-web', outputTokens: 5 })]);
  const records = mergeBrowserUsage(old, latest);
  assert.equal(records.length, 2);
  const row = summarizeBrowserUsage(records, 'chatgpt-web', usageRange('all', new Date('2026-12-15')));
  assert.equal(row.reported?.totalTokens, 130);
  assert.equal(row.requestCount, 1);
});

test('browser import rejects unsupported native channels and malformed usage', () => {
  for (const invalid of [{ channel: 'codex' }, { inputTokens: -1 }, { inputTokens: 1.5 }, { inputTokens: Number.MAX_SAFE_INTEGER + 1 }, { cachedInputTokens: 101 }, { timestamp: 'tomorrow' }, { confidence: 'verified' }, { provenance: '' }]) {
    assert.throws(() => parse([imported(invalid)]));
  }
  assert.throws(() => parseBrowserUsageImport('{"version":99,"records":[]}'));
});

test('browser import drops extra fields instead of persisting chat or authentication data', () => {
  const [row] = parse([imported({ access_token: 'secret', content: 'private conversation', cookie: 'secret' })]);
  assert.equal('access_token' in row, false);
  assert.equal('content' in row, false);
  assert.equal('cookie' in row, false);
});

test('reported and estimated imports stay separate and inclusive date bounds apply', () => {
  const at = Date.parse('2026-12-14T00:00:00Z') / 1000;
  const rows = parse([imported(), imported({ id: 'req-2', confidence: 'estimated', inputTokens: 10, cachedInputTokens: 0, outputTokens: 5 }), imported({ id: 'old', timestamp: '2026-12-13T00:00:00Z' })]);
  const row = summarizeBrowserUsage(rows, 'chatgpt-web', { fromTimestamp: at, toTimestamp: at });
  assert.equal(row.reported?.totalTokens, 120);
  assert.equal(row.estimated?.totalTokens, 15);
  const total = summarizeUsageChannels([row]);
  assert.equal(total.reportedTokens, 120);
  assert.equal(total.estimatedTokens, 15);
  assert.equal(total.complete, true);
});

test('Claude cache read and creation are already included by the scanner and not repeated', () => {
  const row = normalizeClaudeUsage({ totals: { inputTokens: 90, outputTokens: 10, cachedInputTokens: 60, cacheWriteTokens: 20, totalTokens: 100 }, requestCount: 1, sessionCount: 1, filesScanned: 1, rootsFound: 1, partial: false, warningCount: 0, sessions: [], scannedAt: 1 });
  assert.equal(row.reported?.totalTokens, 100);
  assert.equal(row.reported?.inputTokens, 90);
});

test('partial channels mark the combined total incomplete without losing available usage', () => {
  const row = normalizeClaudeUsage({ totals: { inputTokens: 90, outputTokens: 10, cachedInputTokens: 0, cacheWriteTokens: 0, totalTokens: 100 }, requestCount: 1, sessionCount: 1, filesScanned: 1, rootsFound: 1, partial: true, warningCount: 1, sessions: [], scannedAt: 1 });
  const total = summarizeUsageChannels([row]);
  assert.equal(total.reportedTokens, 100);
  assert.equal(total.complete, false);
});

test('unknown partial source cannot be represented as a successful zero total', () => {
  const row = normalizeClaudeUsage({ totals: { inputTokens: 0, outputTokens: 0, cachedInputTokens: 0, cacheWriteTokens: 0, totalTokens: 0 }, requestCount: 0, sessionCount: 0, filesScanned: 0, rootsFound: 0, partial: true, warningCount: 1, sessions: [], scannedAt: 1 });
  assert.equal(row.reported, null);
  assert.equal(row.status, 'partial');
});

test('DOM snapshots are separate measurements and never become request usage', () => {
  const content = imported({ id: 'loaded-content-v1', inputTokens: 50, outputTokens: 25, cachedInputTokens: 0,
    confidence: 'estimated', measurement: 'loaded-content', evidence: 'local-dom', method: 'chars-div-4-v1', unit: 'tokens' });
  const rows = parse([content, imported()]);
  const summary = summarizeBrowserUsage(rows, 'chatgpt-web', usageRange('all', new Date('2026-12-15')));
  assert.equal(summary.reported?.totalTokens, 120);
  assert.equal(summary.estimated, null);
  assert.equal(summary.loadedContent?.totalTokens, 75);
  assert.equal(summary.requestCount, 1);
  const total = summarizeUsageChannels([summary]);
  assert.equal(total.reportedTokens, 120);
  assert.equal(total.loadedContentTokens, 75);
  assert.equal(total.estimatedTokens, null);
});

test('repeated DOM snapshots keep the newest per session even when import order or ids change', () => {
  const base = imported({ inputTokens: 50, outputTokens: 25, cachedInputTokens: 0,
    confidence: 'estimated', measurement: 'loaded-content', evidence: 'local-dom', method: 'chars-div-4-v1' });
  const latest = parse([{ ...base, id: 'new-id', timestamp: '2026-12-14T01:00:00Z', outputTokens: 30 }]);
  const earlier = parse([{ ...base, id: 'old-id' }]);
  for (const rows of [mergeBrowserUsage(earlier, latest), mergeBrowserUsage(latest, earlier)]) {
    assert.equal(rows.length, 1);
    assert.equal(rows[0].outputTokens, 30);
  }
});

test('DOM evidence cannot claim measured requests, cache, or provider totals', () => {
  const base = imported({ cachedInputTokens: 0, confidence: 'estimated', measurement: 'loaded-content', evidence: 'local-dom', method: 'chars-div-4-v1' });
  for (const bad of [{ confidence: 'reported' }, { measurement: 'request-usage' }, { evidence: 'provider-report' }, { method: '' }, { cachedInputTokens: 1 }, { unit: 'characters' }]) {
    assert.throws(() => parse([{ ...base, ...bad }]));
  }
});

test('imports reject unsafe aggregate counts and a cross-source overflow remains recoverable', () => {
  const almost = imported({ inputTokens: Number.MAX_SAFE_INTEGER - 20, outputTokens: 0, cachedInputTokens: 0 });
  assert.throws(() => parse([almost, imported({ id: 'another' })]));
  const row = summarizeBrowserUsage(parse([almost]), 'chatgpt-web', usageRange('all', new Date('2026-12-15')));
  const total = summarizeUsageChannels([row, row]);
  assert.equal(total.reportedTokens, null);
  assert.equal(total.overflow, true);
});

test('date presets begin at local midnight and include a snapshot within the current second', () => {
  const now = new Date(2026, 11, 14, 10, 30, 20, 500);
  assert.equal(usageRange('today', now).fromTimestamp, new Date(2026, 11, 14).getTime() / 1000);
  assert.equal(usageRange('7d', now).fromTimestamp, new Date(2026, 11, 8).getTime() / 1000);
  assert.equal(usageRange('30d', now).fromTimestamp, new Date(2026, 10, 15).getTime() / 1000);
  assert.equal(usageRange('month', now).fromTimestamp, new Date(2026, 11, 1).getTime() / 1000);
  assert.equal(usageRange('all', now).fromTimestamp, null);
  const row = summarizeBrowserUsage(parse([imported({ timestamp: now.toISOString() })]), 'chatgpt-web', usageRange('today', now));
  assert.equal(row.reported?.totalTokens, 120);
});
