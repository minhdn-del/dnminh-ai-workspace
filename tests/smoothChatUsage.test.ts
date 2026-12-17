import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const directory = 'extensions/dnminh-chat-muot/';
const key = 'dnminhUsageEstimateEnabled';
const prefix = 'dnminhUsageRecord:';
const record = (id = 'f'.repeat(64), outputTokens = 24) => ({
  id: 'loaded-content-v1', channel: 'chatgpt-web', sessionId: 'sha256:' + id,
  timestamp: '2026-12-14T03:00:00.000Z', inputTokens: 100, outputTokens,
  cachedInputTokens: 0, confidence: 'estimated', measurement: 'loaded-content',
  method: 'chars-div-4-v1', unit: 'tokens', evidence: 'local-dom', provenance: 'DNMINH Chat mượt — nội dung đã tải',
});

function setupUsage(snapshot: () => Promise<unknown> = async () => record(), stored: Record<string, unknown> = {}) {
  let enabled = false;
  let change!: (changes: Record<string, { newValue?: unknown }>, area: string) => void;
  let message!: (message: unknown, sender: { id: string }, reply: (value: unknown) => void) => boolean;
  const timers = new Map<number, () => void>();
  let counter = 0;
  const usage = { setEnabled(value: boolean) { enabled = value; }, getStatus() { return { enabled }; },
    snapshot, subscribe() {} };
  vm.runInNewContext(readFileSync(directory + 'controller.js', 'utf8'), {
    window: { __DNMINH_LIGHTSESSION__: { setEnabled() {}, getStatus: () => ({}) }, __DNMINH_USAGE_ESTIMATE__: usage,
      setTimeout(fn: () => void) { timers.set(++counter, fn); return counter; }, clearTimeout(id: number) { timers.delete(id); } },
    chrome: {
      storage: { local: {
        async get(defaults: Record<string, unknown> | null) { return defaults === null ? { ...stored } : { ...defaults, ...stored }; },
        async set(values: Record<string, unknown>) { Object.assign(stored, values); },
        async remove(keys: string | string[]) { for (const item of Array.isArray(keys) ? keys : [keys]) delete stored[item]; },
      }, onChanged: { addListener(fn: typeof change) { change = fn; } } },
      runtime: { id: 'fixture-extension', onMessage: { addListener(fn: typeof message) { message = fn; } } },
    },
  });
  return { stored, get enabled() { return enabled; },
    change(value: boolean) { change({ [key]: { newValue: value } }, 'local'); },
    message(value: unknown, id = 'fixture-extension') { return new Promise<unknown>((resolve) => {
      const async = message(value, { id }, resolve); if (!async) resolve(undefined);
    }); },
  };
}

test('optional estimator initializes without reading DOM, content, storage or network', async () => {
  const window: Record<string, unknown> = { location: { origin: 'https://chatgpt.com', pathname: '/c/example' } };
  window.top = window;
  const forbidden = new Proxy({}, { get() { throw new Error('unexpected access before opt-in'); } });
  vm.runInNewContext(readFileSync(directory + 'usage-estimate.js', 'utf8'), {
    window, document: forbidden, chrome: forbidden, fetch: forbidden,
    MutationObserver: class { constructor() { throw new Error('observer before opt-in'); } },
  });
  const usage = window.__DNMINH_USAGE_ESTIMATE__ as { snapshot(): Promise<unknown>; getStatus(): Record<string, unknown> };
  assert.equal(await usage.snapshot(), null);
  assert.deepEqual({ ...usage.getStatus() }, { enabled: false, inputCharacters: 0, outputCharacters: 0,
    userMessages: 0, assistantMessages: 0, pending: 0 });
});

test('optional estimator rejects wrong origins and nested frames', () => {
  for (const [origin, nested] of [['https://claude.ai', false], ['https://chatgpt.com.attacker.invalid', false],
    ['https://chatgpt.com:8443', false], ['https://chatgpt.com', true]] as const) {
    const window: Record<string, unknown> = { location: { origin } };
    window.top = nested ? {} : window;
    vm.runInNewContext(readFileSync(directory + 'usage-estimate.js', 'utf8'), { window });
    assert.equal(window.__DNMINH_USAGE_ESTIMATE__, undefined);
  }
});

test('estimate preferences default off and reject messages from another extension', async () => {
  const f = setupUsage();
  await Promise.resolve();
  assert.equal(f.enabled, false);
  assert.equal(await f.message({ type: 'dnminh:smooth-chat:usage-toggle', enabled: true }, 'other'), undefined);
  assert.equal(f.enabled, false);
  f.change(true);
  assert.equal(f.enabled, true);
  f.change(false);
  assert.equal(f.enabled, false);
});

test('metadata snapshots upsert by conversation and retain at most 200 records', async () => {
  const stored: Record<string, unknown> = { [key]: true, dnminhSmoothChatEnabled: true };
  for (let i = 0; i < 201; i++) {
    const previous = record(i.toString(16).padStart(64, '0'));
    previous.timestamp = '2026-01-01T00:00:00.000Z';
    stored[prefix + previous.sessionId] = previous;
  }
  let current = record();
  const f = setupUsage(async () => current, stored);
  await Promise.resolve();
  const reply = await f.message({ type: 'dnminh:smooth-chat:usage-snapshot' });
  assert.deepEqual(reply, current);
  assert.equal(Object.keys(stored).filter((name) => name.startsWith(prefix)).length, 200);
  assert.equal(stored[key], true);
  assert.equal(stored.dnminhSmoothChatEnabled, true);
  current = record(undefined, 30);
  await f.message({ type: 'dnminh:smooth-chat:usage-snapshot' });
  assert.deepEqual(stored[prefix + current.sessionId], current);
  assert.equal(Object.keys(stored).filter((name) => name.startsWith(prefix)).length, 200);
});

test('disabling during a pending snapshot prevents a late metadata write', async () => {
  let resolve!: (value: unknown) => void;
  const f = setupUsage(() => new Promise((done) => { resolve = done; }), { [key]: true });
  await Promise.resolve();
  const reply = f.message({ type: 'dnminh:smooth-chat:usage-snapshot' });
  f.change(false);
  resolve(record());
  assert.equal(await reply, null);
  assert.equal(Object.keys(f.stored).filter((name) => name.startsWith(prefix)).length, 0);
});

test('metadata exporter uses explicit fields and has no authentication or request hooks', () => {
  const source = readFileSync(directory + 'usage-estimate.js', 'utf8');
  assert.doesNotMatch(source, /\b(fetch|XMLHttpRequest|WebSocket|postMessage|cookie|localStorage|indexedDB)\b/);
  assert.doesNotMatch(source, /\.innerHTML|\.outerHTML|\.textContent|\.innerText/);
  assert.match(source, /confidence: 'estimated'/);
  assert.match(source, /measurement: 'loaded-content'/);
  assert.match(source, /cachedInputTokens: 0/);
  assert.match(source, /'SHA-256'/);
});

function setupPopup(stored: Record<string, unknown>, latest: unknown = null) {
  type Element = { checked: boolean; disabled: boolean; hidden: boolean; textContent: string;
    listeners: Record<string, () => Promise<void>>; addEventListener(event: string, fn: () => Promise<void>): void };
  const elements = new Map<string, Element>();
  const get = (selector: string) => {
    if (!elements.has(selector)) elements.set(selector, { checked: false, disabled: false, hidden: false, textContent: '',
      listeners: {}, addEventListener(event, fn) { this.listeners[event] = fn; } });
    return elements.get(selector)!;
  };
  let download: { href: string; download: string } | undefined;
  let exported: Blob | undefined;
  const requests: unknown[] = [];
  vm.runInNewContext(readFileSync(directory + 'popup.js', 'utf8'), {
    document: { querySelector: get, createElement() {
      return { href: '', download: '', click() { download = { href: this.href, download: this.download }; } };
    } },
    window: { setTimeout() {} }, Blob,
    URL: { createObjectURL(blob: Blob) { exported = blob; return 'blob:fixture'; }, revokeObjectURL() {} },
    chrome: {
      tabs: { async query() { return [{ id: 123 }]; }, async sendMessage(_id: number, message: { type: string }) {
        requests.push(message);
        if (message.type === 'dnminh:smooth-chat:usage-snapshot') return latest;
        return { supported: true, enabled: true, optimized: 10, turns: 22 };
      } },
      storage: { local: {
        async get(defaults: Record<string, unknown> | null) { return defaults === null ? { ...stored } : { ...defaults, ...stored }; },
        async set(values: Record<string, unknown>) { Object.assign(stored, values); },
        async remove(keys: string[]) { for (const name of keys) delete stored[name]; },
      } },
    },
  });
  return { get, requests, stored, get exported() { return exported; }, get download() { return download; } };
}

test('popup exports a JSON report with only numeric estimates and hashed conversation identifiers', async () => {
  const valid = record();
  const f = setupPopup({ [key]: true, [prefix + valid.sessionId]: { ...valid, text: 'must never be exported', url: '/private-path' },
    [prefix + 'bad']: { ...valid, sessionId: '/raw-path' } }, valid);
  await Promise.resolve();
  await f.get('#export-usage').listeners.click();
  assert.ok(f.download?.download.endsWith('.json'));
  assert.equal(f.download?.href, 'blob:fixture');
  assert.deepEqual(JSON.parse(await f.exported!.text()), { version: 1, records: [valid] });
  assert.ok(f.requests.some((message) => (message as { type: string }).type === 'dnminh:smooth-chat:usage-snapshot'));
  assert.match(f.get('#usage-status').textContent, /Đã cập nhật tab hiện tại/);
});

test('popup reports an empty estimate store without creating a download', async () => {
  const f = setupPopup({ [key]: false });
  await Promise.resolve();
  await f.get('#export-usage').listeners.click();
  assert.equal(f.download, undefined);
  assert.match(f.get('#usage-status').textContent, /Chưa có số liệu/);
});

test('deleting metadata disables estimation and preserves unrelated extension preferences', async () => {
  const valid = record();
  const f = setupPopup({ [key]: true, dnminhSmoothChatEnabled: true, [prefix + valid.sessionId]: valid });
  await Promise.resolve();
  await f.get('#clear-usage').listeners.click();
  assert.equal(f.stored[key], false);
  assert.equal(f.get('#usage-enabled').checked, false);
  assert.equal(f.stored.dnminhSmoothChatEnabled, true);
  assert.equal(Object.keys(f.stored).filter((name) => name.startsWith(prefix)).length, 0);
});
