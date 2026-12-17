import assert from 'node:assert/strict';
import test from 'node:test';
import { deferred, loadHookModule, settlePromises } from '../../../tests/helpers/reactHookHarness';
import * as usageUtils from '../../utils/unifiedUsage';
import type { BrowserUsageRecord, UsageChannelSummary } from '../../types/unifiedUsage';
import type { LocalUsageChannel, UsageSourceResult } from '../../services/unifiedUsageService';

function nodes(tree: any): any[] {
  if (Array.isArray(tree)) return tree.flatMap(nodes);
  return tree && typeof tree === 'object' ? [tree, ...nodes(tree.props?.children)] : [];
}
function text(tree: any): string {
  if (Array.isArray(tree)) return tree.map(text).join('');
  return tree && typeof tree === 'object' ? text(tree.props?.children) : String(tree ?? '');
}
function source(channel: LocalUsageChannel, total: number): UsageSourceResult {
  const row: UsageChannelSummary = { channel, status: 'ready', reported: { inputTokens: total, outputTokens: 0, cachedInputTokens: 0, cacheWriteTokens: null, thinkingTokens: null, totalTokens: total }, estimated: null, requestCount: 1, sessionCount: 1, source: 'local-codex', warningCount: 0 };
  return { row, scannedAt: Date.now() };
}
function harness(options: { records?: BrowserUsageRecord[]; storageThrows?: boolean } = {}) {
  const requests: Array<{ channel: LocalUsageChannel; range: string; force: boolean; task: ReturnType<typeof deferred<UsageSourceResult>> }> = [];
  let saved = options.records ?? [];
  const timers = new Map<number, () => void>();
  let nextTimer = 0;
  const t = (_key: string, fallback: string, args: Record<string, unknown> = {}) => fallback.replace(/\{\{(.*?)\}\}/g, (_, name) => String(args[name] ?? ''));
  const h = loadHookModule(new URL('./UnifiedUsagePanel.tsx', import.meta.url), {
    'react-i18next': { useTranslation: () => ({ t }) },
    '../../utils/unifiedUsage': usageUtils,
    '../../services/unifiedUsageService': {
      loadLocalUsage(channel: LocalUsageChannel, range: string, _time: unknown, force: boolean) { const task = deferred<UsageSourceResult>(); requests.push({ channel, range, force, task }); return task.promise; },
      readBrowserUsage() { return saved; },
      writeBrowserUsage(records: BrowserUsageRecord[]) { if (options.storageThrows) throw new Error('Storage unavailable'); saved = records; },
      browserUsageJson: (records: BrowserUsageRecord[]) => JSON.stringify({ version: 1, records }),
      saveUsageText: async () => true,
    },
  }, {
    setTimeout: (fn: () => void) => { const id = ++nextTimer; timers.set(id, fn); return id; },
    clearTimeout: (id: number) => timers.delete(id),
  });
  h.render(() => h.exports.UnifiedUsagePanel());
  const all = () => nodes(h.flush());
  const find = (fn: (node: any) => boolean) => all().find(fn);
  const open = () => { find((n) => n.props.className === 'unified-usage__toggle').props.onClick(); h.flush(); };
  const total = (which = 'reported') => text(find((n) => n.props['data-usage-total'] === which));
  return { h, all, find, open, requests, total, saved: () => saved, deadline: () => { for (const fn of [...timers.values()]) fn(); } };
}

test('closed panels do not scan; finished sources appear while another is pending', async () => {
  const app = harness();
  try {
    assert.equal(app.requests.length, 0);
    app.open();
    assert.equal(app.requests.length, 3);
    assert.equal(app.total(), '—');
    app.requests[0].task.resolve(source('codex', 120));
    await settlePromises();
    assert.equal(app.total(), '120');
    assert.equal(app.find((n) => n.props.className === 'unified-usage__table-wrap').props['aria-busy'], true);
    app.requests[1].task.reject(new Error('Unreadable Claude file'));
    app.requests[2].task.resolve(source('antigravity', 30));
    await settlePromises();
    assert.equal(app.total(), '150');
    const failed = app.find((n) => n.props['data-usage-channel'] === 'claude-code');
    assert.match(text(failed), /Không đọc được nguồn/);
    assert.doesNotMatch(text(failed), /Unreadable Claude file/);
    assert.equal(app.total('estimated'), '—');
  } finally { app.h.unmount(); }
});

test('switching the time range rejects stale scan completion instead of relabelling it', async () => {
  const app = harness();
  try {
    app.open();
    app.find((n) => n.type === 'select' && n.props.value === '30d').props.onChange({ target: { value: 'today' } });
    app.h.flush();
    assert.equal(app.requests.length, 6);
    app.requests[0].task.resolve(source('codex', 999));
    await settlePromises();
    assert.equal(app.total(), '—');
    app.requests[3].task.resolve(source('codex', 12));
    await settlePromises();
    assert.equal(app.total(), '12');
  } finally { app.h.unmount(); }
});

test('a loaded-content estimate remains visibly separate from unknown server totals', async () => {
  const row: BrowserUsageRecord = { id: 'snapshot', channel: 'chatgpt-web', sessionId: 's1', timestamp: new Date().toISOString(), inputTokens: 100, outputTokens: 50, cachedInputTokens: 0, confidence: 'estimated', provenance: 'DNMINH Chat mượt', measurement: 'loaded-content', method: 'chars-div-4-v1', evidence: 'local-dom', unit: 'tokens' };
  const app = harness({ records: [row] });
  try {
    app.open();
    assert.equal(app.total('reported'), '—');
    assert.equal(app.total('estimated'), '—');
    assert.equal(app.total('loadedContent'), '150');
    const measured = app.find((n) => n.props['data-usage-channel'] === 'chatgpt-web' && n.props['data-usage-confidence'] === 'reported');
    assert.match(text(measured), /—/);
    assert.match(text(app.h.flush()), /không tính ngữ cảnh gửi lại/i);
  } finally { app.h.unmount(); }
});

test('an import cannot claim success when persistence fails', async () => {
  const app = harness({ storageThrows: true });
  try {
    app.open();
    const file = JSON.stringify({ version: 1, records: [{ id: 'r1', channel: 'chatgpt-web', sessionId: 's1', timestamp: new Date().toISOString(), inputTokens: 10, outputTokens: 2, confidence: 'estimated', provenance: 'Fixture' }] });
    const input = app.find((n) => n.type === 'input' && n.props.type === 'file');
    await input.props.onChange({ target: { files: [{ size: file.length, text: async () => file }], value: 'report.json' } });
    await settlePromises();
    assert.equal(app.saved().length, 0);
    assert.ok(app.find((n) => n.props.role === 'alert'));
    assert.equal(app.find((n) => n.props.role === 'status'), undefined);
    assert.equal(app.total('estimated'), '—');
  } finally { app.h.unmount(); }
});

test('stopping a hung source preserves finished rows, unlocks refresh, and ignores its late completion', async () => {
  const app = harness();
  try {
    app.open();
    app.requests[0].task.resolve(source('codex', 120));
    await settlePromises();
    const exportButton = app.find((n) => n.type === 'button' && text(n).includes('Xuất bảng CSV'));
    assert.equal(exportButton.props.disabled, false, 'partial exports remain available during a scan');
    app.find((n) => n.type === 'button' && text(n) === 'Dừng chờ').props.onClick();
    assert.equal(app.total(), '120');
    assert.equal(app.find((n) => n.type === 'button' && text(n).includes('Cập nhật số liệu')).props.disabled, false);
    assert.match(text(app.h.flush()), /Đã dừng chờ số liệu/);
    app.requests[1].task.resolve(source('claude-code', 999));
    await settlePromises();
    assert.equal(app.total(), '120');
  } finally { app.h.unmount(); }
});

test('the automatic waiting deadline keeps the page usable without a native reply', () => {
  const app = harness();
  try {
    app.open(); app.deadline();
    assert.equal(app.find((n) => n.type === 'button' && text(n).includes('Cập nhật số liệu')).props.disabled, false);
    assert.match(text(app.h.flush()), /Hết thời gian chờ/);
    assert.equal(app.total(), '—');
    app.find((n) => n.type === 'button' && text(n).includes('Cập nhật số liệu')).props.onClick();
    app.h.flush();
    assert.equal(app.requests.length, 6);
    assert.equal(app.requests[3].force, true);
    app.open(); // Close and reopen: a previous refresh must not disable the cache forever.
    app.open();
    assert.equal(app.requests[6].force, false);
  } finally { app.h.unmount(); }
});
