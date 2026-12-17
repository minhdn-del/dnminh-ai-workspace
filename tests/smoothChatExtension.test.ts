import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const root = 'extensions/dnminh-chat-muot/';
const key = 'dnminhSmoothChatEnabled';

function setup(initial: Promise<Record<string, unknown>>) {
  let enabled = false;
  let onChange: (changes: Record<string, { newValue?: unknown }>, area: string) => void = () => {};
  let onMessage: (message: unknown, sender: { id: string }, reply: (value: unknown) => void) => void = () => {};
  const helper = { setEnabled(value: boolean) { enabled = value; },
    getStatus() { return { supported: true, enabled, turns: enabled ? 30 : 0, optimized: enabled ? 18 : 0 }; } };
  vm.runInNewContext(readFileSync(root + 'controller.js', 'utf8'), {
    window: { __DNMINH_LIGHTSESSION__: helper },
    chrome: {
      storage: { local: { get: () => initial }, onChanged: { addListener(fn: typeof onChange) { onChange = fn; } } },
      runtime: { id: 'fixture-extension', onMessage: { addListener(fn: typeof onMessage) { onMessage = fn; } } },
    },
  });
  return { get enabled() { return enabled; }, change: (changes: Parameters<typeof onChange>[0], area = 'local') => onChange(changes, area),
    message: (message: unknown, id = 'fixture-extension') => { let reply: unknown; onMessage(message, { id }, (v) => { reply = v; }); return reply; } };
}

test('extension grants only its settings store and exact ChatGPT hosts', () => {
  const manifest = JSON.parse(readFileSync(root + 'manifest.json', 'utf8'));
  assert.equal(manifest.manifest_version, 3);
  assert.deepEqual(manifest.permissions, ['storage']);
  assert.equal(manifest.background, undefined);
  assert.equal(manifest.host_permissions, undefined);
  assert.deepEqual(manifest.content_scripts[0].matches, ['https://chatgpt.com/*', 'https://chat.openai.com/*']);
  assert.equal(manifest.content_scripts[0].all_frames, false);
  assert.equal(manifest.content_scripts[0].world, 'ISOLATED');
  assert.deepEqual(manifest.content_scripts[0].js, ['engine.js', 'usage-estimate.js', 'controller.js']);
});

test('extension and embedded app ship identical rendering engines', () => {
  assert.equal(readFileSync(root + 'engine.js', 'utf8'), readFileSync('src-tauri/resources/lightsession-safe.js', 'utf8'));
});

test('extension toggles rendering from its own setting and exposes only engine counters', async () => {
  const f = setup(Promise.resolve({ [key]: true }));
  await Promise.resolve();
  assert.equal(f.enabled, true);
  const status = f.message({ type: 'dnminh:smooth-chat:status' }) as Record<string, unknown>;
  assert.deepEqual({ ...status }, { supported: true, enabled: true, turns: 30, optimized: 18 });
  assert.equal(f.message({ type: 'dnminh:smooth-chat:status' }, 'different-extension'), undefined);
  f.change({ unrelated: { newValue: false } });
  assert.equal(f.enabled, true);
  f.change({ [key]: { newValue: false } }, 'sync');
  assert.equal(f.enabled, true);
  f.change({ [key]: { newValue: false } });
  assert.equal(f.enabled, false);
});

test('a newer toggle wins over a stale initial settings read', async () => {
  let resolve!: (value: Record<string, unknown>) => void;
  const f = setup(new Promise((done) => { resolve = done; }));
  f.change({ [key]: { newValue: false } });
  resolve({ [key]: true });
  await Promise.resolve();
  assert.equal(f.enabled, false);
});

test('the popup applies the active-tab toggle before returning status', async () => {
  const f = setup(Promise.resolve({ [key]: false }));
  await Promise.resolve();
  assert.equal(f.enabled, false);
  assert.equal(f.message({ type: 'dnminh:smooth-chat:set-enabled', enabled: true }, 'different-extension'), undefined);
  assert.equal(f.enabled, false);
  const status = f.message({ type: 'dnminh:smooth-chat:set-enabled', enabled: true }) as Record<string, unknown>;
  assert.equal(status.enabled, true);
  assert.equal(f.enabled, true);
  f.message({ type: 'dnminh:smooth-chat:set-enabled', enabled: 'true' });
  assert.equal(f.enabled, true, 'only a boolean toggle is accepted');
});

test('a failed settings read leaves the engine off', async () => {
  const f = setup(Promise.reject(new Error('fixture storage unavailable')));
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(f.enabled, false);
});
