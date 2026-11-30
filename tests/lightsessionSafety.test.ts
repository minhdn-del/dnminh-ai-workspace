import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import vm from 'node:vm';

const source = readFileSync(path.resolve('src-tauri/resources/lightsession-safe.js'), 'utf8');

function fixture(origin: string, options: { nested?: boolean; supported?: boolean } = {}) {
  const forbidden = new Proxy({}, {
    get(_target, name) { throw new Error(`Unexpected access while inactive: ${String(name)}`); },
  });
  const window: Record<string, unknown> = {
    location: { origin },
    CSS: { supports: () => options.supported !== false },
    fetch: forbidden,
    localStorage: forbidden,
    sessionStorage: forbidden,
    __TAURI__: forbidden,
    __TAURI_INTERNALS__: forbidden,
  };
  window.top = options.nested ? {} : window;
  const context = vm.createContext({ window, document: forbidden });
  const run = () => vm.runInContext(source, context);
  run();
  return { window, run };
}

for (const origin of [
  'https://auth.openai.com',
  'https://accounts.google.com',
  'https://login.microsoftonline.com',
  'https://chatgpt.com.attacker.invalid',
  'https://chatgpt.com:8443',
  'http://chatgpt.com',
  'https://example.invalid',
  'null',
]) {
  test(`rendering helper never initializes on ${origin}`, () => {
    assert.equal(fixture(origin).window.__DNMINH_LIGHTSESSION__, undefined);
  });
}

test('nested frames never receive the rendering helper, even on an allowed origin', () => {
  assert.equal(fixture('https://chatgpt.com', { nested: true }).window.__DNMINH_LIGHTSESSION__, undefined);
});

for (const origin of ['https://chatgpt.com', 'https://chat.openai.com']) {
  test(`default-off initialization on ${origin} touches no DOM, storage, network or bridge`, () => {
    const { window, run } = fixture(origin);
    const api = window.__DNMINH_LIGHTSESSION__ as { supported: boolean; setEnabled: (enabled: boolean) => boolean };
    assert.ok(api);
    assert.equal(api.supported, true);
    assert.equal(api.setEnabled(false), false);
    assert.ok(Object.isFrozen(api));
    run();
    assert.equal(window.__DNMINH_LIGHTSESSION__, api, 'repeated injection must reuse the same helper');
    assert.equal(Object.getOwnPropertyDescriptor(window, '__DNMINH_LIGHTSESSION__')?.writable, false);
  });
}

test('unsupported CSS remains a no-op even when requested on', () => {
  const api = fixture('https://chatgpt.com', { supported: false }).window.__DNMINH_LIGHTSESSION__ as {
    supported: boolean; setEnabled: (enabled: boolean) => boolean;
  };
  assert.equal(api.supported, false);
  assert.equal(api.setEnabled(true), false);
});

test('rendering helper has no content extraction, credentials, request interception, persistence or IPC code', () => {
  const forbidden = [
    /\b(?:fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon)\s*\(/,
    /\b(?:localStorage|sessionStorage|indexedDB|cookie|cookieStore|__TAURI__|__TAURI_INTERNALS__)\b/,
    /\b(?:textContent|innerText|innerHTML|outerHTML|postMessage)\b/,
    /\b(?:removeChild|replaceChild|replaceChildren)\s*\(/,
    /\.remove\s*\(/,
    /\b(?:import|eval)\s*\(/,
  ];
  for (const pattern of forbidden) assert.doesNotMatch(source, pattern);
});
